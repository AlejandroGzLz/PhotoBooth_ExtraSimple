# Print Tone and Margins per Side Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Three more values per printer in «Color de la impresión» («Brillo», «Contraste», «Sombras»), and four margins per printer («Arriba», «Abajo», «Izquierda», «Derecha»), each moving only its own edge of the print, set on a page of their own, «Márgenes de la impresión», with «Imprimir prueba»; both kept in `impresoras.toml` and applied only to what is sent to a chosen printer.

**Architecture:** As everywhere in the program, pure functions carry the behavior and its tests: the seven values and the image adjustment (`print/color.rs`), the four sides (`print/margins.rs`, new), where the margins put the print (`print/printer.rs`), the file (`print/printers.rs`), the two pages' state, layout and drawing (`ui/print_color.rs`, `ui/print_margins.rs`, new) and «Configuración»'s pages (`ui/maintenance.rs`). The app (`ui/mod.rs`, `ui/event_screen.rs`, `ui/booth_screen.rs`) wires them. The only Windows-only change is in Task 3: `print/windows.rs` places the print with the four margins.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), image 0.25 and toml 1 (already used), windows-sys 0.61 (Task 3), tempfile (tests); Xvfb, xdotool and ImageMagick for the walk.

**Spec:** `docs/superpowers/specs/2026-12-17-print-tone-and-margins-design.md` (approved by the owner on 2026-12-17, commit 9c16376). Read it before each task: it holds the reasons and every Spanish text; this plan holds the names, values and tests. The mockups are `Color-Impresion.dc.html`, `Margenes-Impresion.dc.html` and `Configuracion-Margenes.dc.html` in `docs/superpowers/specs/2026-12-04-backgrounds/`.

## Global Constraints

