//! A real webcam, through nokhwa: V4L2 on Linux, Media Foundation on Windows,
//! AVFoundation on macOS.

use std::fmt::Display;

use image::RgbImage;
use nokhwa::Camera;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraFormat, CameraIndex, RequestedFormat, RequestedFormatType};

use super::format::{is_usable, rank_formats};
use super::{CameraEntry, FrameSource};

pub struct Webcam {
    camera: Camera,
    description: String,
}

impl Webcam {
    /// Opens camera `index` in the best picture format for about `width` x
    /// `height`, starting `skip` places down the list of formats. When a
    /// format will not start, the next one is tried, then the camera's own.
    pub fn open(index: u32, width: u32, height: u32, skip: usize) -> Result<Webcam, String> {
        ensure_permission()?;
        let fail = |error: &dyn Display| {
            format!(
                "No se pudo abrir la cámara {index}: {error}. Revisa que esté conectada y que \
                 ninguna otra aplicación la esté usando (Zoom, Teams, OBS…)."
            )
        };
        let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::None);
        let mut camera = Camera::new(CameraIndex::Index(index), request).map_err(|e| fail(&e))?;

        // Each candidate is a format to ask for, or `None` for "as it is".
        // Last comes the format the camera starts in, except on macOS when
        // nokhwa cannot use it there (see format.rs): that can end the app.
        let original = camera.camera_format();
        let original_usable = !cfg!(target_os = "macos") || is_usable(original.format());
        let candidates: Vec<Option<CameraFormat>> = match camera.compatible_camera_formats() {
            Ok(formats) => {
                let mut ranked = rank_formats(&formats, width, height);
                if !ranked.is_empty() {
                    let len = ranked.len();
                    ranked.rotate_left(skip % len);
                }
                if original_usable && !ranked.contains(&original) {
                    ranked.push(original);
                }
                ranked.into_iter().map(Some).collect()
            }
            Err(e) => {
                log::warn!("Could not list the formats of camera {index}: {e}");
                if original_usable {
                    vec![None]
                } else {
                    Vec::new()
                }
            }
        };

        let mut last_error = String::from("no ofrece ningún formato de imagen compatible");
        for candidate in candidates {
            if let Some(format) = candidate {
                let exact = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(format));
                if let Err(e) = camera.set_camera_requset(exact) {
                    log::warn!("Camera {index} refused {format}: {e}");
                    last_error = e.to_string();
                    continue;
                }
            }
            match camera.open_stream() {
                Ok(()) => {
                    let description =
                        format!("{}: {}", camera.info().human_name(), camera.camera_format());
                    log::info!("Using camera {index}: {description}");
                    return Ok(Webcam {
                        camera,
                        description,
                    });
                }
                Err(e) => {
                    log::warn!(
                        "Camera {index} could not start in {}: {e}",
                        camera.camera_format()
                    );
                    last_error = e.to_string();
                }
            }
        }
        Err(fail(&last_error))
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
    let cameras = nokhwa::query(ApiBackend::Auto)
        .map_err(|e| format!("No se pudo obtener la lista de cámaras: {e}"))?;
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
            "Se negó el acceso a la cámara. Permítelo en Configuración del Sistema > Privacidad y seguridad > Cámara."
                .into(),
        ),
    }
}

#[cfg(not(target_os = "macos"))]
fn ensure_permission() -> Result<(), String> {
    Ok(())
}
