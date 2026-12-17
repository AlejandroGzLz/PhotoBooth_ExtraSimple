//! The four margins of a printer, each from 0 to 5 mm in half millimeters,
//! and the helpers the page and the file share.

use std::fmt;

/// The largest margin, in millimeters.
pub const MAX_MARGIN_MM: f32 = 5.0;
/// How much one touch of the margin buttons moves it, in millimeters.
pub const MARGIN_STEP_MM: f32 = 0.5;

/// A margin as the booth keeps it: from 0 to 5 mm in half millimeters.
/// `None` for NaN.
pub fn tidy_margin(value: f64) -> Option<f32> {
    if value.is_nan() {
        return None;
    }
    let step = f64::from(MARGIN_STEP_MM);
    let rounded = (value.clamp(0.0, f64::from(MAX_MARGIN_MM)) / step).round() * step;
    Some(rounded as f32)
}

/// Whether «−» and «+» are enabled: off at 0 and at the largest margin.
pub fn margin_buttons(mm: f32) -> (bool, bool) {
    (mm > 0.0, mm < MAX_MARGIN_MM)
}

/// The margin as the panel shows it: "0.0 mm" … "5.0 mm".
pub fn margin_text(mm: f32) -> String {
    format!("{mm:.1} mm")
}

/// A side of the print. «Arriba» is always the print's top (the template's
/// top), whichever way the page goes through the printer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    #[allow(dead_code)] // used from Task 4
    pub const ALL: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

    /// The file's key and the log's word.
    #[allow(dead_code)] // used from Task 4
    pub fn key(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
            Side::Left => "left",
            Side::Right => "right",
        }
    }

    /// The word on the margins page.
    #[allow(dead_code)] // used from Task 5
    pub fn label(self) -> &'static str {
        match self {
            Side::Top => "Arriba",
            Side::Bottom => "Abajo",
            Side::Left => "Izquierda",
            Side::Right => "Derecha",
        }
    }
}

/// The four margins of a printer, in millimeters; each side is always tidy.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Margins {
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

impl Margins {
    /// The four sides at one margin; all 0 for NaN.
    #[allow(dead_code)] // used from Task 3
    pub fn uniform(mm: f32) -> Margins {
        let mm = tidy_margin(f64::from(mm)).unwrap_or(0.0);
        Margins {
            top: mm,
            bottom: mm,
            left: mm,
            right: mm,
        }
    }

    pub fn get(&self, side: Side) -> f32 {
        match side {
            Side::Top => self.top,
            Side::Bottom => self.bottom,
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }

    fn slot(&mut self, side: Side) -> &mut f32 {
        match side {
            Side::Top => &mut self.top,
            Side::Bottom => &mut self.bottom,
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    /// Moves a side by `steps` half millimeters, stopping at 0 and 5, and
    /// returns it.
    #[allow(dead_code)] // used from Task 4
    pub fn step(&mut self, side: Side, steps: i32) -> f32 {
        let moved = f64::from(self.get(side)) + f64::from(steps) * f64::from(MARGIN_STEP_MM);
        let tidy = tidy_margin(moved).unwrap_or(0.0);
        *self.slot(side) = tidy;
        tidy
    }

    /// Keeps `value` as a side's margin, tidied. `false`, changing nothing,
    /// for NaN.
    #[allow(dead_code)] // used from Task 4
    pub fn set(&mut self, side: Side, value: f64) -> bool {
        match tidy_margin(value) {
            Some(mm) => {
                *self.slot(side) = mm;
                true
            }
            None => false,
        }
    }
}

impl fmt::Display for Margins {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "top {:.1}, bottom {:.1}, left {:.1}, right {:.1} mm",
            self.top, self.bottom, self.left, self.right
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Margins with the four sides as the file would set them: top, bottom, left, right.
    pub(crate) fn sides(mm: [f64; 4]) -> Margins {
        let mut margins = Margins::default();
        for (side, value) in Side::ALL.into_iter().zip(mm) {
            assert!(margins.set(side, value));
        }
        margins
    }

    #[test]
    fn the_margin_buttons_stop_at_the_ends() {
        assert_eq!(
            [0.0, 0.5, 4.5, 5.0].map(margin_buttons),
            [(false, true), (true, true), (true, true), (true, false)]
        );
        assert_eq!(
            [0.0, 1.5, 5.0].map(margin_text),
            ["0.0 mm", "1.5 mm", "5.0 mm"]
        );
    }

    #[test]
    fn each_side_steps_by_half_millimeters_from_0_to_5() {
        let mut margins = Margins::default();
        assert_eq!(
            [1, 1, -1, -3, 20, 1].map(|steps| margins.step(Side::Bottom, steps)),
            [0.5, 1.0, 0.5, 0.0, 5.0, 5.0]
        );
        assert_eq!(
            Side::ALL.map(|side| margins.get(side)),
            [0.0, 5.0, 0.0, 0.0]
        );
        assert!(!margins.set(Side::Top, f64::NAN) && margins.get(Side::Top) == 0.0);
    }

    #[test]
    fn one_margin_becomes_four_equal_sides() {
        assert_eq!(
            Side::ALL.map(|side| Margins::uniform(2.0).get(side)),
            [2.0; 4]
        );
        assert_eq!(Margins::uniform(1.26), sides([1.5; 4]));
        assert_eq!(Margins::uniform(7.0), sides([5.0; 4]));
        assert_eq!(Margins::uniform(f32::NAN), Margins::default());
    }

    #[test]
    fn the_log_and_the_page_name_the_four_sides() {
        assert_eq!(
            sides([1.5, 3.0, 1.5, 3.0]).to_string(),
            "top 1.5, bottom 3.0, left 1.5, right 3.0 mm"
        );
        assert_eq!(
            Margins::default().to_string(),
            "top 0.0, bottom 0.0, left 0.0, right 0.0 mm"
        );
        assert_eq!(Side::ALL.map(Side::key), ["top", "bottom", "left", "right"]);
        assert_eq!(
            Side::ALL.map(Side::label),
            ["Arriba", "Abajo", "Izquierda", "Derecha"]
        );
    }
}