- The booth runs Windows 10 or 11 on a 1920 × 1080 touch monitor, zoomed to 1280 × 720 points (one point is 1.5 pixels), and prints on a «Canon G1010 series». The program still builds, lints and passes its tests on Ubuntu, Windows and macOS (CI).
- Rust 2024, eframe 0.38 with `eframe::Renderer::Glow`. harfrust 0.15.0, skrifa 0.49.0 and vello_cpu 0.4.0 stay as they are.
- No new dependency: `Cargo.toml` and `Cargo.lock` do not change.
- Positions and sizes are the mockups', in the 1280 × 720 design box; `ui::ui_scale` does not change.
- On-screen text is Spanish with "tú", exactly as the spec quotes it; the texts in this plan are copied from it. Code, comments, logs, docs and commit messages are in English. The log writes signs in ASCII (`+10`, `-15`).
- The seven values: whole numbers from −50 to +50 in steps of 5, 0 by default, in this order everywhere (the page, the log, the file's reading, the tests): saturation, cyan, magenta, yellow, brightness, contrast, shadows.
- The adjustment, on the 8-bit values as stored. Saturation first, per pixel, as today: k = 1 + s / 100, Y = 0.299 R + 0.587 G + 0.114 B, each channel Y + (value − Y) × k, rounded (halves away from zero) and clamped to 0…255. Then, for each of R, G and B, with x = value / 255, each step only when its own value is not 0, in this order: brightness b, x → x^(2^(−b / 50)); contrast c, with a = 2^(c / 50), x → x^a / (x^a + (1 − x)^a); shadows s, x → x − (s / 50) · x · (1 − x)³; the channel's ink v (R cyan, G magenta, B yellow), x → x^(2^(v / 50)). Then round(255 × x), halves away from zero, clamped to 0…255: one table of 256 values per channel, computed in `f64` through all the steps. All seven at 0: the image itself, not a copy.
- The margins: per printer and per side, from 0 to 5 mm in steps of 0.5 mm, 0 by default. «Arriba» is always the print's top (the template's top), whichever way the page goes through the printer. The print's place with no margins is `place_on_page`'s; each margin moves only its own edge of that place inward, converted where it lands on the page (across with `LOGPIXELSX`, down with `LOGPIXELSY`, `margin_pixels`' rounding, 0 when the resolution is 0 or less); the print is stretched to fill what is left. Turned clockwise onto a landscape page, the print's top margin goes on the page's right, its right margin at the page's bottom, its bottom margin on the page's left and its left margin at the page's top. When what is left is less than half of the place's width or height, the print goes without margins, with a warning.
- The anti-goals hold everywhere: the saved photos, the saved print, «Procesando…» and the event screen's preview never change with the values or the margins; with the three new values at 0 the image sent is today's, byte for byte; with the four margins at 0 the print is placed as today; a margin never moves another edge; black stays black, white stays white, and no two tones swap; saving the margins never loses the colors, nor the other way round; the owner's current margin carries over to the four sides; on the two pages the buttons keep their places whatever the texts say; every panel still fits 1280 × 720.
- Tests never print, never open windows and never start a process. File tests work only inside `tempfile::tempdir()`.
- Dead code: an item nothing reachable from `main` uses yet gets `#[allow(dead_code)] // used from Task N`, and Task N removes the marker. A new module whose items all wait for later tasks may carry one such marker on its `mod` line instead. At the end, `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'` prints nothing.
- Before every commit: `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- Only Task 3 changes Windows-only code. It type-checks that code for Windows as its Step 5 says, and the next task waits for "Lint and test (windows-latest)" on the pushed commit.
- Branch `claude/nifty-newton-jyddwg`; push with `git push -u origin claude/nifty-newton-jyddwg` after Tasks 3 and 7, never force. Every commit message ends with the session's two attribution lines. [AlejandroGzLz/PhotoBooth_ExtraSimple#5](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/pull/5) stays a draft: never mark it ready, never merge it.

## Review Focus

1. **The owner's `impresoras.toml` as it is today:** one number per printer under `[margins_mm]` (`"Canon G1010 series" = 2.0`) and four colors. Expected: the four sides read 2.0, the colors read with «Brillo», «Contraste» and «Sombras» at 0, no warning; the first save writes the table form, which reads back the same. Pinned by `todays_file_gives_four_equal_sides_and_is_written_as_tables` in Task 4 and `the_colors_read_as_the_design_shows` in Task 1.
2. **A driver that hands over a landscape page,** so the print is turned, maybe with different resolutions across and down. Expected: «Arriba» still moves the print's top edge (the page's right), and each margin is converted with the resolution of the axis it lands on. Pinned by `each_margin_moves_only_its_own_edge` and the turned cases of `the_designs_placements` in Task 2.
3. **Windows' own mouse press after a touch that opens «Márgenes de la impresión» or leaves it** («Márgenes de la impresión», «Regresar»). Expected: as for the color page, the page that opened stays and nothing on it is pressed. Pinned by `after_a_switch_the_margins_page_is_covered_until_the_presses_are_quiet` in Task 5.
4. **Esc, F11, the camera keys, and «Configuración»'s jobs while «Márgenes de la impresión» shows.** Expected: Esc goes back to «Configuración» and never counts toward quitting; F11 and the camera keys do nothing; a check's result, and its offer to reinstall, are in «Configuración» when it comes back. Pinned by `the_margins_page_keeps_the_panel_open` and `jobs_report_into_configuracion_while_the_margins_page_shows` in Task 6.
5. **A test print sent from one page, then the other page opened** (a color test, then the margins). Expected: one test at a time; the other page shows «Mandando la prueba a la impresora…» with «Imprimir prueba» off until it ends, then the result in its own words; opening a page forgets a finished test. Pinned by `one_test_print_is_shared_by_the_two_pages` in Task 5.

## Calls this plan makes

The spec leaves these to the builder.

- **Modules and names.** New: `print/margins.rs` (`Side`, `Margins`, and the margin helpers moved there: `MAX_MARGIN_MM`, `MARGIN_STEP_MM`, `tidy_margin` from `printers.rs`, `margin_text` and `margin_buttons` from `ui/maintenance.rs`), so that the placement, the file and the page share one type; and `ui/print_margins.rs` (the margins page). `PrinterSettings::margin` becomes `margins` (all four), `step_margin` takes a `Side`; `Change::Margin` and `Unsaved::margin` become `Margins` and `margins`. «Configuración»'s `MarginView` becomes `PrinterChoice` (no margin left in it), and `MaintenancePanel`'s `colors: bool` becomes `page: PanelPage`.
- **The tones** run in the inks' tables: one table of 256 values per channel, built in `f64` from the channel's ink and the three tones, so each pixel is still looked up once per channel. `adjust` still borrows the image when all seven are 0.
- **The placement** is `place_with_margins(image, area, dpi, &margins)`: `place_on_page`'s place, then the four margins as the Global Constraints say. An empty place (no size) is returned as it is, so the caller's check for a page Windows did not measure still speaks. `print_place_text` writes the end of the print's log line.
- **The old single margin** is read as `Margins::uniform` and never written again: the file always gets the table form.
- **The file's warnings** are English log lines, one per thing skipped, each naming the printer: `impresoras.toml: the margin of "b" is not a number; skipped` (a bare NaN, as today), `impresoras.toml: the margins of "c" are neither a number nor a table; skipped`, `impresoras.toml: the top margin of "f" is not a number; skipped`, `impresoras.toml: the margins of "f" have an unknown key "arriba"; skipped`; `margins_mm is not a table` as today.
- **The color page's places,** in points from its top-left corner (spec decision 3): the title (36, 28); the name (36, 92), 360 × 24; the note (436, 92), 760 wide, as tall as its text (at most 3 rows: 66); the rows from y 172 (92, the note's 66 and 14), 78 apart, 64 tall, each the label (110), «−» (64), the value (80) and «+» (64), 10 apart: «Saturación», «Cian», «Magenta», «Amarillo» from x 36, «Brillo», «Contraste», «Sombras» from x 436; «Imprimir prueba» (260 × 64) at (436, 406); its text at x 716, 480 wide, centered on the button when it is 64 tall or less, else from y 406 (at most 4 rows: 88); «Regresar» (120 × 64) at (1076, 514); the page 606 tall.
- **The margins page's places,** in points from its top-left corner (spec decision 8): the title (36, 28); the name (36, 92), 360 × 24; each side 252 wide: its label row (24 tall, the text centered), then 8 under it «−» (64 × 64), the value (104, 26 pt, centered) and «+» (64 × 64), 10 apart; «Arriba» from (242, 130), «Abajo» from (242, 434), «Izquierda» from (36, 282), «Derecha» from (448, 282); the picture (308, 240), 120 × 180; the note (740, 92), 456 wide, at most 4 rows (88); «Imprimir prueba» (740, 194), 260 × 64; its text (740, 272), 456 wide, at most 4 rows; «Regresar» (1076, 550); the page 642 tall. Nothing on it depends on the texts' heights.
- **The picture** is the event screen's own preview texture (`Picture`, nothing copied), fitted with `fit_rect`; until there is one, the rectangle in `FIELD_FILL`.
- **One test print for both pages:** the app keeps its one `TestPrint`; each page shows it in its own words (`TestPrint::text(TestPage)`), and opening either page calls `reopened()`.
- **Shared drawing:** `maintenance::show_stepper`'s «−», value and «+» become `show_steps`, which the margins page uses under its own centered labels; the color page keeps `show_stepper`.
- **The logs:** each margin step `Printer "Canon G1010 series": margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm, saved in impresoras.toml` (or `…, not saved: <reason>`, as an error); each color step `Printer "Canon G1010 series": colors saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast +10, shadows +20, saved in impresoras.toml`; each test print `Test print: <file> on "Canon G1010 series", colors …, margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm`; each print on Windows one line ending `…, 300 x 300 dpi, margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm, print at (18, 18) 1147 x 1747 px` (`, turned` when turned; `without margins, print at …` after the warning `Margins top 0.0, bottom 0.0, left 2.5, right 2.0 mm leave too little of the page; printing without them`).

---

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/print/color.rs` | Seven values; the tone steps in the per-channel tables | 1 |
| `src/print/margins.rs` (new), `src/print/mod.rs` | The four sides: values, steps, the log's and the page's words; the margin helpers moved there | 2 |
| `src/print/printer.rs` | Where the margins put the print and the print's log text (pure); sending and the test print with four margins | 2, 3 |
| `src/print/windows.rs` | `print_page` places with the four margins, warns, logs one line | 3 |
| `src/print/printers.rs` | `impresoras.toml`: four margins per printer (both forms read, tables written), the three new color keys | 1, 2, 4 |
| `src/ui/print_color.rs` | The color page in two columns and its texts; the test print's texts by page | 1, 4, 5 |
| `src/ui/print_margins.rs` (new) | The margins page: texts, what it shows, layout, drawing | 5 |
| `src/ui/maintenance.rs` | «Configuración» without the margin row, its two texts, the «Márgenes de la impresión» button, the three pages; `show_steps` | 2, 4, 5, 6 |
| `src/ui/mod.rs`, `src/ui/event_screen.rs`, `src/ui/booth_screen.rs` | Four margins in the print job and the test print; steps per side and their saving; the page switch; the preview handed to the margins page | 3, 4, 6 |
| `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-08-booth-feedback-design.md` | Docs | 7 |

---

### Task 1: Seven values on «Color de la impresión»

The three values, the file's three keys and the page's seven rows go together: `Adjustment::ALL` grows to seven, and the page's one column would no longer fit.

**Files:**
- Modify: `src/print/color.rs`, `src/print/printers.rs` (tests only), `src/ui/print_color.rs`

**Interfaces:**
- Produces, in `print::color`:
  - `Adjustment` gains `Brightness`, `Contrast` and `Shadows`, after `Yellow`; `pub const ALL: [Adjustment; 7]` in the Global Constraints' order; `key()` gives `"brightness"`, `"contrast"`, `"shadows"`; `label()` gives «Brillo», «Contraste», «Sombras».
  - `PrintColors` keeps its methods, now over seven values; `is_neutral` is all seven at 0; `Display` names the seven: `saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast +10, shadows +20`.
  - `adjust` keeps its signature, with the tone steps (Global Constraints).
- `print::printers` reads and writes the three new keys through `Adjustment::ALL`, with no code change.
- Produces, in `ui::print_color`:
  - `COLOR_NOTE`, verbatim: «Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado, súbelo de 5 en 5. Si los negros salen grises, sube «Sombras»; si toda la foto se ve plana, sube «Contraste».»
  - `TEST_SENT`, verbatim: «Se mandó la prueba a la impresora. Si todavía falta, sube o baja otros 5 y prueba de nuevo.»
  - `ColorLayout.rows: [[Rect; 4]; 7]`, `rows[i]` being `Adjustment::ALL[i]`'s label, «−», value and «+»; `color_layout(screen, &ColorParts)` with the places in "Calls this plan makes". `ColorParts` stays: the note's height sizes only its own rect, the test's text's height only its own.
  - `show_color_panel` draws the seven rows; its widgets are still made in `Adjustment::ALL`'s order, then «Imprimir prueba», then «Regresar», so Tab follows the spec.

- [ ] **Step 1: Write the failing tests**

In `color.rs` (keep the other tests; `black_white_and_grays_stay_under_every_value` already sets every value through `Adjustment::ALL`, so only its message becomes "all seven"):

```rust
// In `steps_are_fives_from_minus_50_to_50`:
assert_eq!(Adjustment::ALL.map(|which| colors.get(which)), [0, 0, 0, 50, 0, 0, 0]);

// Replaces `the_log_and_the_page_name_the_four`.
#[test]
fn the_log_and_the_page_name_the_seven() {
    use Adjustment::{Contrast, Magenta, Saturation, Shadows, Yellow};
    let colors = with(&[(Saturation, 10.0), (Magenta, -15.0), (Yellow, 15.0), (Contrast, 10.0), (Shadows, 20.0)]);
    assert_eq!(
        colors.to_string(),
        "saturation +10, cyan 0, magenta -15, yellow +15, brightness 0, contrast +10, shadows +20"
    );
    assert_eq!(
        Adjustment::ALL.map(Adjustment::key),
        ["saturation", "cyan", "magenta", "yellow", "brightness", "contrast", "shadows"]
    );
    assert_eq!(
        Adjustment::ALL.map(Adjustment::label),
        ["Saturación", "Cian", "Magenta", "Amarillo", "Brillo", "Contraste", "Sombras"]
    );
}

// `the_designs_examples` keeps its eight cases and adds the spec's tone examples
// (decision 2), so `cases: [Case; 21]`:
(&[(Brightness, 50.0)], [128, 128, 128], [181, 181, 181]),
(&[(Brightness, 10.0)], [128, 128, 128], [140, 140, 140]),
(&[(Brightness, -50.0)], [128, 128, 128], [64, 64, 64]),
(&[(Contrast, 50.0)], [64, 128, 191], [26, 128, 229]),
(&[(Contrast, 20.0)], [64, 128, 191], [49, 128, 206]),
(&[(Contrast, -50.0)], [64, 128, 191], [93, 128, 162]),
(&[(Shadows, 50.0)], [25, 64, 128], [7, 37, 112]),
(&[(Shadows, 20.0)], [25, 64, 128], [18, 53, 122]),
(&[(Shadows, -50.0)], [25, 64, 128], [43, 91, 144]),
(&[(Shadows, 50.0)], [191, 230, 250], [188, 230, 250]),
(&[(Brightness, 10.0), (Contrast, 20.0), (Shadows, 20.0)], [40, 128, 200], [26, 139, 222]),
(&[(Shadows, 20.0), (Yellow, 15.0)], [40, 40, 40], [30, 30, 19]),
(&[(Saturation, 10.0), (Contrast, 20.0), (Yellow, 15.0)], [240, 210, 60], [251, 226, 19]),

#[test]
fn with_the_new_three_at_zero_the_inks_are_as_before() {
    let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
    for step in -10..=10 {
        let value = step * 5;
        let inks = [Adjustment::Cyan, Adjustment::Magenta, Adjustment::Yellow];
        let sent = adjust(&grays, &with(&inks.map(|which| (which, f64::from(value)))));
        let gamma = 2f64.powf(f64::from(value) / 50.0);
        for (x, pixel) in sent.pixels().enumerate() {
            let before = (255.0 * (x as f64 / 255.0).powf(gamma)).round() as u8;
            assert_eq!(pixel.0, [before; 3], "inks at {value}, gray {x}");
        }
    }
}

#[test]
fn the_tones_keep_black_white_and_the_order_of_the_grays() {
    let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
    let rising = |sent: &RgbImage, what: &str| {
        let channels: Vec<[u8; 3]> = sent.pixels().map(|p| p.0).collect();
        assert_eq!((channels[0], channels[255]), ([0; 3], [255; 3]), "{what}");
        for pair in channels.windows(2) {
            assert!((0..3).all(|c| pair[0][c] <= pair[1][c]), "{what}: {pair:?}");
        }
        channels
    };
    for which in [Adjustment::Brightness, Adjustment::Contrast, Adjustment::Shadows] {
        for step in -10..=10 {
            let what = format!("{which:?} {}", step * 5);
            let sent = adjust(&grays, &with(&[(which, f64::from(step * 5))]));
            let channels = rising(&sent, &what);
            assert!(channels.iter().all(|[r, g, b]| r == g && g == b), "{what}: a gray stays gray");
        }
    }
    for value in [-50.0, 50.0] {
        let all = with(&Adjustment::ALL.map(|which| (which, value)));
        rising(&adjust(&grays, &all), &format!("all seven at {value}"));
    }
}
```

In `printers.rs`' tests: `odd_colors_are_clamped_rounded_or_skipped` expects `([50, 10, 15, 15, 0, 0, 0], [0, 0, 0, -15, 0, 0, 0], [0; 7])` («brillo» is still an unknown key: the keys are English); `margins_and_colors_round_trip_together_whatever_the_names` also steps `Adjustment::Shadows` by `steps`; `the_colors_read_as_the_design_shows` becomes:

```rust
#[test]
fn the_colors_read_as_the_design_shows() {
    let todays = "[colors.\"Canon G1010 series\"]\nsaturation = 10\ncyan = 0\nmagenta = 0\nyellow = 15\n";
    let (settings, warnings) = PrinterSettings::from_toml(todays).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        settings.colors("Canon G1010 series").to_string(),
        "saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast 0, shadows 0"
    );
    let text = "[margins_mm]\n\"Canon G1010 series\" = 1.0\n\n[colors.\"Canon G1010 series\"]\nbrightness = 0\ncontrast = 10\ncyan = 0\nmagenta = 0\nsaturation = 10\nshadows = 20\nyellow = 15\n";
    let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        settings.colors("Canon G1010 series").to_string(),
        "saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast +10, shadows +20"
    );
    let written = settings.to_toml();
    // Whole lines, so that `contrast = 10.0` would not pass.
    for line in ["[colors.\"Canon G1010 series\"]", "saturation = 10", "brightness = 0", "contrast = 10", "shadows = 20", "yellow = 15", "\"Canon G1010 series\" = 1.0"] {
        assert!(written.lines().any(|l| l == line), "{line}: {written}");
    }
}
```

In `print_color.rs`' tests: `a_failed_save_takes_the_notes_place` and `each_test_state_says_how_it_went` check the two new texts; `the_page_fits_and_nothing_overlaps` keeps its body (the rows are seven now); in `switching_pages_neither_fades_nor_moves_the_panel` the color page is at (24, 57), 1232 × 606. Then:

```rust
#[test]
fn the_page_sits_where_the_mockup_puts_it() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let l = color_layout(screen, &tallest(&painter_at(screen, 1.0)));
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    assert_eq!(l.panel, at(24.0, 57.0, 1232.0, 606.0));
    assert_eq!(l.title.min, pos2(60.0, 85.0));
    assert_eq!(l.name, at(60.0, 149.0, 360.0, 24.0));
    let tops = l.rows.map(|row| row[0].top());
    assert_eq!(tops, [229.0, 307.0, 385.0, 463.0, 229.0, 307.0, 385.0], "the columns' rows are level");
    let items = |row: [Rect; 4]| row.map(|item| (item.left(), item.width(), item.height()));
    assert_eq!(items(l.rows[0]), [(60.0, 110.0, 64.0), (180.0, 64.0, 64.0), (254.0, 80.0, 64.0), (344.0, 64.0, 64.0)]);
    assert_eq!(items(l.rows[4]), [(460.0, 110.0, 64.0), (580.0, 64.0, 64.0), (654.0, 80.0, 64.0), (744.0, 64.0, 64.0)]);
    assert_eq!(l.note, at(460.0, 149.0, 760.0, 66.0));
    assert_eq!(l.test, at(460.0, 463.0, 260.0, 64.0), "level with «Amarillo»");
    assert_eq!(l.test_text, at(740.0, 463.0, 480.0, 88.0));
    assert_eq!(l.back, at(1100.0, 571.0, 120.0, 64.0));
}

#[test]
fn nothing_moves_when_the_texts_change() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let tall = color_layout(screen, &tallest(&painter_at(screen, 1.0)));
    let short = color_layout(screen, &ColorParts { note: 22.0, test_text: 22.0 });
    let fixed = |l: &ColorLayout| (l.panel, l.title, l.name, l.rows, l.test, l.back, l.note.min, l.test_text.left());
    assert_eq!(fixed(&short), fixed(&tall));
    // A short text is centered on «Imprimir prueba»; a tall one starts at its top.
    assert_eq!((short.test_text.top(), tall.test_text.top()), (484.0, 463.0));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked`
Expected: the build fails on the new names (`Brightness`, the seven-row layout).

- [ ] **Step 3: Implement**

- `color.rs`: the three values; `ink_table` becomes one private table function of a channel's ink and the three tones (Global Constraints' steps, each skipped at 0); `adjust` builds the three tables from it.
- `print_color.rs`: the two texts, the seven-row layout (the places in "Calls this plan makes", taken from `maintenance`'s sizes where they match: `PADDING_X`, `PRINTER_WIDTH`, `COLUMN_GAP`, `ITEM_GAP`, `BUTTON_HEIGHT`, `BUTTON_WIDTH`, `TEXT_GAP`, `TEXT_WIDTH`, `NAME_HEIGHT`, `panel_top`, `panel_bottom` with the test's text's room of 88 under the button's top), and the doc comments that name the rows.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Print colors: brightness, contrast and shadows, on a page of two columns"

