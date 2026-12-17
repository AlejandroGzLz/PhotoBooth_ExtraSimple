# Print Color Adjustment Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Four color adjustments per printer («Saturación», «Cian», «Magenta», «Amarillo», −50 to +50 in steps of 5), set by touch in a «Color de la impresión» page opened from «Configuración», kept in `impresoras.toml`, applied only to the image sent to that printer, with «Imprimir prueba» to print the last print again.

**Architecture:** As everywhere in the program, pure functions carry the behavior and its tests: the values and the image adjustment (`print/color.rs`), the file that now keeps margins and colors (`print/printers.rs`, renamed from `margins.rs`), the newest saved print (`storage.rs`), what is sent to a printer and the test print (`print/printer.rs`), the color page's state, layout and drawing (`ui/print_color.rs`) and «Configuración»'s pages (`ui/maintenance.rs`). The app (`ui/mod.rs`, `ui/event_screen.rs`, `ui/booth_screen.rs`) wires them. No Windows-only code changes.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), image 0.25 and toml 1 (already used), chrono, tempfile (tests); Xvfb, xdotool and ImageMagick for the walk.

**Spec:** `docs/superpowers/specs/2026-12-09-print-color-design.md` (approved by the owner on 2026-12-09, commit 3a65f3d). Read it before each task: it holds the reasons and every Spanish text; this plan holds the names, values and tests. The mockups are `Configuracion-Color.dc.html` and `Color-Impresion.dc.html` in `docs/superpowers/specs/2026-12-04-backgrounds/`.

## Global Constraints

- The booth runs Windows 10 or 11 on a 1920 × 1080 touch monitor, zoomed to 1280 × 720 points (one point is 1.5 pixels), and prints on a «Canon G1010 series». The program still builds, lints and passes its tests on Ubuntu, Windows and macOS (CI).
- Rust 2024, eframe 0.38 with `eframe::Renderer::Glow`. harfrust 0.15.0, skrifa 0.49.0 and vello_cpu 0.4.0 stay as they are.
- No new dependency: `Cargo.toml` and `Cargo.lock` do not change.
- Positions and sizes are the mockups', in the 1280 × 720 design box; `ui::ui_scale` does not change.
- On-screen text is Spanish with "tú", exactly as the spec quotes it; the texts in this plan are copied from it. Code, comments, logs, docs and commit messages are in English. The log writes signs in ASCII (`+10`, `-15`).
- The values: whole numbers from −50 to +50 in steps of 5, 0 by default. Saturation first: k = 1 + s / 100, Y = 0.299 R + 0.587 G + 0.114 B, each channel Y + (value − Y) × k, rounded (halves away from zero) and clamped to 0…255. Then the inks, R for «Cian», G for «Magenta», B for «Amarillo»: round(255 × (x / 255)^γ) with γ = 2^(v / 50). On the 8-bit values as stored.
- The anti-goals hold everywhere: the saved photos, the saved print, «Procesando…» and the preview never change with the values; with all four at 0 the image sent is today's, untouched; saving the colors never loses the margins, nor the other way round; «Configuración» still fits 1280 × 720; black stays black and white stays white; a test print never blocks the screen and never runs twice at once.
- Tests never print, never open windows and never start a process. File tests work only inside `tempfile::tempdir()`.
- Dead code: an item nothing reachable from `main` uses yet gets `#[allow(dead_code)] // used from Task N`, and Task N removes the marker. A new module whose items all wait for later tasks may carry one such marker on its `mod` line instead. At the end, `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'` prints nothing.
- Before every commit: `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- No Windows-only code changes: `print/windows.rs` and the `#[cfg(windows)]` `print_directly` stay as they are. A task that must touch `#[cfg(windows)]` code type-checks it as CLAUDE.md (Gotchas) says and waits for "Lint and test (windows-latest)" before the next task.
- Branch `claude/nifty-newton-jyddwg`; push with `git push -u origin claude/nifty-newton-jyddwg` after Tasks 4 and 7. Every commit message ends with the session's two attribution lines. [AlejandroGzLz/PhotoBooth_ExtraSimple#5](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/pull/5) stays a draft: never mark it ready, never merge it.

## Review Focus

1. **Vivid colors that «Saturación» +50 pushes past 0 or 255** (a red dress, a blue balloon). Expected: they stop at 0 and 255; they never wrap around to the other end. Pinned by `vivid_colors_stop_at_the_ends_under_saturation` in Task 1.
2. **Windows' own mouse press after a touch that switches pages** («Color de la impresión», «Regresar»). It can come a frame or more after the finger (decision 2 of the booth feedback design) and land outside the page that just opened, or on «Cerrar» under «Regresar». Expected: the page that opened stays, and nothing on it is pressed, as the keyboard's shield does after «Listo». Pinned by `after_a_switch_the_screen_is_covered_until_the_presses_are_quiet` in Task 5.
3. **Esc, F11 and the camera keys while «Color de la impresión» shows.** Expected: Esc goes back to «Configuración» and never counts toward the two Esc that quit; F11 and the camera keys do nothing, as while «Configuración» shows. Pinned by `the_color_page_keeps_the_panel_open` in Task 6: the panel stays open, so `ui()` keeps blocking them as it does today.
4. **«Configuración»'s jobs ending while «Color de la impresión» shows** (a check started, then the color page opened). Expected: the result, and its offer to reinstall, are in «Configuración» when it comes back. Pinned by `jobs_report_into_configuracion_while_the_color_page_shows` in Task 6.
5. **Saved prints the booth did not leave the usual way:** a newer day folder without prints, a folder named like a print, a file where a day folder would be, a gray JPEG saved by another program. Expected: the first three are skipped, and the gray print is read and sent like any other. Pinned by `the_newest_print_comes_from_the_newest_day_that_has_one` in Task 3 and `a_gray_print_reaches_the_printer` in Task 4.

## Calls this plan makes

The spec leaves these to the builder.

