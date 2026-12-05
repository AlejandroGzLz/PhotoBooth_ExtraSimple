//! Camera input: a background thread grabs frames from a source and keeps the newest one.

pub mod format;
pub mod test_pattern;
pub mod webcam;

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use image::RgbImage;

/// Something that produces pictures: a webcam or the test pattern.
pub trait FrameSource {
    /// Human-readable name, for logs and the screen.
    fn description(&self) -> String;
    /// Blocks until the next frame is ready.
    fn next_frame(&mut self) -> Result<RgbImage, String>;
}

/// Opens a source. Runs on the camera thread, because some camera objects
/// cannot move between threads.
pub type SourceOpener = Box<dyn FnOnce() -> Result<Box<dyn FrameSource>, String> + Send + 'static>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraStatus {
    Starting,
    Running { description: String },
    Failed { reason: String },
}

/// A picture from the camera. `seq` grows by one per frame, starting at 1.
#[derive(Debug, Clone)]
pub struct Frame {
    pub seq: u64,
    pub image: Arc<RgbImage>,
}

/// Which source the booth uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraChoice {
    Webcam { index: u32, width: u32, height: u32 },
    TestPattern { width: u32, height: u32 },
}

/// The opener for `choice`, ready for [`CameraHandle::start`]. A webcam
/// starts `format_skip` places down its list of picture formats.
pub fn opener_for(choice: &CameraChoice, format_skip: usize) -> SourceOpener {
    match *choice {
        CameraChoice::Webcam {
            index,
            width,
            height,
        } => Box::new(move || {
            let webcam = webcam::Webcam::open(index, width, height, format_skip)?;
            Ok(Box::new(webcam) as Box<dyn FrameSource>)
        }),
        CameraChoice::TestPattern { width, height } => Box::new(move || {
            Ok(Box::new(test_pattern::TestPattern::new(width, height)) as Box<dyn FrameSource>)
        }),
    }
}

/// A camera the computer can see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraEntry {
    pub index: u32,
    pub name: String,
}

/// The camera after `current` in `cameras`, wrapping around; the first one
/// when `current` is not in the list.
pub fn next_camera(cameras: &[CameraEntry], current: u32) -> Option<&CameraEntry> {
    let next = match cameras.iter().position(|camera| camera.index == current) {
        Some(position) => (position + 1) % cameras.len(),
        None => 0,
    };
    cameras.get(next)
}

/// Errors in a row before the camera counts as failed.
pub const MAX_CONSECUTIVE_ERRORS: u32 = 20;
/// Pause after a frame error before trying again.
pub const ERROR_BACKOFF: Duration = Duration::from_millis(50);

struct Shared {
    status: CameraStatus,
    latest: Option<Frame>,
}

/// A running camera thread.
pub struct CameraHandle {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CameraHandle {
    /// Starts the camera thread. `notify` is called after every change (new
    /// frame, new status), from the camera thread.
    pub fn start(opener: SourceOpener, notify: impl Fn() + Send + 'static) -> CameraHandle {
        let shared = Arc::new(Mutex::new(Shared {
            status: CameraStatus::Starting,
            latest: None,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = thread::Builder::new()
            .name("camera".into())
            .spawn({
                let (shared, stop) = (shared.clone(), stop.clone());
                move || {
                    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                        run(opener, &shared, &stop, &notify)
                    }));
                    if outcome.is_err() {
                        lock(&shared).status = CameraStatus::Failed {
                            reason: "El controlador de la cámara falló.".into(),
                        };
                        notify();
                    }
                }
            })
            .expect("could not start the camera thread");
        CameraHandle {
            shared,
            stop,
            thread: Some(thread),
        }
    }

    pub fn status(&self) -> CameraStatus {
        lock(&self.shared).status.clone()
    }

    pub fn latest_frame(&self) -> Option<Frame> {
        lock(&self.shared).latest.clone()
    }

    /// Stops the thread and waits up to `wait` for it to let go of the
    /// camera. Returns whether it did: a thread stuck in its driver (some
    /// never return when the camera is unplugged) is left behind rather than
    /// freezing the screen.
    pub fn stop(mut self, wait: Duration) -> bool {
        self.stop.store(true, Ordering::SeqCst);
        let Some(thread) = self.thread.take() else {
            return true;
        };
        let deadline = Instant::now() + wait;
        while !thread.is_finished() {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = thread.join();
        true
    }
}

impl Drop for CameraHandle {
    /// Only signals the thread: a stuck camera driver must never block quitting.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn run(opener: SourceOpener, shared: &Mutex<Shared>, stop: &AtomicBool, notify: &dyn Fn()) {
    let mut source = match opener() {
        Ok(source) => source,
        Err(reason) => {
            lock(shared).status = CameraStatus::Failed { reason };
            notify();
            return;
        }
    };
    lock(shared).status = CameraStatus::Running {
        description: source.description(),
    };
    notify();

