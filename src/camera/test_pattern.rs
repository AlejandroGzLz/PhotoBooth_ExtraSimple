//! An animated test image, for running the booth without a camera.

use std::thread;
use std::time::{Duration, Instant};

use image::RgbImage;

use super::FrameSource;

/// About 30 frames per second.
pub const FRAME_INTERVAL: Duration = Duration::from_millis(33);

const BARS: [[u8; 3]; 8] = [
    [255, 255, 255],
    [255, 255, 0],
    [0, 255, 255],
    [0, 255, 0],
    [255, 0, 255],
    [255, 0, 0],
    [0, 0, 255],
    [0, 0, 0],
];
const SWEEP: [u8; 3] = [64, 64, 64];
const MARKER: [u8; 3] = [255, 0, 0];
const SWEEP_PERIOD_SECS: f64 = 4.0;

/// Color bars, a gray band sweeping left to right every 4 s, and a red square
/// left of center (so a mirrored preview is easy to spot).
pub fn render(width: u32, height: u32, elapsed: Duration) -> RgbImage {
    let (w, h) = (width as usize, height as usize);
    let mut row = vec![0u8; w * 3];
    for x in 0..w {
        paint(&mut row, x, BARS[x * BARS.len() / w]);
    }
    let progress = (elapsed.as_secs_f64() % SWEEP_PERIOD_SECS) / SWEEP_PERIOD_SECS;
    let band_start = (progress * w as f64) as usize;
    for x in band_start..(band_start + (w / 16).max(1)).min(w) {
        paint(&mut row, x, SWEEP);
    }

    let side = (h / 8).max(1);
    let (marker_x, marker_y) = (w * 3 / 10, h / 10);
    let mut marker_row = row.clone();
    for x in marker_x..(marker_x + side).min(w) {
        paint(&mut marker_row, x, MARKER);
    }

    let mut pixels = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let in_marker = (marker_y..marker_y + side).contains(&y);
        pixels.extend_from_slice(if in_marker { &marker_row } else { &row });
    }
    RgbImage::from_raw(width, height, pixels).expect("buffer matches the image size")
}

fn paint(row: &mut [u8], x: usize, color: [u8; 3]) {
    row[x * 3..x * 3 + 3].copy_from_slice(&color);
}

/// A [`FrameSource`] that renders [`render`] at about 30 frames per second.
pub struct TestPattern {
    width: u32,
    height: u32,
    started: Instant,
    next_due: Instant,
}

impl TestPattern {
    pub fn new(width: u32, height: u32) -> TestPattern {
        let now = Instant::now();
        TestPattern {
            width,
            height,
            started: now,
            next_due: now,
        }
    }
}

impl FrameSource for TestPattern {
    fn description(&self) -> String {
        format!("Test pattern {}x{}", self.width, self.height)
    }

    fn next_frame(&mut self) -> Result<RgbImage, String> {
        let now = Instant::now();
        if self.next_due > now {
            thread::sleep(self.next_due - now);
        }
        self.next_due = self.next_due.max(now) + FRAME_INTERVAL;
        Ok(render(self.width, self.height, self.started.elapsed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_has_requested_size() {
        assert_eq!(render(320, 240, Duration::ZERO).dimensions(), (320, 240));
    }

    #[test]
    fn bars_marker_and_sweep() {
        let img = render(320, 240, Duration::from_secs(2)); // sweep band at x = 160..180
        assert_eq!(img.get_pixel(1, 239).0, [255, 255, 255]); // first bar
        assert_eq!(img.get_pixel(319, 239).0, [0, 0, 0]); // last bar
        assert_eq!(img.get_pixel(100, 30).0, [255, 0, 0]); // marker at x 96..126, y 24..54
        assert_eq!(img.get_pixel(165, 239).0, [64, 64, 64]); // sweep band
    }

    #[test]
    fn frames_change_over_time() {
        assert_ne!(
            render(320, 240, Duration::ZERO),
            render(320, 240, Duration::from_secs(1))
        );
    }
}