---

### Task 2: Four margins and where they put the print

Pure code only: nothing prints with four margins until Task 3.

**Files:**
- Create: `src/print/margins.rs` (`print/mod.rs` declares `pub mod margins;`)
- Modify: `src/print/printer.rs`, `src/print/printers.rs` (imports), `src/ui/maintenance.rs` (imports; its test `the_margin_buttons_stop_at_the_ends` moves to `margins.rs`)

**Interfaces:**
- Produces, in `print::margins`:
  - Moved, unchanged: `pub const MAX_MARGIN_MM: f32 = 5.0;`, `pub const MARGIN_STEP_MM: f32 = 0.5;`, `pub fn tidy_margin(value: f64) -> Option<f32>` (from `printers.rs`), `pub fn margin_text(mm: f32) -> String` («1.5 mm») and `pub fn margin_buttons(mm: f32) -> (bool, bool)` (from `ui/maintenance.rs`).
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Side { Top, Bottom, Left, Right }` with `pub const ALL: [Side; 4]` in that order, `pub fn key(self) -> &'static str` (`"top"`, `"bottom"`, `"left"`, `"right"`: the file's keys and the log's words) and `pub fn label(self) -> &'static str` («Arriba», «Abajo», «Izquierda», «Derecha»).
  - `#[derive(Debug, Clone, Copy, Default, PartialEq)] pub struct Margins` (private fields; each side always tidy):
    - `pub fn uniform(mm: f32) -> Margins`: the four sides at `tidy_margin(mm)`; all 0 for NaN.
    - `pub fn get(&self, side: Side) -> f32`
    - `pub fn step(&mut self, side: Side, steps: i32) -> f32`: moves it by `steps` half millimeters, stopping at 0 and 5, and returns it.
    - `pub fn set(&mut self, side: Side, value: f64) -> bool`: keeps `tidy_margin(value)`; `false`, changing nothing, for NaN.
    - `impl fmt::Display`: `top 1.5, bottom 3.0, left 1.5, right 3.0 mm`.