- **Modules and names.** New: `print/color.rs` and `ui/print_color.rs`. `print/margins.rs` becomes `print/printers.rs` (`git mv`): `Margins` → `PrinterSettings`, `MARGINS_FILE` → `PRINTERS_FILE`, `get` → `margin`, `step` → `step_margin`. The app field `margins` becomes `printers`, and `margin_unsaved` becomes `unsaved: Unsaved`.
- **One pass over the image:** saturation per pixel in `f64`, then three tables of 256 values, one per channel (the identity for a value of 0). `adjust` returns `Cow::Borrowed` when all four are 0, so nothing is copied.
- **Where the adjustment happens:** inside `send_print`, through `image_for`, which adjusts only for `PrintTarget::Printer`. The print job saves and shows the print it composed and hands that same print to `send_print`, so the saved print and «Procesando…» never see the adjustment.
- **The file:** `to_toml` always writes both tables (`[margins_mm]` and `[colors]`; an empty one is a bare header). The `toml` crate sorts tables and keys, so `[colors…]` comes first and `cyan` before `saturation`.
- **The unsaved messages:** `Unsaved { margin, colors }` with `record(change, saved)`: a failed save marks only its own kind, and any save that succeeds clears both (it wrote both).
- **The newest print:** two pure functions on names (`days_newest_first`, `newest_print_name`) and `newest_print` on disk, in `storage.rs`, beside the cleanup that reads the same day folders. A folder that is missing is silent; one that cannot be listed for another reason is skipped with a warning.
- **The test print:** `print_test` in `printer.rs` finds, reads, adjusts and sends, and returns how it ended (`TestPrintEnd`). Its Spanish texts and its state (`TestPrint`: ready, on its way, ended) live with the page in `ui/print_color.rs`. A finished test is forgotten each time the color page opens.
- **Pages, not two panels:** «Color de la impresión» is a page of the «Configuración» panel (`MaintenancePanel::show_colors`, `back`, `shows_colors`), so the panel stays open while it shows: the form's keys stay blocked, Esc goes back instead of counting toward quitting, and «Configuración»'s jobs keep reporting into it.
- **The cover after a switch** (Review Focus 2): after the page changes, an unseen area over the whole screen, above the panel (`Order::Tooltip`), takes every press until no finger is down and 0.5 s have passed since the last one lifted (`Presses::quiet`). It is the keyboard shield's rule. With a mouse or a key the presses are already quiet, so it never shows.
- **Shared look:** `maintenance.rs` gives `show_framed` (the dimmed screen, the panel's fill, border, corner and shadow, Esc and a tap outside) and `row_items` (a row's four items, 10 apart) to both pages.
- **The color page's sizes**, in points from its top-left corner (spec decision 6): the title (36, 28), 1160 × 44; the name (36, 92), 360 × 24; the rows at y 130, 208, 286 and 364, each the label (110), «−» (64 × 64), the value (80) and «+» (64 × 64), 10 apart, from x 36; the note (436, 92), 760 wide, as tall as its text (3 rows: 66); the test row 14 under the note, as tall as the taller of 64 and its text, with «Imprimir prueba» (260 × 64) at x 436 and its text (480 wide, at most 4 rows) at x 716, both centered on the row; «Regresar» (120 × 64) at x 1076, 20 under the left column (y 448). The page is 540 tall.
- **The logs:** each step `Printer "Canon G1010 series": colors saturation +10, cyan 0, magenta 0, yellow +15, saved in impresoras.toml` (or `…, not saved: <reason>`); each event print to a printer `Printer "Canon G1010 series": colors …`; each test print the file, the printer, the colors and the margin when it starts, then how it ended.

