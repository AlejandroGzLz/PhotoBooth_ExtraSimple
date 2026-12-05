//! The booth's state machine: what happens after someone presses the button.
//!
//! Time is passed in, so every rule is tested without sleeping.
//!
//! A session runs Idle, then Countdown and Captured once per photo, then
//! Processing (the print is being made; presses are ignored), then Idle again.

use std::time::{Duration, Instant};

/// How long the white flash takes to fade after each photo.
pub const FLASH_DURATION: Duration = Duration::from_millis(400);
/// How long each photo stays on screen before the next countdown.
pub const SHOT_PAUSE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Live preview, waiting for someone to press the button.
    Idle,
    /// Counting down to photo number `shot` (from 1).
    Countdown { shot: u32, started_at: Instant },
    /// Photo number `shot` was just taken and is on screen.
    Captured { shot: u32, started_at: Instant },
    /// The photos are taken and the print is being made. Presses are ignored.
    Processing { started_at: Instant },
}

/// Something the app must do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The countdown now shows this number.
    Number(u64),
    TakePhoto {
        shot: u32,
    },
}

#[derive(Debug, Clone)]
pub struct Booth {
    phase: Phase,
    shots: u32,
    countdown: Duration,
    processing: Duration,
    /// The last number announced in the current countdown.
    announced: Option<u64>,
}

impl Booth {
    /// A booth taking `shots` photos per session (at least one).
    pub fn new(shots: u32, countdown: Duration, processing: Duration) -> Booth {
        Booth {
            phase: Phase::Idle,
            shots: shots.max(1),
            countdown,
            processing,
            announced: None,
        }
    }

    pub fn shots(&self) -> u32 {
        self.shots
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Someone pressed the button. Returns true when this started a session,
    /// which only happens in `Idle`.
    pub fn press(&mut self, now: Instant) -> bool {
        if self.phase != Phase::Idle {
            return false;
        }
        self.start_countdown(1, now);
        true
    }

    fn start_countdown(&mut self, shot: u32, now: Instant) {
        self.announced = None;
        self.phase = Phase::Countdown {
            shot,
            started_at: now,
        };
    }

    /// Moves time forward. Returns at most one action: `TakePhoto` when the
    /// countdown ends, otherwise `Number(n)` the first time the countdown
    /// shows `n`. Numbers skipped by a stall are never announced.
    pub fn tick(&mut self, now: Instant) -> Option<Action> {
        match self.phase {
            Phase::Countdown { shot, started_at } => {
                if now.saturating_duration_since(started_at) >= self.countdown {
                    self.phase = Phase::Captured {
                        shot,
                        started_at: now,
                    };
                    return Some(Action::TakePhoto { shot });
                }
                let number = self.countdown_number(now)?;
                if self.announced == Some(number) {
                    return None;
                }
                self.announced = Some(number);
                Some(Action::Number(number))
            }
            Phase::Captured { shot, started_at }
                if now.saturating_duration_since(started_at) >= SHOT_PAUSE =>
            {
                if shot < self.shots {
                    self.start_countdown(shot + 1, now);
                } else {
                    self.phase = Phase::Processing { started_at: now };
                }
                None
            }
            Phase::Processing { started_at }
                if now.saturating_duration_since(started_at) >= self.processing =>
            {
                self.phase = Phase::Idle;
                None
            }
            _ => None,
        }
    }

    /// Abandons the session, for example when a photo could not be taken.
    pub fn reset(&mut self) {
        self.phase = Phase::Idle;
    }

    /// The time left in the current countdown, `None` in any other phase.
    pub fn countdown_left(&self, now: Instant) -> Option<Duration> {
        let Phase::Countdown { started_at, .. } = self.phase else {
            return None;
        };
        Some(
            self.countdown
                .saturating_sub(now.saturating_duration_since(started_at)),
        )
    }

    /// The number to show during a countdown: 5, 4, 3, 2, 1 for a 5 s one.
    pub fn countdown_number(&self, now: Instant) -> Option<u64> {
        let left = self.countdown_left(now)?;
        let millis = u64::try_from(left.as_millis()).unwrap_or(u64::MAX);
        (millis > 0).then(|| millis.div_ceil(1000))
    }

    /// How much of "Procesando…" is left: 1.0 when it starts, 0.0 at its end,
    /// `None` in any other phase.
    pub fn processing_left(&self, now: Instant) -> Option<f32> {
        let Phase::Processing { started_at } = self.phase else {
            return None;
        };
        if self.processing.is_zero() {
            return Some(0.0);
        }
        let elapsed = now.saturating_duration_since(started_at);
        Some((1.0 - elapsed.as_secs_f32() / self.processing.as_secs_f32()).clamp(0.0, 1.0))
    }

    /// Opacity of the white flash: 1.0 right after a photo, fading to 0.0.
    pub fn flash_alpha(&self, now: Instant) -> f32 {
        let Phase::Captured { started_at, .. } = self.phase else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(started_at);
        (1.0 - elapsed.as_secs_f32() / FLASH_DURATION.as_secs_f32()).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn booth() -> Booth {
        Booth::new(3, secs(5), secs(20))
    }

    #[test]
    fn starts_idle() {
        assert_eq!(booth().phase(), Phase::Idle);
    }

    #[test]
    fn zero_shots_means_one() {
        assert_eq!(Booth::new(0, secs(5), secs(20)).shots(), 1);
    }

    #[test]
    fn press_in_idle_starts_first_countdown() {
        let (mut b, t0) = (booth(), Instant::now());
        assert!(b.press(t0));
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 1,
                started_at: t0
            }
        );
    }