- Produces, in `print::printer` (used from Task 3, so `#[allow(dead_code)] // used from Task 3` until then):
  - `pub fn place_with_margins(image: (u32, u32), area: (i32, i32), dpi: (i32, i32), margins: &Margins) -> Option<Placement>`: `dpi` is (across, down); the Global Constraints' placement; `Some(place)` unchanged when `place_on_page` gives an empty place; `None` when the margins leave less than half of the place's width or height.
  - `pub fn print_place_text(margins: Option<&Margins>, placement: &Placement) -> String`: the end of the print's log line (`None` when printing without them).
- Items Tasks 3 to 5 start using get the dead-code marker naming the task.

- [ ] **Step 1: Write the failing tests**

In `margins.rs` (and `the_margin_buttons_stop_at_the_ends`, moved there unchanged):

```rust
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
fn each_side_steps_by_half_millimeters_from_0_to_5() {
    let mut margins = Margins::default();
    assert_eq!([1, 1, -1, -3, 20, 1].map(|steps| margins.step(Side::Bottom, steps)), [0.5, 1.0, 0.5, 0.0, 5.0, 5.0]);
    assert_eq!(Side::ALL.map(|side| margins.get(side)), [0.0, 5.0, 0.0, 0.0]);
    assert!(!margins.set(Side::Top, f64::NAN) && margins.get(Side::Top) == 0.0);
}

#[test]
fn one_margin_becomes_four_equal_sides() {
    assert_eq!(Side::ALL.map(|side| Margins::uniform(2.0).get(side)), [2.0; 4]);
    assert_eq!(Margins::uniform(1.26), sides([1.5; 4]));
    assert_eq!(Margins::uniform(7.0), sides([5.0; 4]));
    assert_eq!(Margins::uniform(f32::NAN), Margins::default());
}

#[test]
fn the_log_and_the_page_name_the_four_sides() {
    assert_eq!(sides([1.5, 3.0, 1.5, 3.0]).to_string(), "top 1.5, bottom 3.0, left 1.5, right 3.0 mm");
    assert_eq!(Margins::default().to_string(), "top 0.0, bottom 0.0, left 0.0, right 0.0 mm");
    assert_eq!(Side::ALL.map(Side::key), ["top", "bottom", "left", "right"]);
    assert_eq!(Side::ALL.map(Side::label), ["Arriba", "Abajo", "Izquierda", "Derecha"]);
}
```

In `printer.rs` (the existing margin tests stay until Task 3):

```rust
use crate::print::margins::{Margins, Side, tests::sides};

#[test]
fn no_margins_place_as_before() {
    for (image, area) in [((1200, 1800), (1200, 1800)), ((1200, 1800), (4760, 7200)), ((1800, 1200), (1200, 1800)), ((1200, 1800), (7200, 4760))] {
        for dpi in [(300, 300), (600, 300)] {
            assert_eq!(place_with_margins(image, area, dpi, &Margins::default()), Some(place_on_page(image, area)));
        }
    }
    let nothing = Placement { rotate: false, x: 0, y: 0, width: 0, height: 0 };
    assert_eq!(place_with_margins((1200, 1800), (0, 0), (300, 300), &Margins::uniform(2.0)), Some(nothing));
}

#[test]
fn the_designs_placements() {
    let at = |rotate, x, y, width, height| Some(Placement { rotate, x, y, width, height });
    // A print of 1200 x 1800; the margins are top, bottom, left, right.
    let cases = [
        ((1200, 1800), (300, 300), [0.0; 4], at(false, 0, 0, 1200, 1800)),
        ((1200, 1800), (300, 300), [1.5, 3.0, 1.5, 3.0], at(false, 18, 18, 1147, 1747)),
        ((1800, 1200), (300, 300), [1.5, 3.0, 0.0, 0.0], at(true, 35, 0, 1747, 1200)),
        ((1200, 1800), (600, 300), [1.0; 4], at(false, 24, 12, 1152, 1776)),
        ((2550, 3300), (300, 300), [1.5, 3.0, 1.5, 3.0], at(false, 193, 18, 2147, 3247)),
        ((100, 150), (300, 300), [0.0, 0.0, 2.5, 2.0], None),
        ((100, 150), (300, 300), [0.0, 0.0, 2.0, 2.0], at(false, 24, 0, 52, 150)),
        // Turned, the top and bottom margins go across, at the first resolution.
        ((1800, 1200), (600, 300), [1.0, 1.0, 0.0, 0.0], at(true, 24, 0, 1752, 1200)),
        // An unknown resolution means no margin on that axis.
        ((1200, 1800), (0, 300), [2.0; 4], at(false, 0, 24, 1200, 1752)),
        ((1200, 1800), (300, -1), [2.0; 4], at(false, 24, 0, 1152, 1800)),
    ];
    for (area, dpi, mm, expected) in cases {
        let margins = sides(mm);
        assert_eq!(place_with_margins((1200, 1800), area, dpi, &margins), expected, "{area:?} at {dpi:?}, {margins}");
    }
}

#[test]
fn each_margin_moves_only_its_own_edge() {
    // The page's edges: left, top, right, bottom. 2 mm is 24 px at 300 dpi.
    let edges = |p: Placement| (p.x, p.y, p.x + p.width, p.y + p.height);
    let only = |side| {
        let mut margins = Margins::default();
        margins.step(side, 4);
        margins
    };
    let upright = [
        (Side::Top, (0, 24, 1200, 1800)),
        (Side::Bottom, (0, 0, 1200, 1776)),
        (Side::Left, (24, 0, 1200, 1800)),
        (Side::Right, (0, 0, 1176, 1800)),
    ];
    for (side, expected) in upright {
        let placed = place_with_margins((1200, 1800), (1200, 1800), (300, 300), &only(side)).unwrap();
        assert_eq!(edges(placed), expected, "{side:?}");
    }
    // Turned clockwise: the print's top is the page's right, its right the
    // page's bottom, its bottom the page's left, its left the page's top.
    let turned = [
        (Side::Top, (0, 0, 1776, 1200)),
        (Side::Right, (0, 0, 1800, 1176)),
        (Side::Bottom, (24, 0, 1800, 1200)),
        (Side::Left, (0, 24, 1800, 1200)),
    ];
    for (side, expected) in turned {
        let placed = place_with_margins((1200, 1800), (1800, 1200), (300, 300), &only(side)).unwrap();
        assert!(placed.rotate);
        assert_eq!(edges(placed), expected, "{side:?} turned");
    }
}

#[test]
fn the_print_line_names_the_margins_and_where_the_print_went() {
    let upright = Placement { rotate: false, x: 18, y: 18, width: 1147, height: 1747 };
    assert_eq!(
        print_place_text(Some(&sides([1.5, 3.0, 1.5, 3.0])), &upright),
        "margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm, print at (18, 18) 1147 x 1747 px"
    );
    let turned = Placement { rotate: true, x: 35, y: 0, width: 1747, height: 1200 };
    assert_eq!(print_place_text(None, &turned), "without margins, print at (35, 0) 1747 x 1200 px, turned");
}
```

`margins.rs`' test module is `#[cfg(test)] pub(crate) mod tests`, so `printer.rs` and `printers.rs` use `sides`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked margins` and `cargo test --locked printer::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** `margins.rs`, the moves (`printers.rs` and `maintenance.rs` import from `print::margins`), `place_with_margins` and `print_place_text`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Four margins per print, each moving only its own edge, turned with the print"

---

### Task 3: Printing with four margins

**Files:**
- Modify: `src/print/printer.rs`, `src/print/windows.rs`, `src/ui/booth_screen.rs`, `src/ui/event_screen.rs`

**Interfaces:**
- Consumes: Task 2's `Margins`, `place_with_margins`, `print_place_text`.
- Produces, in `print::printer`:
  - `pub fn send_print(target: &PrintTarget, file: &Path, image: &RgbImage, margins: &Margins, colors: &PrintColors) -> anyhow::Result<()>`: as today, a chosen printer's print placed with `margins`.
  - `pub fn print_test(output_dir: &Path, printer: &str, margins: &Margins, colors: &PrintColors) -> TestPrintEnd`: as today; its first line logs `Test print: {path} on {printer:?}, colors {colors}, margins {margins}`.
  - `print_directly` (both versions) takes `margins: &Margins`.
  - `place_with_margin` and its three tests (`no_margin_places_as_before`, `a_margin_shrinks_and_centers`, `a_margin_that_leaves_less_than_half_is_ignored`) are removed: Task 2's tests cover the placement. `margin_pixels` and its test stay. `place_with_margins` and `print_place_text` get `#[cfg_attr(not(windows), allow(dead_code))]`, as `place_on_page` has.