---

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/print/color.rs` (new), `src/print/mod.rs` | The four values: steps, text, the log's words; the adjustment of an image | 1 |
| `src/print/printers.rs` (renamed from `margins.rs`) | `impresoras.toml`: margins and colors; which messages say a save failed | 2 |
| `src/storage.rs` | The newest saved print | 3 |
| `src/print/printer.rs` | Sending with the colors (`image_for`); the test print (`print_test`) | 4 |
| `src/ui/booth_screen.rs` | The print job sends with the event printer's colors and logs them | 2, 4 |
| `src/ui/print_color.rs` (new) | The color page: its texts, the test print's state, its layout and drawing, the cover after a switch | 5 |
| `src/ui/maintenance.rs` | «Configuración»: the shared look, the «Color de la impresión» button, the two texts, the pages | 2, 5, 6 |
| `src/ui/mod.rs`, `src/ui/event_screen.rs` | The app's fields; which page shows; the steps and their saving; the test print's job and result | 2, 6 |
| `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-08-booth-feedback-design.md` | Docs | 7 |

---

### Task 1: The color values and the adjustment

**Files:**
- Create: `src/print/color.rs`
- Modify: `src/print/mod.rs` (`pub mod color;`)

**Interfaces:**
- Produces, in `print::color` (used from Tasks 2, 4 and 5):
  - `pub const COLOR_STEP: i32 = 5;` and `pub const MAX_COLOR: i32 = 50;`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Adjustment { Saturation, Cyan, Magenta, Yellow }` with `pub const ALL: [Adjustment; 4]` in that order (the page's rows), `pub fn key(self) -> &'static str` (`"saturation"`, `"cyan"`, `"magenta"`, `"yellow"`: the file's keys and the log's words) and `pub fn label(self) -> &'static str` («Saturación», «Cian», «Magenta», «Amarillo»).
  - `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub struct PrintColors` (private fields: every value always a multiple of 5 within ±50):
    - `pub fn get(&self, which: Adjustment) -> i32`
    - `pub fn step(&mut self, which: Adjustment, steps: i32) -> i32`: moves it by `steps × 5`, clamped to ±50, and returns it.
    - `pub fn set(&mut self, which: Adjustment, value: f64) -> bool`: keeps `tidy_color(value)`; `false`, changing nothing, for NaN.
    - `pub fn is_neutral(&self) -> bool`: all four at 0.
    - `impl fmt::Display`: `saturation +10, cyan 0, magenta -15, yellow +15`.
  - `pub fn tidy_color(value: f64) -> Option<i32>`: `None` for NaN; else clamped to −50…50, then rounded to the nearest multiple of 5, halves away from zero.
  - `pub fn color_text(value: i32) -> String`: «+15», «0», «−15» (the minus is U+2212).
  - `pub fn color_buttons(value: i32) -> (bool, bool)`: whether «−» and «+» are enabled.
  - `pub fn adjust<'a>(image: &'a RgbImage, colors: &PrintColors) -> Cow<'a, RgbImage>`: the image itself when `is_neutral`, else an adjusted copy (Global Constraints' math).

- [ ] **Step 1: Write the failing tests** (in `color.rs`)

```rust
use super::*;
use image::Rgb;

/// Colors with each of `values` set as the file would set them.
fn with(values: &[(Adjustment, f64)]) -> PrintColors {
    let mut colors = PrintColors::default();
    for &(which, value) in values {
        assert!(colors.set(which, value));
    }
    colors
}

#[test]
fn steps_are_fives_from_minus_50_to_50() {
    let mut colors = PrintColors::default();
    assert_eq!(
        [1, 1, -3, -20, -1, 30].map(|steps| colors.step(Adjustment::Yellow, steps)),
        [5, 10, -5, -50, -50, 50]
    );
    assert_eq!(Adjustment::ALL.map(|which| colors.get(which)), [0, 0, 0, 50]);
    assert!(PrintColors::default().is_neutral() && !colors.is_neutral());
}

#[test]
fn values_are_kept_as_multiples_of_5_from_minus_50_to_50() {
    let read = [52.0, 12.0, 13.0, 12.5, -12.5, -52.0, 7.0, f64::INFINITY, f64::NEG_INFINITY];
    assert_eq!(read.map(tidy_color), [50, 10, 15, 15, -15, -50, 5, 50, -50].map(Some));
    assert_eq!(tidy_color(f64::NAN), None);
    let mut colors = with(&[(Adjustment::Cyan, 12.5)]);
    assert!(!colors.set(Adjustment::Cyan, f64::NAN));
    assert_eq!(colors.get(Adjustment::Cyan), 15);
}

#[test]
fn values_show_their_sign() {
    assert_eq!(
        [15, 0, -15, 50, -50].map(color_text),
        ["+15", "0", "\u{2212}15", "+50", "\u{2212}50"]
    );
    assert_eq!(
        [-50, -45, 0, 45, 50].map(color_buttons),
        [(false, true), (true, true), (true, true), (true, true), (true, false)]
    );
}

#[test]
fn the_log_and_the_page_name_the_four() {
    let colors = with(&[
        (Adjustment::Saturation, 10.0),
        (Adjustment::Magenta, -15.0),
        (Adjustment::Yellow, 15.0),
    ]);
    assert_eq!(colors.to_string(), "saturation +10, cyan 0, magenta -15, yellow +15");
    assert_eq!(Adjustment::ALL.map(Adjustment::key), ["saturation", "cyan", "magenta", "yellow"]);
    assert_eq!(Adjustment::ALL.map(Adjustment::label), ["Saturación", "Cian", "Magenta", "Amarillo"]);
}

#[test]
fn all_at_zero_sends_the_print_untouched() {
    let print = RgbImage::from_fn(3, 2, |x, y| Rgb([x as u8 * 90, y as u8 * 120, 7]));
    let sent = adjust(&print, &PrintColors::default());
    assert!(matches!(sent, Cow::Borrowed(_)));
    assert_eq!(*sent, print);
}

#[test]
fn the_designs_examples() {
    use Adjustment::{Cyan, Magenta, Saturation, Yellow};
    let cases: [(&[(Adjustment, f64)], [u8; 3], [u8; 3]); 8] = [
        (&[(Yellow, 50.0)], [128, 128, 128], [128, 128, 64]),
        (&[(Yellow, 10.0)], [128, 128, 128], [128, 128, 116]),
        (&[(Yellow, -50.0)], [128, 128, 128], [128, 128, 181]),
        (&[(Saturation, 50.0)], [200, 100, 100], [235, 85, 85]),
        (&[(Saturation, -50.0)], [200, 100, 100], [165, 115, 115]),
        (&[(Saturation, 10.0), (Yellow, 15.0)], [240, 210, 60], [244, 211, 31]),
        (&[(Cyan, 50.0)], [128, 128, 128], [64, 128, 128]),
        (&[(Magenta, 50.0)], [128, 128, 128], [128, 64, 128]),
    ];
    for (values, pixel, expected) in cases {
        let print = RgbImage::from_pixel(1, 1, Rgb(pixel));
        assert_eq!(adjust(&print, &with(values)).get_pixel(0, 0).0, expected, "{values:?}");
    }
}

#[test]
fn black_white_and_grays_stay_under_every_value() {
    let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
    let ends = RgbImage::from_fn(2, 1, |x, _| Rgb([if x == 0 { 0 } else { 255 }; 3]));
    for step in -10..=10 {
        let value = f64::from(step * 5);
        let saturation = with(&[(Adjustment::Saturation, value)]);
        assert_eq!(*adjust(&grays, &saturation), grays, "saturation {value}");
        let all = with(&Adjustment::ALL.map(|which| (which, value)));
        assert_eq!(*adjust(&ends, &all), ends, "all four at {value}");
    }
}

#[test]
fn each_ink_changes_only_its_channel() {
    let print = RgbImage::from_fn(16, 16, |x, y| {
        Rgb([(x * 16) as u8, (y * 16) as u8, (x * 8 + y * 8) as u8])
    });
    let inks = [Adjustment::Cyan, Adjustment::Magenta, Adjustment::Yellow];
    for (channel, which) in inks.into_iter().enumerate() {
        let sent = adjust(&print, &with(&[(which, 25.0)]));
        for (before, after) in print.pixels().zip(sent.pixels()) {
            for other in (0..3).filter(|&c| c != channel) {
                assert_eq!(after.0[other], before.0[other], "{which:?}");
            }
            assert!(after.0[channel] <= before.0[channel], "{which:?}: more ink is a darker value");
        }
    }
}

#[test]
fn vivid_colors_stop_at_the_ends_under_saturation() {
    // At +50 this red goes past 255, and its green and blue below 0.
    let print = RgbImage::from_pixel(1, 1, Rgb([240, 20, 20]));
    let sent = adjust(&print, &with(&[(Adjustment::Saturation, 50.0)]));
    assert_eq!(sent.get_pixel(0, 0).0, [255, 0, 0]);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked print::color::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement `print/color.rs`**

`adjust` in one pass, as "Calls this plan makes" says: when s ≠ 0, Y in `f64` in the spec's order (`0.299 * r + 0.587 * g + 0.114 * b`), each channel `(y + (c - y) * k).round().clamp(0.0, 255.0) as u8`; then the three tables, built with `powf` and `round`. The module's items wait for Tasks 2, 4 and 5 (dead-code marker on `pub mod color;`).

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "The print colors: four values per printer and the adjustment of the image"

---

### Task 2: One file for the margins and the colors

**Files:**
- Rename: `src/print/margins.rs` → `src/print/printers.rs` (`git mv`; `print/mod.rs` declares `pub mod printers;`)
- Modify: `src/ui/mod.rs`, `src/ui/event_screen.rs`, `src/ui/booth_screen.rs`, `src/ui/maintenance.rs` (the renamed names only)

**Interfaces:**
- Consumes: Task 1's `Adjustment`, `PrintColors` (`set`, `step`, `get`, `Display`).
- Produces, in `print::printers`:
  - `pub const PRINTERS_FILE: &str = "impresoras.toml";` `MAX_MARGIN_MM`, `MARGIN_STEP_MM` and `tidy_margin` as today.
  - `#[derive(Debug, Clone, Default, PartialEq)] pub struct PrinterSettings { margins: BTreeMap<String, f32>, colors: BTreeMap<String, PrintColors> }`, the names exactly as Windows lists them:
    - `pub fn margin(&self, printer: &str) -> f32` and `pub fn step_margin(&mut self, printer: &str, steps: i32) -> f32`: today's `get` and `step`.
    - `pub fn colors(&self, printer: &str) -> PrintColors`: all 0 for a printer never adjusted (used from Task 4).
    - `pub fn step_color(&mut self, printer: &str, which: Adjustment, steps: i32) -> i32`: keeps the printer's entry even when it is back at 0, and returns the new value (used from Task 6).
    - `from_toml`, `to_toml`, `load` and `save` as today, for both tables. `[colors."<printer>"]` holds `saturation`, `cyan`, `magenta` and `yellow`, written as integers; a missing key is 0.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Change { Margin, Colors }` and `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub struct Unsaved { pub margin: bool, pub colors: bool }` with `pub fn record(&mut self, change: Change, saved: bool)`.
- In the app: `printers: PrinterSettings` (loaded from `PRINTERS_FILE`, its warnings logged as today) and `unsaved: Unsaved`. `step_margin` records `Change::Margin`; `margin_view(target: &PrintTarget, printers: &PrinterSettings, unsaved: bool)` takes `self.unsaved.margin`; the booth's print job takes `self.printers.margin(name)`.

Warnings are English log lines, one per thing skipped, each naming the printer and what was wrong: `impresoras.toml: colors is not a table; skipped`, `impresoras.toml: the colors of "c" are not a table; skipped`, `impresoras.toml: the cyan of "b" is not a number; skipped`, `impresoras.toml: the colors of "b" have an unknown key "brillo"; skipped`.

- [ ] **Step 1: Rename, then write the failing tests** (in `printers.rs`)

The nine tests of `margins.rs` keep their assertions with the new names; `a_save_that_fails_says_so_and_keeps_the_margin` becomes the last test below. New:

```rust
#[test]
fn todays_file_reads_with_every_color_at_zero() {
    let (settings, warnings) =
        PrinterSettings::from_toml("[margins_mm]\n\"Canon G1010 series\" = 1.0\n").unwrap();
    assert_eq!(settings.margin("Canon G1010 series"), 1.0);
    assert_eq!((settings.colors("Canon G1010 series"), warnings.len()), (PrintColors::default(), 0));
}

#[test]
fn the_colors_read_as_the_design_shows() {
    let text = "[margins_mm]\n\"Canon G1010 series\" = 1.0\n\n[colors.\"Canon G1010 series\"]\nsaturation = 10\ncyan = 0\nmagenta = 0\nyellow = 15\n";
    let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        settings.colors("Canon G1010 series").to_string(),
        "saturation +10, cyan 0, magenta 0, yellow +15"
    );
    let written = settings.to_toml();
    // Whole lines, so that `saturation = 10.0` would not pass.
    for line in ["[colors.\"Canon G1010 series\"]", "saturation = 10", "cyan = 0", "yellow = 15", "\"Canon G1010 series\" = 1.0"] {
        assert!(written.lines().any(|l| l == line), "{line}: {written}");
    }
}

#[test]
fn margins_and_colors_round_trip_together_whatever_the_names() {
    let names = ["Canon G1010 series", "Impresora de María (copia 1)", "HP \"Sala\" [2]", "EPSON L8050 Series.Fotos", "a=b # c"];
    let mut settings = PrinterSettings::default();
    for (steps, name) in (1..).zip(names) {
        settings.step_margin(name, steps);
        settings.step_color(name, Adjustment::Yellow, steps);
        settings.step_color(name, Adjustment::Saturation, -steps);
    }
    // Adjusted, then back at 0: still written, as a margin at 0 is.
    settings.step_color("Solo colores", Adjustment::Cyan, 1);
    settings.step_color("Solo colores", Adjustment::Cyan, -1);
    assert_eq!(PrinterSettings::from_toml(&settings.to_toml()).unwrap(), (settings, vec![]));
}

#[test]
fn odd_colors_are_clamped_rounded_or_skipped() {
    let text = "[colors]\nc = 3\n\n[colors.a]\nsaturation = 52\ncyan = 12\nmagenta = 13.0\nyellow = 12.5\n\n[colors.b]\nyellow = -12.5\ncyan = nan\nmagenta = \"10\"\nbrillo = 5\n";
    let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
    let values = |name: &str| Adjustment::ALL.map(|which| settings.colors(name).get(which));
    assert_eq!((values("a"), values("b"), values("c")), ([50, 10, 15, 15], [0, 0, 0, -15], [0; 4]));
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    for word in ["\"c\"", "cyan", "magenta", "brillo"] {
        assert!(warnings.iter().any(|w| w.contains(word)), "{word}: {warnings:?}");
    }
    let (settings, warnings) = PrinterSettings::from_toml("colors = 3\n[margins_mm]\np = 1.0\n").unwrap();
    assert_eq!((settings.margin("p"), settings.colors("p"), warnings.len()), (1.0, PrintColors::default(), 1));
}

#[test]
fn saving_one_kind_keeps_the_other() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(PRINTERS_FILE);
    let mut settings = PrinterSettings::default();
    settings.step_margin("Canon G1010 series", 2);
    settings.save(&path).unwrap();
    settings.step_color("Canon G1010 series", Adjustment::Yellow, 3);
    settings.save(&path).unwrap();
    let (mut read, warnings) = PrinterSettings::load(&path);
    let yellow = |s: &PrinterSettings| s.colors("Canon G1010 series").get(Adjustment::Yellow);
    assert_eq!((read.margin("Canon G1010 series"), yellow(&read), warnings.len()), (1.0, 15, 0));
    read.step_margin("Canon G1010 series", 1);
    read.save(&path).unwrap();
    assert_eq!(yellow(&PrinterSettings::load(&path).0), 15);
}