    let mut seq = 0;
    let mut errors = 0;
    while !stop.load(Ordering::SeqCst) {
        match source.next_frame() {
            Ok(image) => {
                errors = 0;
                seq += 1;
                lock(shared).latest = Some(Frame {
                    seq,
                    image: Arc::new(image),
                });
                notify();
            }
            Err(error) => {
                errors += 1;
                if errors >= MAX_CONSECUTIVE_ERRORS {
                    lock(shared).status = CameraStatus::Failed {
                        reason: format!("La cámara dejó de enviar imágenes: {error}"),
                    };
                    notify();
                    return;
                }
                thread::sleep(ERROR_BACKOFF);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    struct FakeSource {
        frames_left: Option<u32>,
        error: &'static str,
    }

    impl FrameSource for FakeSource {
        fn description(&self) -> String {
            "fake".into()
        }

        fn next_frame(&mut self) -> Result<RgbImage, String> {
            std::thread::sleep(Duration::from_millis(1));
            match &mut self.frames_left {
                None => Ok(RgbImage::new(2, 2)),
                Some(0) => Err(self.error.to_string()),
                Some(n) => {
                    *n -= 1;
                    Ok(RgbImage::new(2, 2))
                }
            }
        }
    }

    fn fake(frames: Option<u32>) -> SourceOpener {
        Box::new(move || {
            Ok(Box::new(FakeSource {
                frames_left: frames,
                error: "unplugged",
            }) as Box<dyn FrameSource>)
        })
    }

    fn wait_until(cond: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        cond()
    }

    fn cams(indexes: &[u32]) -> Vec<CameraEntry> {
        indexes
            .iter()
            .map(|&index| CameraEntry {
                index,
                name: format!("cam{index}"),
            })
            .collect()
    }

    #[test]
    fn next_camera_cycles_and_wraps() {
        let list = cams(&[0, 2, 4]);
        assert_eq!(next_camera(&list, 0).unwrap().index, 2);
        assert_eq!(next_camera(&list, 4).unwrap().index, 0);
        assert_eq!(next_camera(&list, 7).unwrap().index, 0);
        assert_eq!(next_camera(&[], 0), None);
    }

    #[test]
    fn failed_open_reports_reason() {
        let cam = CameraHandle::start(Box::new(|| Err("no camera here".to_string())), || {});
        assert!(wait_until(|| matches!(
            cam.status(),
            CameraStatus::Failed { .. }
        )));
        assert_eq!(
            cam.status(),
            CameraStatus::Failed {
                reason: "no camera here".into()
            }
        );
        assert!(cam.latest_frame().is_none());
    }

    #[test]
    fn frames_are_published_with_increasing_seq() {
        let notified = Arc::new(AtomicUsize::new(0));
        let n = notified.clone();
        let cam = CameraHandle::start(fake(None), move || {
            n.fetch_add(1, Ordering::SeqCst);
        });
        assert!(wait_until(|| cam
            .latest_frame()
            .is_some_and(|f| f.seq >= 3)));
        assert_eq!(
            cam.status(),
            CameraStatus::Running {
                description: "fake".into()
            }
        );
        let a = cam.latest_frame().unwrap().seq;
        assert!(wait_until(|| cam.latest_frame().unwrap().seq > a));
        assert!(notified.load(Ordering::SeqCst) >= 3);
        assert!(cam.stop(Duration::from_secs(5)));
    }

    /// A driver that never returns a frame, like some do when the camera is unplugged.
    struct StuckSource;

    impl FrameSource for StuckSource {
        fn description(&self) -> String {
            "stuck".into()
        }

        fn next_frame(&mut self) -> Result<RgbImage, String> {
            std::thread::sleep(Duration::from_secs(30));
            Err("never".into())
        }
    }

    #[test]
    fn stopping_gives_up_on_a_stuck_driver() {
        let cam = CameraHandle::start(
            Box::new(|| Ok(Box::new(StuckSource) as Box<dyn FrameSource>)),
            || {},
        );
        assert!(wait_until(|| matches!(
            cam.status(),
            CameraStatus::Running { .. }
        )));
        let started = Instant::now();
        assert!(!cam.stop(Duration::from_millis(200)));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn stopping_a_working_camera_releases_it() {
        let cam = CameraHandle::start(fake(None), || {});
        assert!(wait_until(|| cam.latest_frame().is_some()));
        assert!(cam.stop(Duration::from_secs(5)));
    }

    #[test]
    fn crashing_camera_driver_is_reported_as_failed() {
        let cam = CameraHandle::start(Box::new(|| panic!("driver crashed")), || {});
        assert!(wait_until(|| matches!(
            cam.status(),
            CameraStatus::Failed { .. }
        )));
        let CameraStatus::Failed { reason } = cam.status() else {
            unreachable!()
        };
        assert_eq!(reason, "El controlador de la cámara falló.");
    }

    #[test]
    fn repeated_errors_mark_camera_failed() {
        let cam = CameraHandle::start(fake(Some(2)), || {});
        assert!(wait_until(|| matches!(
            cam.status(),
            CameraStatus::Failed { .. }
        )));
        let CameraStatus::Failed { reason } = cam.status() else {
            unreachable!()
        };
        assert!(reason.contains("unplugged"), "{reason}");
    }
}
