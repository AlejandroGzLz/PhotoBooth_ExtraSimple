//! The booth's state machine: what happens after someone presses the button.
//!
//! Time is passed in, so every rule is tested without sleeping.

use std::time::{Duration, Instant};

/// Presses this soon after the review starts are ignored (button-mashing).
pub const REVIEW_GRACE: Duration = Duration::from_secs(1);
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
    /// The session is over; the print is on screen.
    Review { started_at: Instant },
}

/// Something the app must do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    TakePhoto { shot: u32 },
}

#[derive(Debug, Clone)]
pub struct Booth {
    phase: Phase,
    shots: u32,
    countdown: Duration,
    review: Duration,
}

impl Booth {
    /// A booth taking `shots` photos per session (at least one).
    pub fn new(shots: u32, countdown: Duration, review: Duration) -> Booth {
        Booth {
            phase: Phase::Idle,
            shots: shots.max(1),
            countdown,
            review,
        }
    }

    pub fn shots(&self) -> u32 {
        self.shots
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Someone pressed the button.
    pub fn press(&mut self, now: Instant) {
        let start = match self.phase {
            Phase::Idle => true,
            Phase::Review { started_at } => {
                now.saturating_duration_since(started_at) >= REVIEW_GRACE
            }
            Phase::Countdown { .. } | Phase::Captured { .. } => false,
        };
        if start {
            self.phase = Phase::Countdown {
                shot: 1,
                started_at: now,
            };
        }
    }

    /// Moves time forward. Returns `TakePhoto` exactly once per countdown.
    pub fn tick(&mut self, now: Instant) -> Option<Action> {
        match self.phase {
            Phase::Countdown { shot, started_at }
                if now.saturating_duration_since(started_at) >= self.countdown =>
            {
                self.phase = Phase::Captured {
                    shot,
                    started_at: now,
                };
                Some(Action::TakePhoto { shot })
            }
            Phase::Captured { shot, started_at }
                if now.saturating_duration_since(started_at) >= SHOT_PAUSE =>
            {
                self.phase = if shot < self.shots {
                    Phase::Countdown {
                        shot: shot + 1,
                        started_at: now,
                    }
                } else {
                    Phase::Review { started_at: now }
                };
                None
            }
            Phase::Review { started_at }
                if now.saturating_duration_since(started_at) >= self.review =>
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

    /// The number to show during a countdown: 3, 2, 1.
    pub fn countdown_number(&self, now: Instant) -> Option<u64> {
        let Phase::Countdown { started_at, .. } = self.phase else {
            return None;
        };
        let remaining = self
            .countdown
            .saturating_sub(now.saturating_duration_since(started_at));
        let millis = u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX);
        (millis > 0).then(|| millis.div_ceil(1000))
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
        Booth::new(3, secs(3), secs(5))
    }

    #[test]
    fn starts_idle() {
        assert_eq!(booth().phase(), Phase::Idle);
    }

    #[test]
    fn zero_shots_means_one() {
        assert_eq!(Booth::new(0, secs(3), secs(5)).shots(), 1);
    }

    #[test]
    fn press_in_idle_starts_first_countdown() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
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
        b.press(t0 + ms(500));
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 1,
                started_at: t0
            }
        );
        b.tick(t0 + secs(3));
        b.press(t0 + secs(4));
        assert_eq!(
            b.phase(),
            Phase::Captured {
                shot: 1,
                started_at: t0 + secs(3)
            }
        );
    }

    #[test]
    fn countdown_numbers() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        for (at, n) in [
            (0, Some(3)),
            (1, Some(3)),
            (999, Some(3)),
            (1000, Some(2)),
            (2999, Some(1)),
            (3000, None),
        ] {
            assert_eq!(b.countdown_number(t0 + ms(at)), n, "at {at} ms");
        }
        assert_eq!(booth().countdown_number(t0), None);
    }

    #[test]
    fn full_session_takes_each_photo_once_in_order() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        assert_eq!(b.tick(t0 + ms(2999)), None);
        assert_eq!(b.tick(t0 + secs(3)), Some(Action::TakePhoto { shot: 1 }));
        assert_eq!(b.tick(t0 + secs(3) + ms(1)), None);
        assert_eq!(b.tick(t0 + ms(4499)), None);
        assert_eq!(b.tick(t0 + ms(4500)), None);
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 2,
                started_at: t0 + ms(4500)
            }
        );
        assert_eq!(b.tick(t0 + ms(7500)), Some(Action::TakePhoto { shot: 2 }));
        assert_eq!(b.tick(t0 + secs(9)), None);
        assert_eq!(b.tick(t0 + secs(12)), Some(Action::TakePhoto { shot: 3 }));
        assert_eq!(b.tick(t0 + ms(13500)), None);
        assert_eq!(
            b.phase(),
            Phase::Review {
                started_at: t0 + ms(13500)
            }
        );
        assert_eq!(b.tick(t0 + ms(18499)), None);
        assert_eq!(b.tick(t0 + ms(18500)), None);
        assert_eq!(b.phase(), Phase::Idle);
    }

    #[test]
    fn one_shot_booth_goes_from_capture_to_review() {
        let (mut b, t0) = (Booth::new(1, secs(3), secs(5)), Instant::now());
        b.press(t0);
        assert_eq!(b.tick(t0 + secs(3)), Some(Action::TakePhoto { shot: 1 }));
        b.tick(t0 + ms(4500));
        assert_eq!(
            b.phase(),
            Phase::Review {
                started_at: t0 + ms(4500)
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
    fn press_during_review_grace_is_ignored_then_starts_new_session() {
        let mut b = Booth::new(1, secs(3), secs(5));
        let t0 = Instant::now();
        b.press(t0);
        b.tick(t0 + secs(3));
        b.tick(t0 + ms(4500)); // review starts at 4.5 s
        b.press(t0 + ms(5499));
        assert!(matches!(b.phase(), Phase::Review { .. }));
        b.press(t0 + ms(5500));
        assert_eq!(
            b.phase(),
            Phase::Countdown {
                shot: 1,
                started_at: t0 + ms(5500)
            }
        );
    }

    #[test]
    fn reset_returns_to_idle() {
        let (mut b, t0) = (booth(), Instant::now());
        b.press(t0);
        b.reset();
        assert_eq!(b.phase(), Phase::Idle);
    }

    #[test]
    fn flash_fades_out_after_each_capture() {
        let (mut b, t0) = (booth(), Instant::now());
        assert_eq!(b.flash_alpha(t0), 0.0);
        b.press(t0);
        assert_eq!(b.flash_alpha(t0 + secs(1)), 0.0);
        b.tick(t0 + secs(3));
        let shot = t0 + secs(3);
        assert_eq!(b.flash_alpha(shot), 1.0);
        assert!((b.flash_alpha(shot + ms(200)) - 0.5).abs() < 1e-3);
        assert_eq!(b.flash_alpha(shot + ms(400)), 0.0);
    }
}