- In `print::windows`: `print_image(printer: &str, document: &str, image: &RgbImage, margins: &Margins)` and `print_page(.., margins: &Margins)`. `print_page` takes the printable area and `dpi = (caps(LOGPIXELSX), caps(LOGPIXELSY))`, places with `place_with_margins`; when that is `None`, logs `log::warn!("Margins {margins} leave too little of the page; printing without them")` and uses `place_on_page`. Then one `log::info!` line, today's up to the dpi, then `print_place_text` (with `None` after the warning): `Printer {printer:?}: printable area {width} x {height} px, paper {} x {} px, printable area offset ({}, {}) px, {} x {} dpi, {place}`. The check for an empty place comes after it, as today.
- Callers, until Task 4 gives each side its own value: the booth's print job sends `Margins::uniform(self.printers.margin(name))` for a chosen printer and `Margins::default()` otherwise; `start_test_print` sends `Margins::uniform(self.printers.margin(&name))`.

- [ ] **Step 1: Write the failing tests** — in `printer.rs`' tests, each call of `send_print` and `print_test` passes `&Margins::uniform(mm)` where it passed `mm` (`printing_to_a_printer_needs_windows`, `nowhere_prints_nothing` and the three test print tests); remove the three tests named above.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked printer::`
Expected: the build fails: `send_print` and `print_test` take an `f32`.

- [ ] **Step 3: Implement** the signatures, `windows.rs` and the two callers.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Type-check for Windows.** In a new scratch folder outside the repository, a library crate with copies of `src/print/color.rs`, `src/print/margins.rs`, `src/print/printer.rs`, `src/print/windows.rs`, `src/repair.rs` and `src/sound.rs` at its root, and this `src/lib.rs`:

```rust
pub mod color;
pub mod margins;
pub mod printer;
pub mod repair;
pub mod sound;
#[cfg(windows)]
pub mod windows;
/// What `printer.rs` uses of the program's other modules.
pub mod storage {
    pub const PRINTS_DIR: &str = "impresiones";
    pub fn newest_print(_: &std::path::Path) -> Option<std::path::PathBuf> {
        None
    }
}
/// `printer.rs`' tests name `crate::print::…`.
pub mod print {
    pub use crate::{color, margins};
}
```

Its `Cargo.toml` (edition 2024) depends on `image = { version = "0.25", default-features = false, features = ["jpeg", "png"] }`, `anyhow = "1"`, `log = "0.4"` and `windows-sys = "0.61.2"` with the repository's features (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Graphics_Printing`, `Win32_Storage_Xps`, `Win32_Media_Audio`, `Win32_System_Com`, `Win32_System_Registry`, `Win32_System_Threading`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`), with `tempfile = "3"` as a dev-dependency.

Run there: `cargo check --target x86_64-pc-windows-msvc --all-targets` (the target is installed)
Expected: no errors and no warnings in `windows.rs` or in the code it calls (warnings about items the copied modules never use outside the program are expected).

- [ ] **Step 6: Commit and push** — "Print with four margins: the page's place, the warning and one log line". Push, and wait for "Lint and test (windows-latest)" to pass before Task 4.

---

### Task 4: Four margins in `impresoras.toml`; «Configuración» without the margin row

**Files:**
- Modify: `src/print/printers.rs`, `src/ui/maintenance.rs`, `src/ui/print_color.rs` (a test helper), `src/ui/event_screen.rs`, `src/ui/booth_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: Task 2's `Side`, `Margins`; Task 3's callers.
- Produces, in `print::printers`:
  - `PrinterSettings { margins: BTreeMap<String, Margins>, colors: BTreeMap<String, PrintColors> }`:
    - `pub fn margins(&self, printer: &str) -> Margins`: all 0 for a printer never adjusted. `margin` is removed.
    - `pub fn step_margin(&mut self, printer: &str, side: Side, steps: i32) -> f32`: keeps the printer's entry even when it is back at 0, and returns the side's new value.
    - `from_toml` reads each `[margins_mm]` entry: a number gives `Margins::uniform` of it; a table gives each of `top`, `bottom`, `left`, `right` its value (`Margins::set`; a missing side is 0); the warnings in "Calls this plan makes" for a NaN number, an entry that is neither, a side that is not a number (or NaN) and an unknown key. A table entry is kept even when all its keys were skipped.
    - `to_toml` writes `[margins_mm."<printer>"]` with the four keys as floats (`bottom = 3.0`), for every printer that has a margins entry; `[colors]` as before.
  - `pub enum Change { Margins, Colors }` and `pub struct Unsaved { pub margins: bool, pub colors: bool }`, as before. `margins` is read from Task 6 (marker until then).
- Produces, in `ui::maintenance`:
  - Removed: `MARGIN_NOTE`, `MARGIN_UNSAVED`, `NO_PRINTER_MARGIN`, `COMMAND_MARGIN`, `MarginView`, `margin_view`, `MARGIN_LABEL_WIDTH`, `MARGIN_VALUE_WIDTH`, `PanelAction::MarginDown` and `MarginUp`, and the margin row in `show_printer`.
  - Texts, verbatim: `NO_PRINTER_TEXT` «No hay una impresora elegida. Elige una en la pantalla del evento para ajustar sus márgenes y su color.»; `COMMAND_TEXT` «Se imprime con el comando de impresión de photobooth.toml, así que los márgenes y el color no aplican.»
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum PrinterChoice { Printer(String), NoPrinter, Command }`, `pub fn printer_choice(target: &PrintTarget) -> PrinterChoice`, and `PrinterChoice::text(&self) -> Option<&'static str>`: none for a printer, else the text that says why there is nothing to adjust (shown as a note).
  - `PrinterView { pub choice: PrinterChoice, pub maintenance: bool, pub maintenance_error: Option<String> }`.
  - `PrinterParts { pub chosen: bool, pub text: Option<f32>, pub maintenance: Option<MaintenanceParts> }` (`text` only without a printer) and `PrinterLayout { heading, name: Option<Rect>, text: Option<Rect>, maintenance, error, tip }`: with a printer, the heading, the name, «Mantenimiento de la impresora», its error and the tip; without one, the heading, the text, then the same.
- In the app: `printer_view()` gives `printer_choice(&target)`; `step_margin(&mut self, side: Side, steps: i32)` steps and saves as before, records `Change::Margins` and logs `Printer {name:?}: margins {margins}, saved in {PRINTERS_FILE}` or, as an error, `Printer {name:?}: margins {margins}, not saved: {e:#}` (marker: used from Task 6); the booth's print job and `start_test_print` send `self.printers.margins(name)`.
- `margin_text`, `margin_buttons` and `Side::label` wait for Task 5 (markers).

- [ ] **Step 1: Write the failing tests**

