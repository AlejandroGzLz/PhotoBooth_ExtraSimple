//! Which presses count for the on-screen keyboard.
//!
//! One touch must type once. egui-winit sends every finger as a `Touch`
//! event, and the first finger also as a pointer press right after it; Windows
//! may add a mouse press of its own a frame or more later. `Touches` counts
//! each finger once and ignores the mouse while a finger is down and for
//! `TOUCH_ECHO` after the last one lifted.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use eframe::egui::{Event, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};

/// How long the mouse stays ignored after a finger lifted: Windows' own press
/// for a touch can arrive that late.
#[allow(dead_code)] // used from Task 3
pub const TOUCH_ECHO: Duration = Duration::from_millis(500);

/// A finger with no news for this long counts as lifted (a lost End event).
#[allow(dead_code)] // used from Task 3
pub const LOST_TOUCH: Duration = Duration::from_secs(5);

/// The presses of one frame.
#[allow(dead_code)] // used from Task 3
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Presses {
    /// Where each press landed, in the order their events came.
    pub at: Vec<Pos2>,
    /// No finger is down and none lifted in the last `TOUCH_ECHO`.
    pub quiet: bool,
}

/// The fingers that are down, and when the last one lifted.
#[allow(dead_code)] // used from Task 3
#[derive(Debug, Default)]
pub struct Touches {
    /// Each finger down and when it was last heard from.
    fingers: BTreeMap<(TouchDeviceId, TouchId), Instant>,
    last_lift: Option<Instant>,
}

impl Touches {
    /// Reads one frame's events and says which presses count.
    #[allow(dead_code)] // used from Task 3
    pub fn read(&mut self, events: &[Event], now: Instant) -> Presses {
        // A finger without news for too long counts as lifted when it was
        // last heard from.
        let mut lift = self.last_lift;
        self.fingers.retain(|_, heard| {
            let lost = now.saturating_duration_since(*heard) >= LOST_TOUCH;
            if lost {
                lift = Some(lift.map_or(*heard, |l| l.max(*heard)));
            }
            !lost
        });
        self.last_lift = lift;

        let mut at = Vec::new();
        for event in events {
            match event {
                Event::Touch {
                    device_id,
                    id,
                    phase,
                    pos,
                    ..
                } => {
                    let key = (*device_id, *id);
                    match phase {
                        TouchPhase::Start => {
                            self.fingers.insert(key, now);
                            at.push(*pos);
                        }
                        TouchPhase::Move => {
                            self.fingers.insert(key, now);
                        }
                        TouchPhase::End | TouchPhase::Cancel => {
                            self.fingers.remove(&key);
                            self.last_lift = Some(now);
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if self.is_quiet(now) => {
                    at.push(*pos);
                }
                _ => {}
            }
        }
        Presses {
            at,
            quiet: self.is_quiet(now),
        }
    }

    fn is_quiet(&self, now: Instant) -> bool {
        self.fingers.is_empty()
            && self
                .last_lift
                .is_none_or(|lift| now.saturating_duration_since(lift) >= TOUCH_ECHO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, TouchDeviceId, TouchId, TouchPhase, pos2};

    fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_touch_is_one_press_with_the_pointer_press_it_brings() {
        let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
        // egui-winit: the Touch event, then the first finger as the pointer.
        let down = touches.read(
            &[
                touch(1, TouchPhase::Start, p),
                Event::PointerMoved(p),
                button(p, true),
            ],
            t0,
        );
        assert_eq!(
            down,
            Presses {
                at: vec![p],
                quiet: false
            }
        );
        let up = touches.read(
            &[
                touch(1, TouchPhase::End, p),
                button(p, false),
                Event::PointerGone,
            ],
            t0 + ms(80),
        );
        assert_eq!(
            up,
            Presses {
                at: vec![],
                quiet: false
            }
        );
    }

    #[test]
    fn the_mouse_waits_half_a_second_after_the_last_finger() {
        let (mut touches, t0) = (Touches::default(), Instant::now());
        let (p, q) = (pos2(300.0, 500.0), pos2(600.0, 500.0));
        touches.read(&[touch(1, TouchPhase::Start, p)], t0);
        // While the finger is down.
        assert_eq!(touches.read(&[button(q, true)], t0 + ms(100)).at, vec![]);
        touches.read(
            &[button(q, false), touch(1, TouchPhase::End, p)],
            t0 + ms(200),
        );
        // Windows' own press for the touch, 0.3 s after the lift.
        assert_eq!(touches.read(&[button(p, true)], t0 + ms(500)).at, vec![]);
        touches.read(&[button(p, false)], t0 + ms(550));
        // A real one, 0.6 s after it.
        assert_eq!(
            touches.read(&[button(q, true)], t0 + ms(800)),
            Presses {
                at: vec![q],
                quiet: true
            }
        );
    }

    #[test]
    fn a_mouse_alone_presses() {
        let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
        assert_eq!(
            touches.read(&[], t0),
            Presses {
                at: vec![],
                quiet: true
            }
        );
        assert_eq!(
            touches.read(&[Event::PointerMoved(p), button(p, true)], t0),
            Presses {
                at: vec![p],
                quiet: true
            }
        );
        assert_eq!(touches.read(&[button(p, false)], t0 + ms(50)).at, vec![]);
        let secondary = Event::PointerButton {
            pos: p,
            button: PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(touches.read(&[secondary], t0 + ms(100)).at, vec![]);
    }

    #[test]
    fn every_finger_presses_in_order() {
        let (mut touches, t0) = (Touches::default(), Instant::now());
        let (a, b, c) = (pos2(100.0, 500.0), pos2(200.0, 500.0), pos2(300.0, 500.0));
        let both = touches.read(
            &[
                touch(1, TouchPhase::Start, a),
                Event::PointerMoved(a),
                button(a, true),
                touch(2, TouchPhase::Start, b),
            ],
            t0,
        );
        assert_eq!(both.at, vec![a, b]);
        // A third finger while two are down: egui-winit gives it no pointer press.
        assert_eq!(
            touches
                .read(&[touch(3, TouchPhase::Start, c)], t0 + ms(50))
                .at,
            vec![c]
        );
        // One finger lifting leaves the others down.
        assert!(
            !touches
                .read(&[touch(1, TouchPhase::End, a)], t0 + ms(900))
                .quiet
        );
    }

    #[test]
    fn a_cancelled_touch_lifts_its_finger() {
        let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
        touches.read(&[touch(1, TouchPhase::Start, p)], t0);
        touches.read(&[touch(1, TouchPhase::Cancel, p)], t0 + ms(100));
        assert!(!touches.read(&[], t0 + ms(599)).quiet);
        assert!(touches.read(&[], t0 + ms(600)).quiet);
    }

    #[test]
    fn a_finger_without_news_for_five_seconds_counts_as_lifted() {
        let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
        touches.read(&[touch(1, TouchPhase::Start, p)], t0);
        assert_eq!(touches.read(&[button(p, true)], t0 + ms(4900)).at, vec![]);
        assert_eq!(touches.read(&[button(p, true)], t0 + ms(5000)).at, vec![p]);
        // News keeps a finger down.
        touches.read(&[touch(2, TouchPhase::Start, p)], t0 + ms(10_000));
        touches.read(&[touch(2, TouchPhase::Move, p)], t0 + ms(14_000));
        assert_eq!(touches.read(&[button(p, true)], t0 + ms(16_000)).at, vec![]);
        assert_eq!(
            touches.read(&[button(p, true)], t0 + ms(19_100)).at,
            vec![p]
        );
    }
}