    #[test]
    fn presses_during_a_session_are_ignored() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        assert!(!b.press(t0 + ms(500)));
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 1,
                started_at: t0
            }
        );
        b.tick(t0 + secs(5));
        assert!(!b.press(t0 + secs(6)));
        assert_eq!(
            b.phase(),
            Phase::Captured {
                shot: 1,
                started_at: t0 + secs(5)
            }
        );
    }

    #[test]
    fn countdown_numbers() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        for (at, n) in [
            (0, Some(5)),
            (1, Some(5)),
            (999, Some(5)),
            (1000, Some(4)),
            (2000, Some(3)),
            (3000, Some(2)),
            (4999, Some(1)),
            (5000, None),
        ] {
            assert_eq!(b.countdown_number(t0 + ms(at)), n, "at {at} ms");
        }
        assert_eq!(booth().countdown_number(t0), None);
    }

    #[test]
    fn countdown_left_counts_down() {
        let t0 = Instant::now();
        let mut b = Booth::new(3, Duration::from_secs(5), Duration::from_secs(20));
        assert_eq!(b.countdown_left(t0), None);
        assert!(b.press(t0));
        assert_eq!(
            b.countdown_left(t0 + Duration::from_millis(1500)),
            Some(Duration::from_millis(3500))
        );
        assert_eq!(
            b.countdown_left(t0 + Duration::from_secs(7)),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn each_number_is_announced_once_then_the_photo() {
        let (mut b, t0) = (booth(), Instant::now());
        assert!(b.press(t0));
        let heard: Vec<Action> = (0..=50)
            .filter_map(|step| b.tick(t0 + ms(step * 100)))
            .collect();
        assert_eq!(
            heard,
            [
                Action::Number(5),
                Action::Number(4),
                Action::Number(3),
                Action::Number(2),
                Action::Number(1),
                Action::TakePhoto { shot: 1 }
            ]
        );
    }

    #[test]
    fn a_stall_skips_numbers_instead_of_announcing_them_late() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        assert_eq!(b.tick(t0), Some(Action::Number(5)));
        assert_eq!(b.tick(t0 + ms(3500)), Some(Action::Number(2)));
        assert_eq!(b.tick(t0 + ms(3600)), None);
        assert_eq!(b.tick(t0 + ms(9000)), Some(Action::TakePhoto { shot: 1 }));
    }

    #[test]
    fn every_countdown_announces_its_own_numbers() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        b.tick(t0);
        assert_eq!(b.tick(t0 + secs(5)), Some(Action::TakePhoto { shot: 1 }));
        let next = t0 + secs(5) + SHOT_PAUSE;
        assert_eq!(b.tick(next), None); // the second countdown starts
        assert_eq!(b.tick(next + ms(16)), Some(Action::Number(5)));
    }

    #[test]
    fn full_session_takes_each_photo_once_in_order() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        let photos = |b: &mut Booth, at: Instant| {
            b.tick(at)
                .filter(|action| matches!(action, Action::TakePhoto { .. }))
        };
        assert_eq!(photos(&mut b, t0 + ms(4999)), None);
        assert_eq!(
            photos(&mut b, t0 + secs(5)),
            Some(Action::TakePhoto { shot: 1 })
        );
        assert_eq!(photos(&mut b, t0 + secs(5) + ms(1)), None);
        assert_eq!(photos(&mut b, t0 + ms(6499)), None);
        let second = t0 + ms(6500);
        assert_eq!(photos(&mut b, second), None);
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 2,
                started_at: second
            }
        );
        assert_eq!(
            photos(&mut b, second + secs(5)),
            Some(Action::TakePhoto { shot: 2 })
        );
        let third = second + secs(5) + SHOT_PAUSE;
        assert_eq!(photos(&mut b, third), None);
        assert_eq!(
            photos(&mut b, third + secs(5)),
            Some(Action::TakePhoto { shot: 3 })
        );
        let processing = third + secs(5) + SHOT_PAUSE;
        assert_eq!(photos(&mut b, processing), None);
        assert_eq!(
            b.phase(),
            Phase::Processing {
                started_at: processing
            }
        );
        assert_eq!(photos(&mut b, processing + ms(19_999)), None);
        assert_eq!(photos(&mut b, processing + secs(20)), None);
        assert_eq!(b.phase(), Phase::Idle);
    }

    #[test]
    fn one_shot_booth_goes_from_capture_to_processing() {
        let (mut b, t0) = (Booth::new(1, secs(5), secs(20)), Instant::now());
        b.press(t0);
        assert_eq!(b.tick(t0 + secs(5)), Some(Action::TakePhoto { shot: 1 }));
        b.tick(t0 + secs(5) + SHOT_PAUSE);
        assert_eq!(
            b.phase(),
            Phase::Processing {
                started_at: t0 + secs(5) + SHOT_PAUSE
            }
        );
    }

    #[test]
    fn late_tick_still_takes_one_photo() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        assert_eq!(b.tick(t0 + secs(10)), Some(Action::TakePhoto { shot: 1 }));
        assert_eq!(
            b.phase(),
            Phase::Captured {
                shot: 1,
                started_at: t0 + secs(10)
            }
        );
    }

    #[test]
    fn presses_during_processing_are_ignored_until_it_ends() {
        let (mut b, t0) = (Booth::new(1, secs(5), secs(20)), Instant::now());
        b.press(t0);
        b.tick(t0 + secs(5));
        b.tick(t0 + secs(5) + SHOT_PAUSE);
        let start = t0 + secs(5) + SHOT_PAUSE;
        assert_eq!(b.phase(), Phase::Processing { started_at: start });
        for later in [ms(500), ms(19_900)] {
            assert!(!b.press(start + later));
            b.tick(start + later);
            assert_eq!(b.phase(), Phase::Processing { started_at: start });
        }
        b.tick(start + secs(20));
        assert_eq!(b.phase(), Phase::Idle);
        assert!(b.press(start + secs(21)));
    }

    #[test]
    fn processing_left_counts_down() {
        let (mut b, t0) = (Booth::new(1, secs(5), secs(20)), Instant::now());
        assert_eq!(b.processing_left(t0), None);
        b.press(t0);
        b.tick(t0 + secs(5));
        let start = t0 + secs(5) + SHOT_PAUSE;
        b.tick(start);
        assert_eq!(b.processing_left(start), Some(1.0));
        assert_eq!(b.processing_left(start + secs(10)), Some(0.5));
        assert_eq!(b.processing_left(start + secs(30)), Some(0.0));
    }

    #[test]
    fn reset_returns_to_idle() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        b.reset();
        assert_eq!(b.phase(), Phase::Idle);
    }

    #[test]
    fn reset_mid_countdown_takes_no_photo() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        b.reset();
        assert_eq!(b.tick(t0 + secs(5)), None);
        assert_eq!(b.phase(), Phase::Idle);
    }

    #[test]
    fn flash_fades_out_after_each_capture() {
        let (mut b, t0) = (booth(), Instant::now());
        assert_eq!(b.flash_alpha(t0), 0.0);
        b.press(t0);
        assert_eq!(b.flash_alpha(t0 + secs(1)), 0.0);
        b.tick(t0 + secs(5));
        let shot = t0 + secs(5);
        assert_eq!(b.flash_alpha(shot), 1.0);
        assert!((b.flash_alpha(shot + ms(200)) - 0.5).abs() < 1e-3);
        assert_eq!(b.flash_alpha(shot + ms(400)), 0.0);
    }
}
