//! Picking the camera format: smooth first, then the closest resolution.
//!
//! nokhwa's own `RequestedFormatType::Closest` fails whenever the exact
//! requested resolution is missing, so the booth chooses by itself.

use nokhwa::utils::{CameraFormat, FrameFormat};

/// Below this, the live preview looks choppy.
pub const MIN_SMOOTH_FPS: u32 = 15;
/// The frame rate we aim for.
pub const TARGET_FPS: u32 = 30;

/// The best format from `available` for a picture of about `width` x `height`:
/// at least [`MIN_SMOOTH_FPS`], then the closest resolution, then MJPEG over
/// YUYV over NV12 over raw RGB, then the frame rate closest to [`TARGET_FPS`].
/// `None` when nothing can be decoded to color.
pub fn choose_format(available: &[CameraFormat], width: u32, height: u32) -> Option<CameraFormat> {
    available
        .iter()
        .copied()
        .filter_map(|format| decoder_rank(format.format()).map(|rank| (format, rank)))
        .min_by_key(|&(format, rank)| {
            let dx = i64::from(format.resolution().width()) - i64::from(width);
            let dy = i64::from(format.resolution().height()) - i64::from(height);
            (
                format.frame_rate() < MIN_SMOOTH_FPS,
                dx * dx + dy * dy,
                rank,
                format.frame_rate().abs_diff(TARGET_FPS),
            )
        })
        .map(|(format, _)| format)
}

/// Lower is better; `None` for formats that cannot be decoded to color.
fn decoder_rank(format: FrameFormat) -> Option<u8> {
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
    use nokhwa::utils::FrameFormat::{MJPEG, YUYV};
    use nokhwa::utils::Resolution;

    fn f(w: u32, h: u32, ff: FrameFormat, fps: u32) -> CameraFormat {
        CameraFormat::new(Resolution::new(w, h), ff, fps)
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

    #[test]
    fn closest_resolution_when_exact_is_missing() {
        let list = [f(640, 480, MJPEG, 30), f(1280, 720, MJPEG, 30)];
        assert_eq!(
            choose_format(&list, 1920, 1080),
            Some(f(1280, 720, MJPEG, 30))
        );
    }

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
}