In `printers.rs`, the other tests keep what they check, with `margins(..)` and `step_margin(.., side, ..)`:
- `a_printer_never_adjusted_has_no_margin` compares with `Margins::default()`.
- `steps_are_half_millimeters_from_0_to_5` steps `Side::Top` and checks that the other three sides and another printer stay at 0.
- `printer_names_round_trip_whatever_their_characters` and `margins_and_colors_round_trip_together_whatever_the_names` step a different side for each name; the second also adds a printer "Solo márgenes", stepped up and back to 0.
- `odd_values_are_clamped_rounded_or_skipped` keeps its input (today's number form) and its three warnings; its expected settings step the four sides of each printer.
- `a_save_writes_every_margin_through_a_temporary_file`, `saving_one_kind_keeps_the_other` and `a_save_that_fails_says_so_and_keeps_the_values` step `Side::Top` and read `margins("Canon G1010 series").get(Side::Top)`; the last part of `odd_colors_are_clamped_rounded_or_skipped` reads `margins("p")` as `sides([1.0; 4])`.
- `a_failed_save_shows_only_its_own_message_until_a_save_succeeds` uses `Change::Margins` and `Unsaved { margins, colors }`.
- `the_colors_read_as_the_design_shows` drops its `"\"Canon G1010 series\" = 1.0"` line.
- `todays_file_reads_with_every_color_at_zero` is replaced by the first test below.

New or rewritten:

```rust
use crate::print::margins::{Margins, Side, tests::sides};

#[test]
fn todays_file_gives_four_equal_sides_and_is_written_as_tables() {
    let (settings, warnings) = PrinterSettings::from_toml("[margins_mm]\n\"Canon G1010 series\" = 2.0\n").unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(settings.margins("Canon G1010 series"), sides([2.0; 4]));
    assert_eq!(settings.colors("Canon G1010 series"), PrintColors::default());
    let written = settings.to_toml();
    for line in ["[margins_mm.\"Canon G1010 series\"]", "top = 2.0", "bottom = 2.0", "left = 2.0", "right = 2.0"] {
        assert!(written.lines().any(|l| l == line), "{line}: {written}");
    }
    assert!(!written.contains("\"Canon G1010 series\" = 2.0"), "{written}");
    assert_eq!(PrinterSettings::from_toml(&written).unwrap(), (settings, vec![]));
}

#[test]
fn the_file_reads_as_the_design_shows() {
    let text = "[colors.\"Canon G1010 series\"]\nbrightness = 0\ncontrast = 10\ncyan = 0\nmagenta = 0\nsaturation = 10\nshadows = 20\nyellow = 15\n\n[margins_mm.\"Canon G1010 series\"]\nbottom = 3.0\nleft = 1.5\nright = 3.0\ntop = 1.5\n";
    let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(settings.margins("Canon G1010 series").to_string(), "top 1.5, bottom 3.0, left 1.5, right 3.0 mm");
    assert_eq!(settings.colors("Canon G1010 series").get(Adjustment::Shadows), 20);
    assert_eq!(PrinterSettings::from_toml(&settings.to_toml()).unwrap(), (settings, vec![]));
}

#[test]
fn odd_margins_are_clamped_rounded_or_skipped() {
    let text = "[margins_mm]\na = 2.0\nb = nan\nc = \"2\"\nd = true\n\n[margins_mm.e]\ntop = 5.3\nbottom = -1\nleft = 1.26\nright = 1.24\n\n[margins_mm.f]\ntop = nan\nbottom = \"1\"\narriba = 2.0\nright = 1.5\n";
    let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
    let mut expected = PrinterSettings::default();
    for side in Side::ALL {
        expected.step_margin("a", side, 4);
    }
    for (side, steps) in Side::ALL.into_iter().zip([10, 0, 3, 2]) {
        expected.step_margin("e", side, steps);
    }
    expected.step_margin("f", Side::Right, 3);
    assert_eq!(settings, expected, "b, c and d are skipped; f's other sides are 0");
    assert_eq!(warnings.len(), 6, "{warnings:?}");
    for word in ["\"b\"", "\"c\"", "\"d\"", "top margin", "bottom margin", "\"arriba\""] {
        assert!(warnings.iter().any(|w| w.contains(word)), "{word}: {warnings:?}");
    }
    let (settings, warnings) = PrinterSettings::from_toml("margins_mm = 3\n").unwrap();
    assert_eq!((settings, warnings.len()), (PrinterSettings::default(), 1));
}
```

In `maintenance.rs`: `the_printer_column_says_what_the_margin_does` is replaced by `the_printer_column_says_why_nothing_can_be_adjusted` below; `fullest` gives `chosen: true` and `text: None`; `the_fullest_panel_fits_and_nothing_overlaps` drops the margin row's four rects and `p.text`; `the_fixed_texts_show_whole_at_the_booths_scale_too` checks `QUICK_CLEANING_TIP`, `NO_PRINTER_TEXT` and `COMMAND_TEXT` for «Impresora»; `the_color_button_sits_left_in_the_bottom_row_with_a_printer_only` expects «Color de la impresión» at (60, 609.5). Then:

```rust
#[test]
fn the_columns_sit_where_the_mockup_puts_them() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let l = panel_layout(screen, &fullest(&painter(screen)));
    // «Programa» is the taller column now: 479, and 204 around it.
    assert_eq!(l.panel, Rect::from_min_size(pos2(24.0, 18.5), vec2(1232.0, 683.0)));
    let p = &l.printer;
    assert_eq!(p.heading, Rect::from_min_size(pos2(60.0, 110.5), vec2(360.0, 31.0)));
    assert_eq!(p.name, Some(Rect::from_min_size(pos2(60.0, 155.5), vec2(360.0, 24.0))));
    assert_eq!(p.text, None, "nothing to say with a printer chosen");
    assert_eq!(p.maintenance, Some(Rect::from_min_size(pos2(60.0, 193.5), vec2(360.0, 64.0))));
    assert_eq!((l.program_heading.left(), l.check.left(), l.check.width()), (460.0, 460.0, 260.0));
    assert_eq!((l.check_text.left(), l.check_text.width()), (740.0, 480.0));
    let (start, cancel) = (l.start_repair.unwrap(), l.cancel_repair.unwrap());
    assert_eq!((start.left(), cancel.left(), cancel.width()), (460.0, 740.0, 200.0));
    assert_eq!(l.close, Rect::from_min_size(pos2(1100.0, 609.5), vec2(120.0, 64.0)));
}

#[test]
fn the_printer_column_says_why_nothing_can_be_adjusted() {
    let canon = PrintTarget::Printer("Canon G1010 series".into());
    assert_eq!(printer_choice(&canon), PrinterChoice::Printer("Canon G1010 series".into()));
    assert_eq!(printer_choice(&canon).text(), None);
    assert_eq!(printer_choice(&PrintTarget::Nowhere).text(), Some(NO_PRINTER_TEXT));
    let command = PrintTarget::Command(vec!["lp".into(), "{file}".into()]);
    assert_eq!(printer_choice(&command).text(), Some(COMMAND_TEXT));
    assert_eq!(NO_PRINTER_TEXT, "No hay una impresora elegida. Elige una en la pantalla del evento para ajustar sus márgenes y su color.");
    assert_eq!(COMMAND_TEXT, "Se imprime con el comando de impresión de photobooth.toml, así que los márgenes y el color no aplican.");
}

#[test]
fn without_a_printer_the_column_says_why_where_the_name_was() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let mut parts = fullest(&painter(screen));
    parts.printer.chosen = false;
    parts.printer.text = Some(66.0);
    let p = panel_layout(screen, &parts).printer;
    assert_eq!(p.name, None);
    assert_eq!(p.text.map(|text| text.top()), Some(p.heading.bottom() + ITEM_GAP));
    assert_eq!(p.maintenance.unwrap().top(), p.text.unwrap().bottom() + ITEM_GAP);
}
```

In `print_color.rs`' tests, `fullest_configuracion` gives `choice: PrinterChoice::Printer("Canon G1010 series".into())`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** the file, «Impresora» and the app's side as the Interfaces say.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "impresoras.toml keeps four margins per printer; Configuración loses its margin row"

---

### Task 5: The «Márgenes de la impresión» page

**Files:**
- Create: `src/ui/print_margins.rs` (`ui/mod.rs` declares `mod print_margins;`)
- Modify: `src/ui/print_color.rs` (the test print's texts by page), `src/ui/maintenance.rs` (`show_steps`)

**Interfaces:**
- Consumes: Task 2's `Side`, `Margins`, `margin_text`, `margin_buttons`; `print_color`'s `TestPrint`; `maintenance`'s sizes, `show_framed`, `text_galley`, `name_galley`, `panel_top`, `panel_bottom`; `ui`'s `Picture` and `fit_rect`; `widgets`' `FIELD_FILL`, `IVORY`, `outline_button_enabled`; in its tests, `print_color::cover_after_switch` and `touch::Presses`.
- Produces, in `print_color`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum TestPage { Colors, Margins }`.
  - `TestPrint::text(&self, page: TestPage) -> (String, Tone)`: as today for `Colors`; for `Margins`, `Ready` is `MARGINS_TEST_READY` and `Sent` is `MARGINS_TEST_SENT`, the others as for `Colors`. The color page calls it with `TestPage::Colors`.
  - Texts, verbatim: `MARGINS_TEST_READY` «Imprime otra vez la última impresión con estos márgenes, para compararla con la anterior.»; `MARGINS_TEST_SENT` «Se mandó la prueba a la impresora. Si una orilla sigue cortada o con línea blanca, muévela otro medio milímetro y prueba de nuevo.»
- Produces, in `maintenance`: `pub(super) fn show_steps(ui: &Ui, items: [Rect; 3], ids: (Id, Id), value: &str, enabled: (bool, bool)) -> (bool, bool)`: «−» (34 pt), the value (26 pt, centered) and «+»; `show_stepper` draws its label, then calls it.
- Produces, in `print_margins` (used from Task 6):
  - Texts, verbatim: `MARGINS_NOTE` «Cada número mueve solo su orilla de la impresión, medio milímetro por toque. Si una orilla sale cortada en el papel, súbela; si sale con una línea blanca, bájala.»; `MARGINS_UNSAVED` «No se pudieron guardar los márgenes; se usarán hasta cerrar el programa.» On screen also: the title «Márgenes de la impresión», the four labels, «−», «+», «Imprimir prueba», «Regresar».
  - `#[derive(Debug, Clone, PartialEq)] pub struct MarginsView { pub name: String, pub margins: Margins, pub unsaved: bool, pub test: TestPrint }` with `pub fn note(&self) -> (&'static str, Tone)`: `MARGINS_NOTE` as a note, or `MARGINS_UNSAVED` as a problem while `unsaved`.
  - Sizes: `SIDE_WIDTH = 252.0`, `SIDE_LABEL_HEIGHT = 24.0`, `SIDE_LABEL_GAP = 8.0`, `SIDE_VALUE_WIDTH = 104.0`, `PICTURE_SIZE = vec2(120.0, 180.0)`, `RIGHT_WIDTH = 456.0`; the note and the test's text both stop at `TEXT_ROWS` (4).
  - `#[derive(Debug, Clone, Copy, PartialEq)] pub struct MarginsLayout { pub panel: Rect, pub title: Rect, pub name: Rect, pub sides: [[Rect; 4]; 4], pub picture: Rect, pub note: Rect, pub test: Rect, pub test_text: Rect, pub back: Rect }`, `sides[i]` being `Side::ALL[i]`'s label row, «−», value and «+»; `note` and `test_text` are their 4 rows' room (88 tall).
  - `pub fn margins_layout(screen: Rect) -> MarginsLayout`: the places in "Calls this plan makes", centered on `screen`.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum MarginsAction { Down(Side), Up(Side), Test, Back }`.
  - `pub(super) fn show_margins_panel(ctx: &egui::Context, screen: Rect, view: &MarginsView, preview: Option<&Picture>) -> Option<MarginsAction>`: framed by `show_framed` (Esc or a tap outside is `Back`); the title (40 pt), the name, each label (22 pt, ivory, centered on its row), `show_steps` with `margin_text` and `margin_buttons`, the picture (`fit_rect` of the preview's size in `picture`, or `FIELD_FILL` over `picture`), the note (`text_galley`, `RIGHT_WIDTH`, `TEXT_ROWS`, in `view.note()`'s tone), «Imprimir prueba» (22 pt, enabled unless `view.test.sending()`), its text (`view.test.text(TestPage::Margins)`, `RIGHT_WIDTH`, `TEXT_ROWS`) and «Regresar». The steps' buttons are made «Arriba», «Izquierda», «Derecha», «Abajo», then «Imprimir prueba», then «Regresar», so Tab follows the spec.
- The page's items wait for Task 6 (dead-code marker on `mod print_margins;`; remove the markers on `margin_text`, `margin_buttons` and `Side::label`).

- [ ] **Step 1: Write the failing tests**

In `print_color.rs`: `each_test_state_says_how_it_went` calls `state.text(TestPage::Colors)`; `the_texts_show_whole_at_both_scales` too; `switching_pages_neither_fades_nor_moves_the_panel` goes on from «Configuración» to the margins page for 30 more frames (`show_margins_panel(ui.ctx(), screen, &margins_view, None)`): frame 90 is checked as frames 30 and 60 are, and its frame is at (24, 39), 1232 × 642. New:

```rust
#[test]
fn the_margins_page_says_ready_and_sent_in_its_own_words() {
    let ready = TestPrint::Ready;
    assert_eq!(ready.text(TestPage::Margins), (MARGINS_TEST_READY.to_string(), Tone::Note));
    let sent = TestPrint::Ended(TestPrintEnd::Sent);
    assert_eq!(sent.text(TestPage::Margins), (MARGINS_TEST_SENT.to_string(), Tone::Good));
    for other in [TestPrint::Sending, TestPrint::Ended(TestPrintEnd::NoPrint)] {
        assert_eq!(other.text(TestPage::Margins), other.text(TestPage::Colors));
    }
    assert_eq!(MARGINS_TEST_READY, "Imprime otra vez la última impresión con estos márgenes, para compararla con la anterior.");
    assert_eq!(MARGINS_TEST_SENT, "Se mandó la prueba a la impresora. Si una orilla sigue cortada o con línea blanca, muévela otro medio milímetro y prueba de nuevo.");
}
```

In `print_margins.rs`:

```rust
use super::*;
use crate::print::margins::{Margins, Side};
use crate::print::printer::TestPrintEnd;
use crate::ui::maintenance::{PANEL_WIDTH, painter_at};
use crate::ui::print_color::{TEST_SENDING, TEST_SENT, TestPage, TestPrint, cover_after_switch};
use crate::ui::touch::Presses;
use eframe::egui::{Order, Pos2, pos2, vec2};

fn view(test: TestPrint) -> MarginsView {
    MarginsView { name: "Canon G1010 series".into(), margins: Margins::default(), unsaved: false, test }
}

#[test]
fn a_failed_save_takes_the_notes_place() {
    assert_eq!(view(TestPrint::Ready).note(), (MARGINS_NOTE, Tone::Note));
    let unsaved = MarginsView { unsaved: true, ..view(TestPrint::Ready) };
    assert_eq!(unsaved.note(), (MARGINS_UNSAVED, Tone::Problem));
    assert_eq!(MARGINS_NOTE, "Cada número mueve solo su orilla de la impresión, medio milímetro por toque. Si una orilla sale cortada en el papel, súbela; si sale con una línea blanca, bájala.");
    assert_eq!(MARGINS_UNSAVED, "No se pudieron guardar los márgenes; se usarán hasta cerrar el programa.");
}

#[test]
fn one_test_print_is_shared_by_the_two_pages() {
    // The app keeps one test print; each page shows it in its own words.
    let mut test = TestPrint::Ready;
    assert!(test.start(), "«Imprimir prueba» on the color page");
    test.reopened(); // then the margins page opens
    let margins = view(test.clone());
    assert!(margins.test.sending(), "«Imprimir prueba» is off here too");
    assert_eq!(margins.test.text(TestPage::Margins).0, TEST_SENDING);
    assert!(!test.start(), "one test at a time, whichever page sent it");
    test.end(TestPrintEnd::Sent);
    assert_eq!(test.text(TestPage::Margins).0, MARGINS_TEST_SENT);
    assert_eq!(test.text(TestPage::Colors).0, TEST_SENT);
    test.reopened();
    assert_eq!(test, TestPrint::Ready, "opening a page forgets a finished test");
}

#[test]
fn the_page_sits_where_the_mockup_puts_it() {
    let l = margins_layout(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    assert_eq!(l.panel, at(24.0, 39.0, 1232.0, 642.0));
    assert_eq!(l.title.min, pos2(60.0, 67.0));
    assert_eq!(l.name, at(60.0, 131.0, 360.0, 24.0));
    // A side from (x, y): its label row, then «−», the value and «+» 8 under it.
    let side = |x: f32, y: f32| {
        [at(x, y, 252.0, 24.0), at(x, y + 32.0, 64.0, 64.0), at(x + 74.0, y + 32.0, 104.0, 64.0), at(x + 188.0, y + 32.0, 64.0, 64.0)]
    };
    // In `Side::ALL`'s order: top, bottom, left, right.
    assert_eq!(l.sides, [side(266.0, 169.0), side(266.0, 473.0), side(60.0, 321.0), side(472.0, 321.0)]);
    assert_eq!(l.picture, at(332.0, 279.0, 120.0, 180.0));
    assert_eq!(l.note, at(764.0, 131.0, 456.0, 88.0));
    assert_eq!(l.test, at(764.0, 233.0, 260.0, 64.0));
    assert_eq!(l.test_text, at(764.0, 311.0, 456.0, 88.0));
    assert_eq!(l.back, at(1100.0, 589.0, 120.0, 64.0));
}

#[test]
fn the_page_fits_and_nothing_overlaps() {
    for size in [vec2(1280.0, 720.0), vec2(1280.0, 960.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let l = margins_layout(screen);
        assert!(screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH, "{size:?}: {:?}", l.panel);
        assert!((l.panel.center() - screen.center()).length() < 1.0);
        let buttons: Vec<Rect> = l.sides.iter().flat_map(|side| [side[1], side[3]]).chain([l.test, l.back]).collect();
        assert!(buttons.iter().all(|button| button.height() >= 64.0 && button.width() >= 64.0));
        let all: Vec<Rect> = [l.title, l.name, l.picture, l.note, l.test, l.test_text, l.back]
            .into_iter()
            .chain(l.sides.into_iter().flatten())
            .collect();
        for (i, a) in all.iter().enumerate() {
            assert!(l.panel.contains_rect(*a), "{a:?}");
            for b in &all[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} and {b:?}");
            }
        }
    }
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
            let text = state.text(TestPage::Margins);
            assert!(!text_galley(&p, &[text.clone()], RIGHT_WIDTH, TEXT_ROWS).elided, "{text:?}");
        }
        for text in [MARGINS_NOTE, MARGINS_UNSAVED] {
            assert!(!text_galley(&p, &[(text.to_string(), Tone::Note)], RIGHT_WIDTH, TEXT_ROWS).elided, "{text}");
        }
        for side in Side::ALL {
            assert!(p.layout_no_wrap(side.label().into(), font(22.0), IVORY).size().x <= SIDE_WIDTH);
        }
        for mm in [0.0, 5.0] {
            assert!(p.layout_no_wrap(margin_text(mm), font(26.0), IVORY).size().x <= SIDE_VALUE_WIDTH);
        }
        assert_eq!(name_galley(&p, &"Impresora de la sala de eventos ".repeat(4)).rows.len(), 1);
    }
}

#[test]
fn after_a_switch_the_margins_page_is_covered_until_the_presses_are_quiet() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    for quiet in [false, true] {
        let ctx = egui::Context::default();
        let presses = Presses { at: vec![], quiet };
        let mut covering = None;
        // egui measures a new area on its first frame and uses that size after.
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            ctx.run_ui(input, |ui| {
                show_margins_panel(ui.ctx(), screen, &view(TestPrint::Ready), None);
                covering = Some(cover_after_switch(ui.ctx(), screen, &presses));
            })
            .drop_without_applying_deltas();
        }
        assert_eq!(covering, Some(!quiet));
        // Where «Márgenes de la impresión» was in «Configuración», and on «Regresar».
        for spot in [pos2(640.0, 640.0), pos2(1160.0, 620.0)] {
            let covered = ctx.layer_id_at(spot).map(|layer| layer.order) == Some(Order::Tooltip);
            assert_eq!(covered, !quiet, "{spot:?}");
        }
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked print_margins` and `cargo test --locked print_color::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement** `TestPage` and the two texts, `show_steps`, and the page.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "The Márgenes de la impresión page: four sides around the print, and the shared test print"

---

### Task 6: «Configuración» opens the margins page

**Files:**
- Modify: `src/ui/maintenance.rs`, `src/ui/mod.rs`, `src/ui/event_screen.rs`

**Interfaces:**
- Consumes: Task 4's `step_margin(side, steps)`, `Unsaved::margins`; Task 5's page.
- Produces, in `maintenance`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PanelPage { Configuracion, Colors, Margins }`; `MaintenancePanel` keeps `page: PanelPage` in place of `colors`: `pub fn show(&mut self, page: PanelPage)`, `pub fn back(&mut self)` (to `Configuracion`), `pub fn page(&self) -> PanelPage`; `open()` starts on `Configuracion`; `is_open()` stays true on every page. `show_colors` and `shows_colors` are removed.
  - `PanelLayout` gains `pub margins: Option<Rect>`: 360 × 64 at x `PADDING_X + PRINTER_WIDTH + COLUMN_GAP` (436) in «Cerrar»'s row, when `colors` is there. `PanelAction` gains `Margins`.
  - «Márgenes de la impresión»: `outline_button_enabled`, 22 pt, enabled while `view.can_close`, made right after «Color de la impresión».
- In the app:
  - `event_screen.rs`: `pub(super) fn margins_view(&self) -> Option<MarginsView>` (for `PrintTarget::Printer(name)`: its margins, `self.unsaved.margins`, a clone of `self.test_print`) and `pub(super) fn print_preview(&self) -> Option<&Picture>` (`self.event.preview`); `step_margin` loses its marker.
  - `mod.rs`: `show_maintenance` shows the page `self.panel.page()` names. On «Configuración», `PanelAction::Margins` → `panel.show(PanelPage::Margins)`, `test_print.reopened()`, `panel_shield = true` (`Colors` the same with `PanelPage::Colors`). A new `show_margins_page`, beside `show_color_page`: from `margins_view()`, `Down(side)` / `Up(side)` → `step_margin(side, -1 / 1)`; `Test` → `start_test_print(ctx)`; `Back` → `panel.back()`, `panel_shield = true`; with no view, `panel.back()`; the page gets `self.print_preview()`.

- [ ] **Step 1: Write the failing tests** (in `maintenance`'s tests; `the_fullest_panel_fits_and_nothing_overlaps` adds `l.margins` to its buttons and to `all`; `the_color_page_keeps_the_panel_open` and `jobs_report_into_configuracion_while_the_color_page_shows` use `show(PanelPage::Colors)` and `page()`)

```rust
#[test]
fn the_margins_button_sits_beside_the_color_button() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let mut parts = fullest(&painter(screen));
    let l = panel_layout(screen, &parts);
    assert_eq!(l.margins, Some(Rect::from_min_size(pos2(460.0, 609.5), vec2(360.0, 64.0))));
    assert_eq!(l.margins.unwrap().top(), l.close.top());
    parts.printer.chosen = false;
    assert_eq!(panel_layout(screen, &parts).margins, None);
}

