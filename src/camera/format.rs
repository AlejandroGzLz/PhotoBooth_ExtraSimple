//! Picking the camera format: smooth first, then the closest resolution.
//!
//! nokhwa's own `RequestedFormatType::Closest` fails whenever the exact
//! requested resolution is missing, so the booth chooses by itself.

use nokhwa::utils::{CameraFormat, FrameFormat};

/// Below this, the live preview looks choppy.
pub const MIN_SMOOTH_FPS: u32 = 15;
/// The frame rate we aim for.
pub const TARGET_FPS: u32 = 30;

/// The best mode of each usable frame format in `available`, best first, for
/// a picture of about `width` x `height`: at least [`MIN_SMOOTH_FPS`], then
/// the closest resolution, then MJPEG over YUYV over NV12 over raw RGB (on
/// macOS only YUYV), then the frame rate closest to [`TARGET_FPS`]. Trying
/// them in order means a camera whose favorite format will not work still
/// gets a picture. Empty when nothing can be decoded to color.
pub fn rank_formats(available: &[CameraFormat], width: u32, height: u32) -> Vec<CameraFormat> {
    let mut best: Vec<(CameraFormat, (bool, i64, u8, u32))> = Vec::new();
    for format in available.iter().copied() {
        let Some(rank) = decoder_rank(format.format()) else {
            continue;
        };
        let dx = i64::from(format.resolution().width()) - i64::from(width);
        let dy = i64::from(format.resolution().height()) - i64::from(height);
        let key = (
            format.frame_rate() < MIN_SMOOTH_FPS,
            dx * dx + dy * dy,
            rank,
            format.frame_rate().abs_diff(TARGET_FPS),
        );
        match best
            .iter_mut()
            .find(|(kept, _)| kept.format() == format.format())
        {
            Some(entry) if key < entry.1 => *entry = (format, key),
            Some(_) => {}
            None => best.push((format, key)),
        }
    }
    best.sort_by_key(|&(_, key)| key);
    best.into_iter().map(|(format, _)| format).collect()
}

/// Whether frames in `format` can become color pictures on this computer.
pub fn is_usable(format: FrameFormat) -> bool {
    decoder_rank(format).is_some()
}

/// Lower is better; `None` for formats that cannot be decoded to color.
fn decoder_rank(format: FrameFormat) -> Option<u8> {
    if cfg!(target_os = "macos") {
        // nokhwa 0.10 hands the frame format to AVFoundation as the output
        // pixel format. Of these, AVFoundation only takes YUYV ("yuvs");
        // MJPEG asks it for compressed "jpeg" output, which breaks capture.
        return matches!(format, FrameFormat::YUYV).then_some(0);
    }
    match format {
        FrameFormat::MJPEG => Some(0),
        FrameFormat::YUYV => Some(1),
        FrameFormat::NV12 => Some(2),
        FrameFormat::RAWRGB | FrameFormat::RAWBGR => Some(3),
        FrameFormat::GRAY => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nokhwa::utils::FrameFormat::{MJPEG, NV12, RAWRGB, YUYV};
    use nokhwa::utils::Resolution;

    fn f(w: u32, h: u32, ff: FrameFormat, fps: u32) -> CameraFormat {
        CameraFormat::new(Resolution::new(w, h), ff, fps)
    }

    /// The format the booth asks for first.
    fn choose_format(available: &[CameraFormat], width: u32, height: u32) -> Option<CameraFormat> {
        rank_formats(available, width, height).into_iter().next()
    }

    #[test]
    fn empty_list_gives_none() {
        assert_eq!(choose_format(&[], 1920, 1080), None);
    }

    #[test]
    fn gray_only_gives_none() {
        assert_eq!(
            choose_format(&[f(1920, 1080, FrameFormat::GRAY, 30)], 1920, 1080),
            None
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn exact_match_wins() {
        let list = [
            f(1920, 1080, YUYV, 5),
            f(1920, 1080, MJPEG, 30),
            f(1280, 720, MJPEG, 30),
        ];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1920, 1080, MJPEG, 30))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn closest_resolution_when_exact_is_missing() {
        let list = [f(640, 480, MJPEG, 30), f(1280, 720, MJPEG, 30)];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1280, 720, MJPEG, 30))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn smooth_frame_rate_beats_resolution() {
        let list = [f(1920, 1080, YUYV, 5), f(1280, 720, MJPEG, 30)];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1280, 720, MJPEG, 30))
        );
    }

    #[test]
    fn slow_formats_are_used_when_nothing_is_smooth() {
        let list = [f(640, 480, YUYV, 10), f(1920, 1080, YUYV, 5)];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1920, 1080, YUYV, 5))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn prefers_mjpeg_then_fps_near_30() {
        let list = [
            f(1920, 1080, YUYV, 30),
            f(1920, 1080, MJPEG, 60),
            f(1920, 1080, MJPEG, 30),
            f(1920, 1080, MJPEG, 15),
        ];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1920, 1080, MJPEG, 30))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn ranks_the_best_mode_of_each_frame_format() {
        let list = [
            f(1920, 1080, YUYV, 5),
            f(1280, 720, YUYV, 30),
            f(1920, 1080, MJPEG, 30),
            f(1280, 720, MJPEG, 30),
            f(1920, 1080, NV12, 30),
            f(640, 480, RAWRGB, 30),
            f(1920, 1080, FrameFormat::GRAY, 30),
        ];
        assert_eq!(
            rank_formats(&list, 1920, 1080),
            vec![
                f(1920, 1080, MJPEG, 30),
                f(1920, 1080, NV12, 30),
                f(1280, 720, YUYV, 30),
                f(640, 480, RAWRGB, 30),
            ]
        );
    }

    #[test]
    fn gray_is_never_usable_and_yuyv_always_is() {
        assert!(!is_usable(FrameFormat::GRAY));
        assert!(is_usable(YUYV));
    }

    /// nokhwa 0.10 hands the frame format to AVFoundation as the output pixel
    /// format, and AVFoundation only takes the uncompressed YUYV one.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_only_yuyv_is_used() {
        let list = [
            f(1920, 1080, MJPEG, 30),
            f(1280, 720, YUYV, 30),
            f(1920, 1080, NV12, 30),
            f(1920, 1080, RAWRGB, 30),
        ];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1280, 720, YUYV, 30))
        );
        assert_eq!(
            rank_formats(&list, 1920, 1080),
            vec![f(1280, 720, YUYV, 30)]
        );
        assert!(!is_usable(MJPEG));
    }
}