#[test]
fn a_failed_save_shows_only_its_own_message_until_a_save_succeeds() {
    let mut unsaved = Unsaved::default();
    unsaved.record(Change::Colors, false);
    assert_eq!(unsaved, Unsaved { margin: false, colors: true });
    unsaved.record(Change::Margin, false);
    assert_eq!(unsaved, Unsaved { margin: true, colors: true });
    unsaved.record(Change::Colors, true);
    assert_eq!(unsaved, Unsaved::default(), "a save writes both kinds, so it clears both messages");
}

#[test]
fn a_save_that_fails_says_so_and_keeps_the_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut settings = PrinterSettings::default();
    settings.step_margin("Canon G1010 series", 2);
    settings.step_color("Canon G1010 series", Adjustment::Yellow, 3);
    let error = settings.save(&dir.path().join("no-existe").join(PRINTERS_FILE)).unwrap_err();
    assert!(format!("{error:#}").contains(PRINTERS_FILE), "{error:#}");
    assert_eq!(settings.margin("Canon G1010 series"), 1.0);
    assert_eq!(settings.colors("Canon G1010 series").get(Adjustment::Yellow), 15);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked printers::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** — reading follows `[margins_mm]`'s code: `toml::Value::{Float, Integer, Table}` and `PrintColors::set`. Then rename the uses in the app (`margins` → `printers`, `margin_unsaved` → `unsaved`, `MARGINS_FILE` → `PRINTERS_FILE`); the margin's behavior and its log line do not change.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass (the panel's tests included), no warnings.

- [ ] **Step 5: Commit** — "impresoras.toml keeps each printer's colors beside its margin"

---

### Task 3: The newest saved print

**Files:**
- Modify: `src/storage.rs`

**Interfaces:**
- Produces, in `storage` (used from Task 4):
  - `pub fn days_newest_first(names: &[String]) -> Vec<String>`: the names that are day folders (a real date written `AAAA-MM-DD`, as `plan_cleanup` reads them), newest first. `plan_cleanup` and this share one private `fn day_of(name: &str) -> Option<NaiveDate>`.
  - `pub fn newest_print_name(names: &[String]) -> Option<String>`: the greatest name that starts with `photobooth_` and ends with `.jpg`.
  - `pub fn newest_print(output_dir: &Path) -> Option<PathBuf>`: lists the folders directly inside `output_dir` (as `clean_old_days` does), and for each day folder, newest first, the files (not folders) in its `impresiones`; returns the first day's newest print. A folder that is missing counts as holding no prints; one that cannot be listed for another reason too, with a `log::warn!` naming it.

- [ ] **Step 1: Write the failing tests** (in `storage`'s tests, with its `names` helper)

```rust
#[test]
fn the_newest_day_folders_come_first() {
    let list = names(&["2026-12-08", "fiesta", "2026-12-09", "2025-13-01", "2026-12-9", "2026-02-30", "2026-12-10-copia", "2026-11-30"]);
    assert_eq!(days_newest_first(&list), names(&["2026-12-09", "2026-12-08", "2026-11-30"]));
}

#[test]
fn the_newest_print_is_the_greatest_name() {
    let list = names(&[
        "photobooth_20261209_153000_print.jpg",
        "photobooth_20261209_153000_print_2.jpg",
        "photobooth_20261209_120000_print.jpg",
        "notas.txt",
        "copia_photobooth_20261209_235959_print.jpg",
        "photobooth_20261209_235959_print.png",
    ]);
    assert_eq!(newest_print_name(&list).as_deref(), Some("photobooth_20261209_153000_print_2.jpg"));
    assert_eq!(newest_print_name(&names(&["notas.txt"])), None);
}

#[test]
fn the_newest_print_comes_from_the_newest_day_that_has_one() {
    let dir = tempfile::tempdir().unwrap();
    let put = |day: &str, name: &str| {
        let prints = dir.path().join(day).join(PRINTS_DIR);
        std::fs::create_dir_all(&prints).unwrap();
        std::fs::write(prints.join(name), b"x").unwrap();
    };
    put("2026-12-08", "photobooth_20261208_200000_print.jpg");
    put("2026-12-09", "photobooth_20261209_153000_print.jpg");
    put("2026-12-09", "photobooth_20261209_153000_print_2.jpg");
    put("2026-12-10", "notas.txt"); // a newer day without prints
    put("fiesta", "photobooth_20261231_000000_print.jpg"); // not a day folder
    std::fs::create_dir_all(dir.path().join("2026-12-11")).unwrap(); // no impresiones
    // A folder named like a print is no print, and a file is no day folder.
    let fake = dir.path().join("2026-12-12").join(PRINTS_DIR).join("photobooth_20261212_100000_print.jpg");
    std::fs::create_dir_all(fake).unwrap();
    std::fs::write(dir.path().join("2026-12-13"), b"a file").unwrap();
    let newest = dir.path().join("2026-12-09").join(PRINTS_DIR).join("photobooth_20261209_153000_print_2.jpg");
    assert_eq!(newest_print(dir.path()), Some(newest));
    assert_eq!(newest_print(&dir.path().join("no-existe")), None);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked storage::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** the three functions and `day_of`; `plan_cleanup`'s own tests keep passing.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Find the newest saved print"

---

### Task 4: Sending with the colors, and the test print

**Files:**
- Modify: `src/print/printer.rs`, `src/ui/booth_screen.rs`

**Interfaces:**
- Consumes: Task 1's `adjust`, `PrintColors`; Task 2's `PrinterSettings::colors`; Task 3's `newest_print`.
- Produces, in `print::printer`:
  - `pub fn image_for<'a>(target: &PrintTarget, image: &'a RgbImage, colors: &PrintColors) -> Cow<'a, RgbImage>`: `adjust(image, colors)` for `PrintTarget::Printer`, `Cow::Borrowed(image)` for the others.
  - `pub fn send_print(target: &PrintTarget, file: &Path, image: &RgbImage, margin_mm: f32, colors: &PrintColors) -> anyhow::Result<()>`: as today, with `print_directly` getting `&image_for(target, image, colors)`.
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum TestPrintEnd { Sent, NoPrint, Unreadable { file: String, reason: String }, Failed { printer: String, reason: String } }` (used from Tasks 5 and 6).
  - `pub fn print_test(output_dir: &Path, printer: &str, margin_mm: f32, colors: &PrintColors) -> TestPrintEnd` (used from Task 6): `newest_print`, then `image::open(..)?.to_rgb8()` (`Unreadable` with the print's file name and `{e}`), then `send_print` to `PrintTarget::Printer(printer)` (`Failed` with `{e:#}`). Nothing is saved. It logs the file, the printer, the colors and the margin when it starts, and how it ended.
- In the booth's print job: the margin and the colors of the event's printer, read when the job starts (`(0.0, PrintColors::default())` for the other targets); before sending to a printer, `log::info!("Printer {name:?}: colors {colors}")`; `send_print(&target, path, &print, margin_mm, &colors)`. The saved print and `Report::PrintReady` keep the print as composed.

- [ ] **Step 1: Write the failing tests** (in `printer`'s tests; `printing_to_a_printer_needs_windows` and `nowhere_prints_nothing` pass `&PrintColors::default()`)

```rust
// `fs`, `Path` and `PRINTS_DIR` come with `use super::*`.
use crate::print::color::{Adjustment, PrintColors};
use image::Rgb;
use std::borrow::Cow;

#[test]
fn only_a_chosen_printer_gets_the_colors() {
    let print = RgbImage::from_pixel(2, 3, Rgb([128, 128, 128]));
    let mut yellow = PrintColors::default();
    yellow.step(Adjustment::Yellow, 10);
    let canon = PrintTarget::Printer("Canon G1010 series".into());
    assert_eq!(image_for(&canon, &print, &yellow).get_pixel(1, 2).0, [128, 128, 64]);
    for other in [PrintTarget::Command(vec!["lp".into()]), PrintTarget::Nowhere] {
        assert!(matches!(image_for(&other, &print, &yellow), Cow::Borrowed(_)), "{other:?}");
    }
    assert!(matches!(image_for(&canon, &print, &PrintColors::default()), Cow::Borrowed(_)));
    assert_eq!(print.get_pixel(1, 2).0, [128, 128, 128], "the print itself never changes");
}

/// `output_dir/2026-12-09/impresiones`, made.
fn prints_folder(output_dir: &Path) -> PathBuf {
    let prints = output_dir.join("2026-12-09").join(PRINTS_DIR);
    fs::create_dir_all(&prints).unwrap();
    prints
}

#[test]
fn a_test_print_without_prints_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let end = print_test(dir.path(), "Canon G1010 series", 1.0, &PrintColors::default());
    assert_eq!(end, TestPrintEnd::NoPrint);
}

#[test]
fn a_test_print_that_cannot_be_read_names_the_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(prints_folder(dir.path()).join("photobooth_20261209_153000_print.jpg"), b"no es un JPEG").unwrap();
    let end = print_test(dir.path(), "Canon G1010 series", 1.0, &PrintColors::default());
    let TestPrintEnd::Unreadable { file, reason } = end else {
        panic!("{end:?}")
    };
    assert_eq!(file, "photobooth_20261209_153000_print.jpg");
    assert!(!reason.is_empty());
}

#[cfg(not(windows))]
#[test]
fn a_gray_print_reaches_the_printer() {
    // Saved by another program, in gray: read and converted like any print,
    // so here it fails only where printing does.
    let dir = tempfile::tempdir().unwrap();
    let path = prints_folder(dir.path()).join("photobooth_20261209_153000_print.jpg");
    image::GrayImage::from_pixel(12, 18, image::Luma([128])).save(path).unwrap();
    let end = print_test(dir.path(), "Canon G1010 series", 1.0, &PrintColors::default());
    let TestPrintEnd::Failed { printer, reason } = end else {
        panic!("{end:?}")
    };
    assert_eq!(printer, "Canon G1010 series");
    assert!(reason.contains("Windows"), "{reason}");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked printer::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** `image_for`, the new `send_print`, `TestPrintEnd` and `print_test`, then the print job. Remove the markers of what is now used (Task 3's functions, `PrinterSettings::colors`); the others wait for Task 6.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit and push** — "Send each printer its colors; print the last print again as a test". Push.

---

### Task 5: The «Color de la impresión» page

**Files:**
- Create: `src/ui/print_color.rs` (`ui/mod.rs` declares `mod print_color;`)
- Modify: `src/ui/maintenance.rs` (the shared look; no change on screen)

**Interfaces:**
- Consumes: Task 1's `Adjustment`, `PrintColors`, `color_text`, `color_buttons`; Task 4's `TestPrintEnd`; `touch::Presses`.
- Produces, in `maintenance` (shared; «Configuración» uses them at once, so its tests stay as they are):
  - `pub(super) fn show_framed<R>(ctx: &egui::Context, id: Id, screen: Rect, panel: Rect, contents: impl FnOnce(&Ui, Vec2) -> R) -> (R, bool)`: today's `Modal` with its backdrop, fill, gold border, corner and shadow; `contents` gets the shift from `panel` to where egui put it; the `bool` is `should_close()` (Esc, or a tap outside the panel).
  - `pub fn row_items(row: Rect, widths: [f32; 4]) -> [Rect; 4]`: today's `margin_items` with the widths given (the margin row passes `[MARGIN_LABEL_WIDTH, BUTTON_HEIGHT, MARGIN_VALUE_WIDTH, BUTTON_HEIGHT]`).
  - `#[cfg(test)] pub(super) fn painter_at(screen: Rect, pixels_per_point: f32) -> Painter`, moved out of the tests module so both modules' tests use it (its check of the scale written without the tests' `text` helper).
- Produces, in `print_color` (used from Task 6):
  - Texts, verbatim: `COLOR_NOTE` «Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado en el papel, súbelo de 5 en 5. La saturación hace todos los colores más vivos o más apagados.»; `COLORS_UNSAVED` «No se pudieron guardar los colores; se usarán hasta cerrar el programa.»; `TEST_READY` «Imprime otra vez la última impresión con estos colores, para compararla con la anterior.»; `TEST_SENDING` «Mandando la prueba a la impresora…»; `TEST_SENT` «Se mandó la prueba a la impresora. Si un color sigue apagado, súbelo otros 5 y prueba de nuevo.»; `TEST_NO_PRINT` «Todavía no hay impresiones para probar: toma primero una sesión.». On screen also: the title «Color de la impresión», the four labels, «−», «+», «Imprimir prueba», «Regresar».
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum TestPrint { Ready, Sending, Ended(TestPrintEnd) }` with:
    - `pub fn text(&self) -> (String, Tone)`: the spec's table (decision 7). `Unreadable` gives «No se pudo leer la última impresión ({file}): {reason}.» and `Failed` «No se pudo imprimir la prueba en «{printer}»: {reason}.», both `Tone::Problem`; `Sent` is `Tone::Good`; the others `Tone::Note`.
    - `pub fn start(&mut self) -> bool`: `false`, changing nothing, while one is on its way.
    - `pub fn end(&mut self, end: TestPrintEnd)`, `pub fn sending(&self) -> bool`.
    - `pub fn reopened(&mut self)`: a finished test goes back to `Ready`; one on its way keeps going.
  - `pub struct ColorView { pub name: String, pub colors: PrintColors, pub unsaved: bool, pub test: TestPrint }` with `pub fn note(&self) -> (&'static str, Tone)`: `COLOR_NOTE` as a note, or `COLORS_UNSAVED` as a problem while `unsaved`.
  - Sizes: `LABEL_WIDTH = 110.0`, `VALUE_WIDTH = 80.0`, `NOTE_ROWS = 3`; the rest are `maintenance`'s (`PANEL_WIDTH`, `PADDING_X`, `PADDING_Y`, `GAP`, `COLUMN_GAP`, `PRINTER_WIDTH` for the left column, `PROGRAM_WIDTH` for the right one, `BUTTON_WIDTH`, `TEXT_GAP`, `TEXT_WIDTH`, `ITEM_GAP`, `BUTTON_HEIGHT`, `TITLE_HEIGHT`, `NAME_HEIGHT`, `MARGIN_GAP`, `CLOSE_WIDTH` for «Regresar», `TEXT_ROWS`).
  - `pub struct ColorParts { pub note: f32, pub test_text: f32 }` (measured heights) and `pub struct ColorLayout { pub panel: Rect, pub title: Rect, pub name: Rect, pub rows: [[Rect; 4]; 4], pub note: Rect, pub test: Rect, pub test_text: Rect, pub back: Rect }`, `rows[i]` being `Adjustment::ALL[i]`'s label, «−», value and «+».
  - `pub fn color_layout(screen: Rect, parts: &ColorParts) -> ColorLayout`: the sizes in "Calls this plan makes", centered on `screen`.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ColorAction { Down(Adjustment), Up(Adjustment), Test, Back }`.
  - `pub(super) fn show_color_panel(ctx: &egui::Context, screen: Rect, view: &ColorView) -> Option<ColorAction>`: Esc or a tap outside is `Back`.
  - `pub(super) fn cover_after_switch(ctx: &egui::Context, screen: Rect, presses: &Presses) -> bool`: `false`, drawing nothing, once `presses.quiet`; otherwise an empty, interactable `egui::Area` on `Order::Tooltip` over the whole screen, a repaint in 50 ms (as `keep_covering` does), and `true`. The area keeps one id (`Id::unique("panel switch cover")`): egui does not let a new area take presses on its first frame, and it remembers an area it has shown, so after its first use the cover takes them at once.

- [ ] **Step 1: Write the failing tests** (in `print_color.rs`)

```rust
use super::*;
use crate::print::color::{Adjustment, PrintColors};
use crate::ui::maintenance::painter_at;
use eframe::egui::{Order, Painter, Pos2, pos2, vec2};

fn view(test: TestPrint) -> ColorView {
    ColorView { name: "Canon G1010 series".into(), colors: PrintColors::default(), unsaved: false, test }
}

#[test]
fn each_test_state_says_how_it_went() {
    let file = "photobooth_20261209_153000_print.jpg";
    let cases = [
        (TestPrint::Ready, "Imprime otra vez la última impresión con estos colores, para compararla con la anterior.", Tone::Note),
        (TestPrint::Sending, "Mandando la prueba a la impresora…", Tone::Note),
        (TestPrint::Ended(TestPrintEnd::Sent), "Se mandó la prueba a la impresora. Si un color sigue apagado, súbelo otros 5 y prueba de nuevo.", Tone::Good),
        (TestPrint::Ended(TestPrintEnd::NoPrint), "Todavía no hay impresiones para probar: toma primero una sesión.", Tone::Note),
        (
            TestPrint::Ended(TestPrintEnd::Unreadable { file: file.into(), reason: "no es un JPEG".into() }),
            "No se pudo leer la última impresión (photobooth_20261209_153000_print.jpg): no es un JPEG.",
            Tone::Problem,
        ),
        (
            TestPrint::Ended(TestPrintEnd::Failed { printer: "Canon G1010 series".into(), reason: "la impresora no respondió".into() }),
            "No se pudo imprimir la prueba en «Canon G1010 series»: la impresora no respondió.",
            Tone::Problem,
        ),
    ];
    for (state, text, tone) in cases {
        assert_eq!(state.text(), (text.to_string(), tone));
    }
}

#[test]
fn one_test_at_a_time_and_reopening_forgets_a_finished_one() {
    let mut test = TestPrint::Ready;
    assert!(test.start());
    assert!(!test.start() && test.sending(), "one is on its way");
    test.reopened();
    assert_eq!(test, TestPrint::Sending, "a test on its way keeps going");
    test.end(TestPrintEnd::Sent);
    assert_eq!(test, TestPrint::Ended(TestPrintEnd::Sent));
    test.reopened();
    assert_eq!(test, TestPrint::Ready);
    test.end(TestPrintEnd::NoPrint);
    assert!(test.start(), "a finished test lets another start");
}

#[test]
fn a_failed_save_takes_the_notes_place() {
    assert_eq!(view(TestPrint::Ready).note(), (COLOR_NOTE, Tone::Note));
    let unsaved = ColorView { unsaved: true, ..view(TestPrint::Ready) };
    assert_eq!(unsaved.note(), (COLORS_UNSAVED, Tone::Problem));
    assert_eq!(COLOR_NOTE, "Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado en el papel, súbelo de 5 en 5. La saturación hace todos los colores más vivos o más apagados.");
    assert_eq!(COLORS_UNSAVED, "No se pudieron guardar los colores; se usarán hasta cerrar el programa.");
}

/// The page with its tallest texts: the 3-row note and the test's text at 4 rows.
fn tallest(painter: &Painter) -> ColorParts {
    let note = [(COLOR_NOTE.to_string(), Tone::Note)];
    let long = [("palabra ".repeat(200), Tone::Problem)];
    ColorParts {
        note: text_galley(painter, &note, PROGRAM_WIDTH, NOTE_ROWS).size().y,
        test_text: text_galley(painter, &long, TEXT_WIDTH, TEXT_ROWS).size().y,
    }
}

#[test]
fn the_page_fits_and_nothing_overlaps() {
    for (size, pixels_per_point) in [
        (vec2(1280.0, 720.0), 1.0),
        (vec2(1280.0, 960.0), 1.0),
        (vec2(1280.0, 720.0), 1.5),
        (vec2(1280.0, 960.0), 1.5),
    ] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let l = color_layout(screen, &tallest(&painter_at(screen, pixels_per_point)));
        assert!(screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH, "{size:?}: {:?}", l.panel);
        assert!((l.panel.center() - screen.center()).length() < 1.0);
        let buttons: Vec<Rect> = l.rows.iter().flat_map(|row| [row[1], row[3]]).chain([l.test, l.back]).collect();
        assert!(buttons.iter().all(|button| button.height() >= 64.0 && button.width() >= 64.0));
        let all: Vec<Rect> = [l.title, l.name, l.note, l.test, l.test_text, l.back]
            .into_iter()
            .chain(l.rows.into_iter().flatten())
            .collect();
        for (i, a) in all.iter().enumerate() {
            assert!(l.panel.contains_rect(*a), "{a:?} at {pixels_per_point}");
            for b in &all[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} and {b:?} at {pixels_per_point}");
            }
        }
    }
}

#[test]
fn the_page_sits_where_the_mockup_puts_it() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let l = color_layout(screen, &tallest(&painter_at(screen, 1.0)));
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    assert_eq!(l.panel, at(24.0, 90.0, 1232.0, 540.0));
    assert_eq!(l.title.min, pos2(60.0, 118.0));
    assert_eq!(l.name, at(60.0, 182.0, 360.0, 24.0));
    assert_eq!(l.rows.map(|row| row[0].top()), [220.0, 298.0, 376.0, 454.0]);
    assert_eq!(
        l.rows[0].map(|item| (item.left(), item.width(), item.height())),
        [(60.0, 110.0, 64.0), (180.0, 64.0, 64.0), (254.0, 80.0, 64.0), (344.0, 64.0, 64.0)]
    );
    assert_eq!(l.note, at(460.0, 182.0, 760.0, 66.0));
    // The test row starts 14 under the note, at 262, and is 88 tall.
    assert_eq!(l.test_text, at(740.0, 262.0, 480.0, 88.0));
    assert_eq!(l.test, at(460.0, 274.0, 260.0, 64.0));
    assert_eq!(l.back, at(1100.0, 538.0, 120.0, 64.0));
}

#[test]
fn the_texts_show_whole_at_both_scales() {
    let ended = |end| TestPrint::Ended(end);
    let states = [
        TestPrint::Ready,
        TestPrint::Sending,
        ended(TestPrintEnd::Sent),
        ended(TestPrintEnd::NoPrint),
        ended(TestPrintEnd::Unreadable { file: "photobooth_20261209_153000_print_2.jpg".into(), reason: "x".into() }),
        ended(TestPrintEnd::Failed { printer: "Canon G1010 series".into(), reason: "x".into() }),
    ];
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for pixels_per_point in [1.0, 1.5] {
        let p = painter_at(screen, pixels_per_point);
        for state in &states {
            assert!(!text_galley(&p, &[state.text()], TEXT_WIDTH, TEXT_ROWS).elided, "{:?}", state.text());
        }
        for (text, rows) in [(COLOR_NOTE, NOTE_ROWS), (COLORS_UNSAVED, 1)] {
            let lines = [(text.to_string(), Tone::Note)];
            assert!(!text_galley(&p, &lines, PROGRAM_WIDTH, rows).elided, "{text}");
        }
        for which in Adjustment::ALL {
            assert!(p.layout_no_wrap(which.label().into(), font(22.0), IVORY).size().x <= LABEL_WIDTH);
        }
        for value in [-50, 50] {
            assert!(p.layout_no_wrap(color_text(value), font(26.0), IVORY).size().x <= VALUE_WIDTH);
        }
        let long = name_galley(&p, &"Impresora de la sala de eventos ".repeat(4));
        assert!(long.elided && long.rows.len() == 1, "the name stays on one row");
    }
}

#[test]
fn after_a_switch_the_screen_is_covered_until_the_presses_are_quiet() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for quiet in [false, true] {
        let ctx = egui::Context::default();
        let presses = Presses { at: vec![], quiet };
        let mut covering = None;
        // egui measures a new area on its first frame and uses that size after.
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| {
                show_color_panel(ui.ctx(), screen, &view(TestPrint::Ready));
                covering = Some(cover_after_switch(ui.ctx(), screen, &presses));
            })
            .drop_without_applying_deltas();
        }
        assert_eq!(covering, Some(!quiet));
        // Under the page (where «Color de la impresión» was) and on «Regresar».
        for spot in [pos2(240.0, 660.0), pos2(1160.0, 590.0)] {
            let covered = ctx.layer_id_at(spot).map(|layer| layer.order) == Some(Order::Tooltip);
            assert_eq!(covered, !quiet, "{spot:?}");
        }
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked print_color::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement**