#[test]
fn the_margins_page_keeps_the_panel_open() {
    let mut panel = MaintenancePanel::new(None);
    panel.open();
    panel.show(PanelPage::Margins);
    assert!(panel.is_open() && panel.page() == PanelPage::Margins, "the form's keys stay blocked");
    panel.back();
    assert!(panel.is_open() && panel.page() == PanelPage::Configuracion);
    panel.show(PanelPage::Margins);
    assert!(panel.close());
    panel.open();
    assert_eq!(panel.page(), PanelPage::Configuracion, "«Configuración» opens on its own page");
}

#[test]
fn jobs_report_into_configuracion_while_the_margins_page_shows() {
    let mut panel = MaintenancePanel::new(None);
    panel.open();
    assert!(panel.start(ProgramJob::Check));
    panel.show(PanelPage::Margins);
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

- [ ] **Step 3: Implement** the pages, the button and the app's side as the Interfaces say. Remove the dead-code markers Tasks 2 to 5 left.

- [ ] **Step 4: Run the tests and the marker check**

Run: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings` and `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'`
Expected: all pass, no warnings, and the grep prints nothing.

- [ ] **Step 5: Commit** — "Configuración opens Márgenes de la impresión: steps per side, saved per printer, and the test print"

---

### Task 7: Docs, the walk and CI

**Files:**
- Modify: `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-08-booth-feedback-design.md`

- [ ] **Step 1: README.md** (English; the spec's decision 9)
  - "Getting the program": `impresoras.toml` keeps the four margins and the seven values of each printer; deleting it forgets both.
  - "First setup of the printer": a margin becomes the margins.
  - "The event screen" and "Configuración": no margin row in «Impresora»; the two buttons «Color de la impresión» and «Márgenes de la impresión» (only with a chosen printer and no `print_command`, off while reinstalling); the two texts quoted as the spec quotes them.
  - A new section «Márgenes de la impresión», after «Color de la impresión»: what each side does (spec decision 4), where the top is, the slight stretch (decision 5), «Imprimir prueba» and its texts, the message when saving fails, «Regresar», Esc and a tap outside; and the update: the old margin is copied to the four sides, two edges may come out a little further out than before, so print a test once.
  - «Color de la impresión»: the seven values and what the new three do (decision 1), the new note, the test's new "Sent" text.
  - Troubleshooting: "one edge is cut and the opposite one has a white line" (raise the cut side's margin, lower the other's) and "the blacks look gray" («Sombras», then «Contraste»).
  - "To check on the real booth": check 27 says all seven values; check 31 says the margins; check 32 drops "(the margin by 0.5 mm)"; new checks 33 to 41 are the spec's nine ("To check on the real booth").
  - The module map: `print/color.rs` (seven values), `print/margins.rs`, `print/printers.rs` (four margins per printer), `print/printer.rs` (the placement with four margins), `ui/print_margins.rs`, and «Configuración»'s line (three pages).
- [ ] **Step 2: CLAUDE.md**
  - The module map: as in the README; `ui/maintenance.rs` has three pages («Configuración», the color page, the margins page), and «Configuración» has no margin row.
  - Gotchas, the Windows type-check: Task 3's Step 5 recipe (the copied files, `lib.rs` with `storage` and `print`, the dependencies and features), in place of today's shorter one.
- [ ] **Step 3: The booth feedback design** — under its 2026-12-09 line: `> **Changed on 2026-12-17:** [the print tone and margins design](2026-12-17-print-tone-and-margins-design.md) replaces decision 7's single margin with a margin per side, kept as a table per printer (its decisions 4 to 6), and takes the margin row out of decision 6's «Configuración» (its decision 7).`
- [ ] **Step 4: The walk** — CLAUDE.md's walk under Xvfb, from an empty temporary folder, with a release build.
  Expected: everything CLAUDE.md lists. Then, from a new start, ten Tabs and Enter open «Configuración»: with «No imprimir» chosen, «Impresora» says «No hay una impresora elegida. Elige una en la pantalla del evento para ajustar sus márgenes y su color.», with no margin row and neither «Color de la impresión» nor «Márgenes de la impresión» (Linux lists no printers, so the two pages are covered by their tests and the booth checks). Esc closes the panel. Keep the screenshot for the PR.
- [ ] **Step 5: Verify**

Run: `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `git diff --stat 9c16376 -- Cargo.toml Cargo.lock` and `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'`
Expected: all pass; the diff and the grep print nothing.

- [ ] **Step 6: Commit, push, wait** — "Docs for the print tone and the margins per side". Push, and wait for CI to pass on Ubuntu, Windows and macOS, the Windows release build and its checks included.
