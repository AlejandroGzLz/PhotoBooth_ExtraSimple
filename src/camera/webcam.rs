//! A real webcam, through nokhwa: V4L2 on Linux, Media Foundation on Windows,
//! AVFoundation on macOS.

use std::fmt::Display;

use image::RgbImage;
use nokhwa::Camera;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};

use super::format::choose_format;
use super::{CameraEntry, FrameSource};

pub struct Webcam {
    camera: Camera,
    description: String,
}

impl Webcam {
    /// Opens camera `index` with the best format for about `width` x `height`.
    pub fn open(index: u32, width: u32, height: u32) -> Result<Webcam, String> {
        ensure_permission()?;
        let fail = |error: &dyn Display| {
            format!(
                "Could not open camera {index}: {error}. Check that it is plugged in and not in \
                 use by another app (Zoom, Teams, OBS...)."
            )
        };
        let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::None);
        let mut camera = Camera::new(CameraIndex::Index(index), request).map_err(|e| fail(&e))?;

        match camera.compatible_camera_formats() {
            Ok(formats) => match choose_format(&formats, width, height) {
                Some(best) => {
                    let exact = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(best));
                    if let Err(e) = camera.set_camera_requset(exact) {
                        log::warn!(
                            "Camera {index} refused {best}: {e}. Keeping {}.",
                            camera.camera_format()
                        );
                    }
                }
                None => log::warn!(
                    "Camera {index} lists no color format. Keeping {}.",
                    camera.camera_format()
                ),
            },
            Err(e) => log::warn!(
                "Could not list the formats of camera {index}: {e}. Keeping {}.",
                camera.camera_format()
            ),
        }

        camera.open_stream().map_err(|e| fail(&e))?;
        let description = format!("{}: {}", camera.info().human_name(), camera.camera_format());
        log::info!("Using camera {index}: {description}");
        Ok(Webcam {
            camera,
            description,
        })
    }
}

impl FrameSource for Webcam {
    fn description(&self) -> String {
        self.description.clone()
    }

    fn next_frame(&mut self) -> Result<RgbImage, String> {
        let buffer = self.camera.frame().map_err(|e| e.to_string())?;
        buffer
            .decode_image::<RgbFormat>()
            .map_err(|e| e.to_string())
    }
}

impl Drop for Webcam {
    fn drop(&mut self) {
        let _ = self.camera.stop_stream();
    }
}

/// The cameras this computer can see.
pub fn list_cameras() -> Result<Vec<CameraEntry>, String> {
    ensure_permission()?;
    let cameras =
        nokhwa::query(ApiBackend::Auto).map_err(|e| format!("Could not list cameras: {e}"))?;
    Ok(cameras
        .into_iter()
        .filter_map(|info| {
            let index = info.index().as_index().ok()?;
            Some(CameraEntry {
                index,
                name: info.human_name(),
            })
        })
        .collect())
}

/// macOS asks the user before any app may use the camera.
#[cfg(target_os = "macos")]
fn ensure_permission() -> Result<(), String> {
    use std::sync::mpsc;
    use std::time::Duration;

    if nokhwa::nokhwa_check() {
        return Ok(());
    }
    let (sender, receiver) = mpsc::channel();
    nokhwa::nokhwa_initialize(move |granted| {
        let _ = sender.send(granted);
    });
    match receiver.recv_timeout(Duration::from_secs(60)) {
        Ok(true) => Ok(()),
        _ => Err(
            "Camera access was denied. Allow it in System Settings > Privacy & Security > Camera."
                .into(),
        ),
    }
}

#[cfg(not(target_os = "macos"))]
fn ensure_permission() -> Result<(), String> {
    Ok(())
}