- `maintenance.rs`: `show_panel` draws through `show_framed`; `margin_items` becomes `row_items`; `painter_at` moves out of the tests. Its tests pass unchanged.
- `color_layout` as "Calls this plan makes" says: the rows from `name.bottom() + ITEM_GAP`, `ITEM_GAP` apart, through `row_items(row, [LABEL_WIDTH, BUTTON_HEIGHT, VALUE_WIDTH, BUTTON_HEIGHT])`; the test row as «Programa»'s rows are; «Regresar» `GAP` under the taller column; `PADDING_Y` under it.
- `show_color_panel`: measures the note (`text_galley`, `PROGRAM_WIDTH`, `NOTE_ROWS`, in `view.note()`'s tone), the test's text (`TEXT_WIDTH`, `TEXT_ROWS`, in `view.test.text()`'s tone) and the name (`name_galley`), then draws with `show_framed` (`Id::unique("print color page")`): the title, 40 pt ivory; the name, 22 pt ivory, centered on its row; each row's label, 22 pt ivory; «−» and «+» with `outline_button_enabled` at 34 pt, enabled per `color_buttons`; the value with `color_text`, 26 pt ivory, centered; the note; «Imprimir prueba» with `outline_button_enabled` at 22 pt, enabled unless `view.test.sending()`; its text; «Regresar», 22 pt. The widgets are made in this order: the rows' «−» and «+» in `Adjustment::ALL`'s order, «Imprimir prueba», «Regresar», so Tab follows it.
- The page's items wait for Task 6 (dead-code marker on `mod print_color;`).

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "The Color de la impresión page: its rows, the test print's texts, and a cover after a switch"

---

### Task 6: «Configuración» opens the color page

**Files:**
- Modify: `src/ui/maintenance.rs`, `src/ui/mod.rs`, `src/ui/event_screen.rs`

**Interfaces:**
- Consumes: Task 2's `step_color`, `Unsaved`, `Change`, `PRINTERS_FILE`; Task 4's `print_test`, `TestPrintEnd`; Task 5's page.
- Produces, in `maintenance`:
  - The two texts that say why there is no margin now read, verbatim: `NO_PRINTER_MARGIN` «No hay una impresora elegida. Elige una en la pantalla del evento para ajustar su margen y su color.»; `COMMAND_MARGIN` «Se imprime con el comando de impresión de photobooth.toml, así que el margen y el color no aplican.»
  - `PanelLayout` gains `pub colors: Option<Rect>`: 360 × 64 at x `PADDING_X` in «Cerrar»'s row, only when `parts.printer.chosen`. `PanelAction` gains `Colors`.
  - «Color de la impresión»: `outline_button_enabled`, 22 pt, enabled while `view.can_close`, made right after «Impresora»'s buttons, so Tab goes «−», «+», «Mantenimiento de la impresora», «Color de la impresión», then «Programa»'s, then «Cerrar».
  - `MaintenancePanel`: `pub fn show_colors(&mut self)`, `pub fn back(&mut self)`, `pub fn shows_colors(&self) -> bool`; `open()` starts on «Configuración»; `is_open()` stays true on either page.
- In the app (`ui/mod.rs`): fields `test_print: TestPrint` and `panel_shield: bool`; `Report::TestPrinted(TestPrintEnd)`, handled with `self.test_print.end(end)`; `show_maintenance(&mut self, ctx, screen, presses: &Presses)`, called with the event screen's `presses`:
  - on «Configuración», `PanelAction::Colors` → `panel.show_colors()`, `test_print.reopened()`, `panel_shield = true`;
  - on the color page, from `color_view()`: `Down(which)` / `Up(which)` → `step_color(which, -1 / 1)`; `Test` → `start_test_print(ctx)`; `Back` → `panel.back()`, `panel_shield = true`. With no `color_view()` (prints no longer go to a chosen printer), `panel.back()`;
  - last, while `panel_shield`: `panel_shield = cover_after_switch(ctx, screen, presses)`.
- In `event_screen.rs`'s `impl PhotoboothApp`:
  - `pub(super) fn color_view(&self) -> Option<ColorView>`: for `PrintTarget::Printer(name)`, its colors, `self.unsaved.colors` and a clone of `self.test_print`.
  - `pub(super) fn step_color(&mut self, which: Adjustment, steps: i32)`: as `step_margin`, recording `Change::Colors`; logs `Printer {name:?}: colors {colors}, saved in {PRINTERS_FILE}` or `Printer {name:?}: colors {colors}, not saved: {e:#}` (`log::error!`).
  - `pub(super) fn start_test_print(&mut self, ctx: &egui::Context)`: only for `PrintTarget::Printer(name)` and when `self.test_print.start()`; spawns the "test print" job with `self.output_dir`, the margin and the colors, which reports `Report::TestPrinted(print_test(..))`. If the job cannot start: `TestPrintEnd::Failed { printer: name, reason }`.

- [ ] **Step 1: Write the failing tests** (in `maintenance`'s tests; update `the_fullest_panel_fits_and_nothing_overlaps` to add `l.colors.unwrap()` to its buttons and to `all`, and `the_printer_column_says_what_the_margin_does` to the two new texts)

```rust
#[test]
fn the_color_button_sits_left_in_the_bottom_row_with_a_printer_only() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let mut parts = fullest(&painter(screen));
    let l = panel_layout(screen, &parts);
    assert_eq!(l.colors, Some(Rect::from_min_size(pos2(60.0, 624.5), vec2(360.0, 64.0))));
    assert_eq!(l.colors.unwrap().top(), l.close.top());
    parts.printer.chosen = false;
    assert_eq!(panel_layout(screen, &parts).colors, None);
}

#[test]
fn the_color_page_keeps_the_panel_open() {
    let mut panel = MaintenancePanel::new(None);
    panel.open();
    panel.show_colors();
    assert!(panel.is_open() && panel.shows_colors(), "the form's keys stay blocked");
    panel.back();
    assert!(panel.is_open() && !panel.shows_colors());
    panel.show_colors();
    assert!(panel.close());
    panel.open();
    assert!(!panel.shows_colors(), "«Configuración» opens on its own page");
}

#[test]
fn jobs_report_into_configuracion_while_the_color_page_shows() {
    let mut panel = MaintenancePanel::new(None);
    panel.open();
    assert!(panel.start(ProgramJob::Check));
    panel.show_colors();
    panel.checked(offer());
    panel.finished(ProgramJob::Check);
    panel.back();
    let view = panel.view(false);
    assert_eq!(view.check.lines, offer().lines);
    assert!(view.reinstall.is_some_and(|button| button.enabled));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked maintenance::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** the button, the texts and the pages in `maintenance.rs`, then the app's side as the Interfaces say. Remove the dead-code markers Tasks 1 to 5 left.

- [ ] **Step 4: Run the tests and the marker check**

Run: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings` and `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'`
Expected: all pass, no warnings, and the grep prints nothing.

- [ ] **Step 5: Commit** — "Configuración opens Color de la impresión: steps saved per printer and the test print"

---

### Task 7: Docs, the walk and CI

**Files:**
- Modify: `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-08-booth-feedback-design.md`

- [ ] **Step 1: README.md** (English; the spec's decision 8)
  - "Getting the program": `impresoras.toml` keeps the margin and the colors of each printer; deleting it forgets both (back to 0 mm and 0).
  - "Configuración": the «Color de la impresión» button (only with a chosen printer and no `print_command`), and the page: the four values and what each does (spec decision 1), that only what is sent to that printer changes (never the saved photos, the saved print or the screen), «Imprimir prueba» and its texts, the message when saving fails, «Regresar», Esc and a tap outside. A note: if Canon's own «Color/Intensidad» was set to «Manual», put it back on «Auto», so the two adjustments do not add up.
  - "To check on the real booth": checks 1 to 26 come from earlier versions; new checks 27 to 32 are the spec's six ("To check on the real booth"), and check 32 also says that one tap on «−» or «+» moves its value by exactly 5 (and the margin by 0.5 mm), and that the page a tap opens stays open.
  - The module map: `print/color.rs`, `print/printers.rs` (in `margins.rs`'s place), `ui/print_color.rs`, and «Configuración»'s line.
- [ ] **Step 2: CLAUDE.md** — the module map: `print/printers.rs` in `margins.rs`'s place (the margin and the colors of each printer, `impresoras.toml`), `print/color.rs` (the four values and the adjustment of the image sent to a printer), `printer.rs` (also the test print), `storage.rs` (also the newest print), `ui/print_color.rs` (the «Color de la impresión» page and the cover after a page switch), and `maintenance.rs`'s two pages.
- [ ] **Step 3: The booth feedback design** — under its title, as the older designs have it: `> **Changed on 2026-12-09:** [the print color design](2026-12-09-print-color-design.md) extends decision 6 (a «Color de la impresión» button in the bottom row of «Configuración», and the two texts that say why there is no margin now speak of the color too) and decision 7 (`impresoras.toml` also keeps each printer's colors).`
- [ ] **Step 4: The walk** — CLAUDE.md's walk under Xvfb, from an empty temporary folder, with a release build.
  Expected: everything CLAUDE.md lists. Then, from a new start, ten Tabs and Enter open «Configuración»: with «No imprimir» chosen, «Impresora» says «No hay una impresora elegida. Elige una en la pantalla del evento para ajustar su margen y su color.» and there is no «Color de la impresión» button (Linux lists no printers, so the page itself is covered by its tests and the booth checks). Esc closes the panel. Keep the screenshot for the PR.
- [ ] **Step 5: Verify**

Run: `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `git diff --stat 4c20e26 -- Cargo.toml Cargo.lock` and `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'`
Expected: all pass; the diff and the grep print nothing.

- [ ] **Step 6: Commit, push, wait** — "Docs for the print colors". Push, and wait for CI to pass on Ubuntu, Windows and macOS, the Windows release build and its checks included.
