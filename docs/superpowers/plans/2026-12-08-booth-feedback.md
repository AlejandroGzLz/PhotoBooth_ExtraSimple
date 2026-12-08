# Changes After the First Booth Test Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The owner's notes from the first booth test: the window opens fullscreen by itself, every touch on the on-screen keyboard types its key, taps forgive a sloppy finger, the camera's picture stays mirrored on screen, a 7-second countdown, a «Configuración» panel with a margin per printer, «¿Volver al menú?», a 5-second hint pointing at the corner, more confetti, a program icon and a start prompt that only asks for a tap.

**Architecture:** As everywhere in the program, pure functions carry each change and its tests, and the UI calls them: `ui/window.rs` (the window's options, F11, the log line, the tap rules, the icon), `ui/touch.rs` (which presses count), `keyboard::key_at` and the keyboard's shield, `booth_screen::mirrored`, `CornerHint` and `hint_layout`, `print/margins.rs` and `place_with_margin`, and the «Configuración» panel's layout in `maintenance.rs`. Windows code applies the margin in GDI, and a build script embeds the icon in `photobooth.exe`.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), toml 1 and image 0.25 (already used), windows-sys 0.61 (GDI), winresource 0.1.34 (new; Windows build script only), tempfile (tests); Node with the container's Playwright Chromium (the icon's PNGs, by hand); Xvfb, xdotool and ImageMagick for the walk.

**Spec:** `docs/superpowers/specs/2026-12-08-booth-feedback-design.md` (approved by the owner on 2026-12-08, commit d0ef6a3). Read it before each task: it holds the reasons and every Spanish text; this plan holds the names, values and tests. The mockups are in `docs/superpowers/specs/2026-12-04-backgrounds/` (`Configuracion.dc.html`, `Aviso-Esquina.dc.html`, `FondoConfetiMas.dc.html`, `Icono.dc.html`, `Volver.dc.html`).

## Global Constraints

- The booth runs Windows 10 or 11 on a 1920 × 1080 touch monitor at 100 % scaling (one point is 1.5 pixels). The program still builds, lints and passes its tests on Ubuntu, Windows and macOS (CI).
- Rust 2024, eframe 0.38 with `eframe::Renderer::Glow`. harfrust 0.15.0, skrifa 0.49.0 and vello_cpu 0.4.0 stay as they are.
- No new runtime dependency. One new build dependency, in Task 11 only: `[target.'cfg(windows)'.build-dependencies] winresource = { version = "0.1.34", default-features = false }`. `git diff Cargo.lock` then shows only the `winresource` package added.
- Positions and sizes are the mockups', in the 1280 × 720 design box. `ui::ui_scale` and `fit_zoom` do not change; the booth screen's pieces scale with `booth_screen::design_scale(screen)`.
- On-screen text is Spanish with "tú", exactly as the spec quotes it; the texts in this plan are copied from it. Code, comments, logs, docs and commit messages are in English.
- The mirror rule: saved photos and prints are never mirrored. On screen, with `mirror_preview` (the default), the camera's picture is mirrored wherever it shows; the print preview never is.
- The anti-goals hold everywhere: one touch never types twice nor a key nobody touched; the margin never changes the saved print or the preview; the hint never swallows a tap nor covers the countdown; nothing asks the owner to change Windows settings; no new DLL (CI's `dumpbin` check stays green).
- Tests never print, never open windows and never start a process. File tests work only inside `tempfile::tempdir()`.
- Dead code: an item nothing reachable from `main` uses yet gets `#[allow(dead_code)] // used from Task N`, and Task N removes the marker. Items used only by Windows code get `#[cfg_attr(not(windows), allow(dead_code))]` for good. At the end, `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'` prints nothing.
- Before every commit: `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- Windows-only code cannot be built for Windows in this container. After Task 8, type-check it as CLAUDE.md (Gotchas) says. After Tasks 8 and 11, push and wait for "Lint and test (windows-latest)" and the Windows release build to pass before the next task.
- Branch `claude/nifty-newton-jyddwg`; push with `git push -u origin claude/nifty-newton-jyddwg`. Every commit message ends with the session's two attribution lines. [AlejandroGzLz/PhotoBooth_ExtraSimple#4](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/pull/4) stays a draft: never mark it ready, never merge it.

## Review Focus

1. **A touch whose end never arrives** (Windows can drop a touch's end, as when the finger leaves the screen's edge). Expected: after 5 s without news the finger counts as lifted, so the mouse works again and the keyboard's shield comes down. Pinned by `a_finger_without_news_for_five_seconds_counts_as_lifted` in Task 2.
2. **Printer names that need quoting in TOML or are not ASCII** (accents, quotes, brackets, dots, `=`, `#`). Expected: each printer keeps its own margin across a restart. Pinned by `printer_names_round_trip_whatever_their_characters` in Task 7.
3. **An `impresoras.toml` edited by hand with odd values** (an integer, a negative, above 5, between steps, `inf`, `nan`, a string, a boolean, `margins_mm` not a table). Expected: clamped, rounded or skipped with a warning; the program never stops. Pinned by `odd_values_are_clamped_rounded_or_skipped` in Task 7.
4. **A printer driver that reports a resolution of 0, a negative one, or different horizontal and vertical ones.** Expected: each axis gets its own margin in pixels, and an unusable resolution gives no margin instead of a broken placement. Pinned by `margin_pixels_handle_odd_resolutions` in Task 8.
5. **Two keys touched in the same frame, the first of which changes the keyboard** (fills the line, turns the page, uses up Mayús). Expected: the second key is read on the keyboard as the first left it. Pinned by `keys_in_one_frame_follow_each_other` in Task 3.

## Calls this plan makes

The spec leaves these to the builder.

- **Modules and names.** New: `ui/window.rs`, `ui/touch.rs` and `print/margins.rs`. The panel keeps its module and names (`maintenance.rs`, `MaintenancePanel`, `PanelAction`, `open_maintenance`); only what it shows changes, and the module map says so.
- **F11 leaving fullscreen** sends `InnerSize(1280 × 720 ÷ zoom)`: egui multiplies a command's size by the zoom (1.5 on the booth), so the window comes back at 1280 × 720 pixels, as it opens windowed.
- **The window log** runs in `ui()` on the first frame whose viewport info says whether the window is fullscreen, and on each change of it; the size is `content_rect().size() × pixels_per_point()`.
- **Which presses count** (decision 2's rule, the spec's "left to the builder"): `Touches` remembers the fingers down, by device and id, and when the last one lifted; a mouse press counts only when no finger is down and 0.5 s have passed since the last lift. A finger with no news for 5 s counts as lifted when it was last heard from.
- **Keys are found on the rows as they stand after the keys before them in the same frame.** A key on a full line still flashes (the finger sees it was taken); «123», «abc», «Borrar», «Espacio» and «ü» flash like letters; «Mayús» and «´» never flash.
- **The shield** is an empty, interactable `egui::Area` on the keyboard's layer over the panel's place: such an area takes the clicks under it. While it is up the screen repaints every 50 ms, so it comes down as soon as the rule allows. A mouse that closed the keyboard drops it at once (no finger, no wait), which is safe: egui gives a click only to the widget the press began on.
- **The mirror rule is one function,** `mirrored(OnScreen, mirror_preview)`, used wherever the camera's picture is painted.
- **The hint:** `CornerHint` lives in `booth_screen.rs`. The pulse's ease-out is `1 − (1 − t)²`, close to CSS's `ease-out`. egui's strokes have square ends, so the round ends are dots of the stroke's width at the line ends. The label wraps at 316 design points (360 less its 22-point sides).
- **Margins** are a `BTreeMap<String, f32>` in memory, written whole at each change on the UI thread (a few bytes, as `ultimo-evento.toml` is). A print job takes its printer's margin when the job starts. Warnings about `impresoras.toml` go to the log only.
- **The «Configuración» panel's sizes** (decision 6 gives the widths): row heights are Crimson Pro's one-row heights in egui (44 at 40 pt, 31 at 28 pt, 24 at 22 pt, 22 at 20 pt); items are 14 apart in both columns, «Programa»'s rows 16 apart; the confirmation row puts «Empezar la reparación» in the button column and «Cancelar» (200 wide) at the start of the text column; «Cerrar» is 120 × 64 at the bottom right, 20 under the taller column. Measured: at its fullest «Impresora» is 509 tall and «Programa» 479, so the panel is 713 at 720 with no need for the 20 points the spec lets the builder move. The printer's texts other than the error stop at 4 rows.
- **The printer's state reaches the panel as `show_panel`'s own argument** (`PrinterView`), not through `MaintenancePanel::view`: it belongs to the event screen and the margins, not to the panel's jobs.
- **The unsaved-margin note** is one flag on the app: it shows while the last save failed, whichever printer is chosen.
- **The icon:** `winresource` sits under `[target.'cfg(windows)'.build-dependencies]` (build scripts run on the host, Windows in CI); `build.rs` panics when embedding fails, so CI fails instead of shipping a program without its icon. `assets/make-icon.js` renders `assets/icon.svg` with Playwright's Chromium and writes `icon.png` and an `icon.ico` of PNG entries.

---

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/ui/window.rs` (new) | The window's options, F11's commands, its log line, the tap rules, the window's icon | 1, 11 |
| `src/main.rs` | The viewport from `ui::viewport` | 1 |
| `src/ui/touch.rs` (new) | Which presses count: every finger, the mouse, Windows' own press | 2 |
| `src/ui/keyboard.rs` | Typing on press, the nearest key, the flash, the shield | 3 |
| `src/ui/mod.rs` | Touches and presses in the input; F11 and the window log; the Esc notice; the hint; the margins in the app; the panel's new actions | 1, 3, 4, 5, 8, 9 |
| `src/ui/event_screen.rs` | The keyboard and its shield; the camera view's mirror; the hint's start; «Configuración» in the start row; the printer row | 3, 4, 5, 9, 10 |
| `src/ui/booth_screen.rs` | The mirror; the question's text; the start prompt and camera line; the hint; the print job's margin | 4, 5, 8 |
| `src/config.rs`, `photobooth.example.toml` | Countdown 7 | 4 |
| `src/ui/backdrop.rs` | The confetti | 6 |
| `src/print/margins.rs` (new), `src/print/mod.rs` | `impresoras.toml`: load, clamp, step, save | 7 |
| `src/print/printer.rs`, `src/print/windows.rs` | The placement with a margin; printing with it | 8 |
| `src/ui/maintenance.rs` | The «Configuración» panel: two columns, the margin row, the printer's maintenance | 9 |
| `src/program.rs` | The notes' text | 10 |
| `build.rs` (new), `Cargo.toml`, `Cargo.lock`, `assets/icon.svg`, `assets/icon.ico`, `assets/icon.png`, `assets/make-icon.js` (new) | The icon | 11 |
| `README.md`, `CLAUDE.md`, the three older specs | Docs | 12 |

---

### Task 1: The window opens fullscreen, and taps forgive a sloppy finger

**Files:**
- Create: `src/ui/window.rs`
- Modify: `src/main.rs`, `src/ui/mod.rs`

**Interfaces:**
- Produces, in `ui::window` (`ui/mod.rs` declares `mod window;` and `pub use window::viewport;`):
  - `pub const WINDOWED_SIZE: Vec2 = vec2(1280.0, 720.0);`
  - `pub const MAX_CLICK_DIST: f32 = 14.0;` and `pub const MAX_CLICK_DURATION: f64 = 3.0;`
  - `pub fn viewport(fullscreen: bool) -> egui::ViewportBuilder`: title "PhotoBooth", `with_fullscreen(fullscreen)`, and `with_inner_size(WINDOWED_SIZE)` only when not fullscreen.
  - `pub fn fullscreen_commands(fullscreen: bool, zoom: f32) -> Vec<egui::ViewportCommand>`: `fullscreen` is the window's state now. Leaving: `[Fullscreen(false), InnerSize(WINDOWED_SIZE / zoom)]`; entering: `[Fullscreen(true)]`.
  - `pub fn window_line(size_px: Vec2, fullscreen: bool) -> String`: "Window: 1920 x 1080 pixels, fullscreen", or "…, windowed"; sizes rounded.
  - `pub fn loosen_taps(ctx: &egui::Context)`: sets `options.input_options.max_click_dist` and `max_click_duration` to the two constants.
  - `PhotoboothApp` field `logged_fullscreen: Option<bool>`.

- [ ] **Step 1: Write the failing tests** (in `window.rs`)

```rust
#[test]
fn fullscreen_opens_without_an_inner_size() {
    let full = viewport(true);
    assert_eq!((full.fullscreen, full.inner_size), (Some(true), None));
    assert_eq!(full.title.as_deref(), Some("PhotoBooth"));
    let windowed = viewport(false);
    assert_eq!(
        (windowed.fullscreen, windowed.inner_size),
        (Some(false), Some(vec2(1280.0, 720.0)))
    );
}

#[test]
fn leaving_fullscreen_asks_for_1280_by_720_pixels() {
    use egui::ViewportCommand::{Fullscreen, InnerSize};
    // On the booth the zoom is 1.5: 853.3 × 480 points are 1280 × 720 pixels.
    assert_eq!(
        fullscreen_commands(true, 1.5),
        vec![Fullscreen(false), InnerSize(vec2(1280.0 / 1.5, 720.0 / 1.5))]
    );
    assert_eq!(
        fullscreen_commands(true, 1.0),
        vec![Fullscreen(false), InnerSize(vec2(1280.0, 720.0))]
    );
    assert_eq!(fullscreen_commands(false, 1.5), vec![Fullscreen(true)]);
}

#[test]
fn the_log_says_what_the_window_is() {
    assert_eq!(
        window_line(vec2(1920.0, 1080.0), true),
        "Window: 1920 x 1080 pixels, fullscreen"
    );
    assert_eq!(
        window_line(vec2(1279.6, 720.2), false),
        "Window: 1280 x 720 pixels, windowed"
    );
}

/// Whether a button is clicked by a press at its center that slides `slide`
/// points to the right and lets go there `hold` seconds later, in a new
/// context with the program's tap rules (`loose`) or egui's own.
fn tapped(loose: bool, slide: f32, hold: f64) -> bool {
    let ctx = egui::Context::default();
    if loose {
        loosen_taps(&ctx);
    }
    let button = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
    let (from, to) = (button.center(), button.center() + vec2(slide, 0.0));
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let frames = [
        (0.0, egui::Event::PointerMoved(from)),
        (0.0, press(from, true)),
        (hold / 2.0, egui::Event::PointerMoved(to)),
        (hold, press(to, false)),
    ];
    let mut clicked = false;
    for (time, event) in frames {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))),
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            clicked |= ui.put(button, egui::Button::new("Comenzar evento")).clicked();
        })
        .drop_without_applying_deltas();
    }
    clicked
}

#[test]
fn taps_forgive_a_slide_and_a_long_hold() {
    let ctx = egui::Context::default();
    loosen_taps(&ctx);
    ctx.options(|o| {
        assert_eq!(
            (o.input_options.max_click_dist, o.input_options.max_click_duration),
            (14.0, 3.0)
        )
    });
    assert!(tapped(true, 10.0, 0.1));
    assert!(tapped(true, 0.0, 2.0));
    assert!(tapped(true, 10.0, 2.0));
    // egui's own rules would not count them.
    assert!(tapped(false, 0.0, 0.1));
    assert!(!tapped(false, 10.0, 0.1));
    assert!(!tapped(false, 0.0, 2.0));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked window::`
Expected: the build fails on `viewport`, `fullscreen_commands`, `window_line` and `loosen_taps`.

- [ ] **Step 3: Implement `window.rs` and wire it**

- `main.rs` builds `NativeOptions { renderer: Glow, viewport: ui::viewport(config.fullscreen), .. }` instead of its inline builder.
- `PhotoboothApp::new()` calls `window::loosen_taps(&cc.egui_ctx)` after the fonts and styles.
- F11 on both screens: `for command in fullscreen_commands(fullscreen, ctx.zoom_factor()) { ctx.send_viewport_cmd(command) }`.
- At the top of `ui()`: when `ctx.input(|i| i.viewport().fullscreen)` is `Some(full)` and differs from `logged_fullscreen`, log `window_line(ctx.content_rect().size() * ctx.pixels_per_point(), full)` with `log::info!` and remember `full`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Check the log under Xvfb**

Build with `cargo build --release --locked` and run `--test-pattern --windowed` for 5 seconds from an empty folder, as CLAUDE.md shows.
Expected: `app.log` has "Window: 1280 x 720 pixels, windowed" once.

- [ ] **Step 6: Commit** — "Open fullscreen without an inner size, log the window, forgive sloppy taps"

---

### Task 2: Which presses count

**Files:**
- Create: `src/ui/touch.rs`
- Modify: `src/ui/mod.rs` (`mod touch;`)

**Interfaces:**
- Produces, in `ui::touch` (dead-code markers: used from Task 3):
  - `pub const TOUCH_ECHO: Duration = Duration::from_millis(500);` and `pub const LOST_TOUCH: Duration = Duration::from_secs(5);`
  - `#[derive(Debug, Default, Clone, PartialEq)] pub struct Presses { pub at: Vec<Pos2>, pub quiet: bool }`: where this frame's presses landed, in the order their events came; `quiet`: no finger is down and none lifted in the last `TOUCH_ECHO`.
  - `#[derive(Debug, Default)] pub struct Touches { fingers: BTreeMap<(TouchDeviceId, TouchId), Instant>, last_lift: Option<Instant> }` (the ids are `Ord`, not `Hash`; the value is when the finger was last heard from).
  - `pub fn read(&mut self, events: &[egui::Event], now: Instant) -> Presses`.

- [ ] **Step 1: Write the failing tests** (in `touch.rs`)

```rust
fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch { device_id: TouchDeviceId(1), id: TouchId(id), phase, pos, force: None }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn a_touch_is_one_press_with_the_pointer_press_it_brings() {
    let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
    // egui-winit: the Touch event, then the first finger as the pointer.
    let down = touches.read(
        &[touch(1, TouchPhase::Start, p), Event::PointerMoved(p), button(p, true)],
        t0,
    );
    assert_eq!(down, Presses { at: vec![p], quiet: false });
    let up = touches.read(
        &[touch(1, TouchPhase::End, p), button(p, false), Event::PointerGone],
        t0 + ms(80),
    );
    assert_eq!(up, Presses { at: vec![], quiet: false });
}

#[test]
fn the_mouse_waits_half_a_second_after_the_last_finger() {
    let (mut touches, t0) = (Touches::default(), Instant::now());
    let (p, q) = (pos2(300.0, 500.0), pos2(600.0, 500.0));
    touches.read(&[touch(1, TouchPhase::Start, p)], t0);
    // While the finger is down.
    assert_eq!(touches.read(&[button(q, true)], t0 + ms(100)).at, vec![]);
    touches.read(&[button(q, false), touch(1, TouchPhase::End, p)], t0 + ms(200));
    // Windows' own press for the touch, 0.3 s after the lift.
    assert_eq!(touches.read(&[button(p, true)], t0 + ms(500)).at, vec![]);
    touches.read(&[button(p, false)], t0 + ms(550));
    // A real one, 0.6 s after it.
    assert_eq!(
        touches.read(&[button(q, true)], t0 + ms(800)),
        Presses { at: vec![q], quiet: true }
    );
}

#[test]
fn a_mouse_alone_presses() {
    let (mut touches, t0, p) = (Touches::default(), Instant::now(), pos2(300.0, 500.0));
    assert_eq!(touches.read(&[], t0), Presses { at: vec![], quiet: true });
    assert_eq!(
        touches.read(&[Event::PointerMoved(p), button(p, true)], t0),
        Presses { at: vec![p], quiet: true }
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
    assert_eq!(touches.read(&[touch(3, TouchPhase::Start, c)], t0 + ms(50)).at, vec![c]);
    // One finger lifting leaves the others down.
    assert!(!touches.read(&[touch(1, TouchPhase::End, a)], t0 + ms(900)).quiet);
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
    assert_eq!(touches.read(&[button(p, true)], t0 + ms(19_100)).at, vec![p]);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked touch::`
Expected: the build fails on `Touches` and `Presses`.

- [ ] **Step 3: Implement `Touches::read`**

1. First, forget every finger not heard from for `LOST_TOUCH` or more; each counts as lifted when it was last heard from (`last_lift` becomes the later of the two).
2. Then each event, in order:
   - `Touch` with `Start`: the finger is down, heard from `now`; a press at its `pos`.
   - `Touch` with `Move`: the finger is down (again, if it was forgotten), heard from `now`; no press.
   - `Touch` with `End` or `Cancel`: the finger is up, known or not; `last_lift = Some(now)`.
   - A primary `PointerButton` press: a press at its `pos` only if quiet at that point: no finger down, and `last_lift` is `None` or at least `TOUCH_ECHO` before `now`.
   - Anything else: nothing.
3. `quiet` is the same test after the last event.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Tell every finger's press from the mouse and from Windows' own press"

---

### Task 3: The keyboard types on press

**Files:**
- Modify: `src/ui/keyboard.rs`, `src/ui/event_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: Task 2's `Presses`, `Touches` (remove their dead-code markers).
- Produces:
  - In `keyboard`:
    - `pub(super) enum Shown { Open, Typed(String), Closed(Option<String>) }`: `Closed` carries the line as the keys of that frame left it, when they changed it before the keyboard closed.
    - `pub(super) fn show(&mut self, ctx: &egui::Context, screen: Rect, id: Id, line: &str, fields: &[Rect], presses: &Presses, now: Instant) -> Shown`.
    - `pub fn key_at(pos: Pos2, rects: &[Vec<Rect>; 4]) -> Option<(usize, usize)>`: the row and index of the key nearest to `pos` (distance 0 inside a key; ties go to the key that comes first), when `pos` is inside the keys' area: the smallest rectangle around every key rectangle, grown by `KEY_GAP / 2.0` (5 points) on each side; else `None`.
    - `const FLASH: Duration = Duration::from_millis(150);`; `Keyboard` gains `flashes: Vec<(Key, Instant)>`.
    - `pub fn rows_at(&self, now: Instant) -> [Vec<KeyCap>; 4]`: `rows()`, with every key flashed less than `FLASH` before `now` in `Look::On`.
    - `pub(super) fn cover_panel(ctx: &egui::Context, screen: Rect)`: an empty, interactable `egui::Area` on `panel_layer()` covering `keyboard_panel(screen)`, drawn like `show_panel`'s area.
    - `pub(super) fn keep_covering(ctx: &egui::Context, screen: Rect, presses: &Presses) -> bool`: after the keyboard closed: `false` when `presses.quiet`; otherwise `cover_panel`, `ctx.request_repaint_after(Duration::from_millis(50))` and `true`.
    - `closed_by(events: &[Event]) -> bool`: a key pressed or text typed on the real keyboard (presses no longer count here).
    - `show_panel(ctx, panel, rows)` only draws; the keys sense nothing.
  - In `ui/mod.rs`: field `touches: Touches`; `Input` gains `presses: Presses`; `fn read_input(ctx: &egui::Context, touches: &mut Touches, now: Instant) -> Input` fills it with `touches.read(&i.events, now)`.
  - In `event_screen`: `EventScreen` gains `keyboard_shield: bool`; `show_event_screen(&mut self, ui, status, presses: &Presses, now)` and `on_screen_keyboard(&mut self, ctx, screen, presses: &Presses, now)`.

- [ ] **Step 1: Write the bench and the failing tests** (in `keyboard`'s tests)

The bench replaces `frame`, `start`, `tap_at`, `tap_key` and `gap`:

```rust
/// Where the bench's text field is.
const FIELD: Rect = Rect::from_min_max(pos2(258.0, 158.0), pos2(678.0, 202.0));

/// The event screen's wiring in memory, as `on_screen_keyboard` does it: one
/// field holding `line`, the keyboard open for it, the shield after it
/// closes, and under «Listo» a button that counts its clicks. Time starts at
/// `t0` and moves only with `wait`.
struct Bench {
    ctx: egui::Context,
    line: String,
    keyboard: Option<Keyboard>,
    shield: bool,
    touches: Touches,
    t0: Instant,
    elapsed: Duration,
    /// Where «Listo» is, and the button under it.
    listo: Rect,
    under_listo: usize,
}

impl Bench {
    /// The field holds `line` and has the focus, and the keyboard shows
    /// (two empty frames: egui measures a new area on its first).
    fn new(line: &str) -> Bench { /* … */ }

    fn now(&self) -> Instant {
        self.t0 + self.elapsed
    }

    fn wait(&mut self, ms: u64) {
        self.elapsed += Duration::from_millis(ms);
    }

    /// One frame. Returns whether the field had the focus as it was drawn.
    fn frame(&mut self, events: Vec<Event>) -> bool {
        let now = self.now();
        let presses = self.touches.read(&events, now);
        let input = egui::RawInput {
            screen_rect: Some(screen()),
            time: Some(self.elapsed.as_secs_f64()),
            events,
            ..Default::default()
        };
        let mut focused = false;
        let ctx = self.ctx.clone();
        ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            if ui.put(self.listo, egui::Button::new("debajo")).clicked() {
                self.under_listo += 1;
            }
            let field = draw_field(&ctx, || {
                ui.put(FIELD, egui::TextEdit::singleline(&mut self.line).id(field_id()))
            });
            focused = field.has_focus();
            if let Some(keyboard) = &mut self.keyboard {
                match keyboard.show(&ctx, screen(), field.id, &self.line, &[FIELD], &presses, now) {
                    Shown::Open => {}
                    Shown::Typed(line) => self.line = line,
                    Shown::Closed(typed) => {
                        if let Some(line) = typed {
                            self.line = line;
                        }
                        self.keyboard = None;
                        self.shield = true;
                    }
                }
            }
            if self.keyboard.is_none() && self.shield {
                self.shield = keep_covering(&ctx, screen(), &presses);
            }
        })
        .drop_without_applying_deltas();
        focused
    }

    /// A finger touches `pos` (one frame). With `pointer` it is the only
    /// finger, so egui-winit adds `PointerMoved` and a primary press after it.
    fn touch_down(&mut self, id: u64, pos: Pos2, pointer: bool) { /* … */ }

    /// The finger moves to `pos`; with `pointer`, also `PointerMoved`.
    fn touch_move(&mut self, id: u64, pos: Pos2, pointer: bool) { /* … */ }

    /// The finger lifts at `pos`; with `pointer`, egui-winit adds the
    /// release and `PointerGone`.
    fn touch_up(&mut self, id: u64, pos: Pos2, pointer: bool) { /* … */ }

    /// The mouse moves to `pos`, presses and lets go, a frame each, at the
    /// same time. Returns whether the field had the focus in all three.
    fn click(&mut self, pos: Pos2) -> bool { /* … */ }

    /// The center of `key` as the keyboard shows it now.
    fn spot(&self, key: Key) -> Pos2 { /* … */ }
}
```

Module-level helpers `touch(id, phase, pos)` and `pointer(pos, pressed)` build the events as in Task 2's tests; `beside()` is `pos2(keyboard_panel(screen()).left() + 20.0, <the top row's center>)`: on the panel, outside the keys' area. Port the tests that used `gap()` (`taps_on_the_keyboard_keep_the_selection_for_the_next_key`, `the_field_keeps_the_focus_through_every_tap_on_the_keyboard`) to `Bench`, `click` and `beside()`, with their expectations unchanged ("P" and "Luism"). In `TwoFields`, add a `touches: Touches`, read each frame's events through it before `run_ui`, pass the presses to `show`, and match `Shown::Closed(_)`. In `the_panel_covers_its_place_and_nothing_above_it`, run the same two assertions for `cover_panel(ui.ctx(), screen())` in a second context. Replace `a_real_key_or_a_press_elsewhere_closes_the_keyboard` with:

```rust
#[test]
fn a_real_key_or_text_closes_the_keyboard() {
    let key = |pressed| Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(closed_by(&[key(true)]));
    assert!(closed_by(&[Event::Text("a".into())]));
    assert!(!closed_by(&[key(false)]));
    // Presses are the keyboard's own business now.
    assert!(!closed_by(&[pointer(pos2(900.0, 330.0), true)]));
}
```

The new tests:

```rust
#[test]
fn a_touch_types_its_key_once() {
    let mut bench = Bench::new("");
    let (q, w) = (bench.spot(Key::Char('q')), bench.spot(Key::Char('w')));
    bench.touch_down(1, q, true);
    assert_eq!(bench.line, "Q");
    bench.click(w); // the mouse while the finger is down
    assert_eq!(bench.line, "Q");
    bench.wait(80);
    bench.touch_up(1, q, true);
    bench.wait(100);
    bench.click(q); // Windows' own press and release for the touch
    assert_eq!(bench.line, "Q");
    bench.wait(600);
    bench.click(w);
    assert_eq!(bench.line, "Qw");
}

#[test]
fn listo_never_reaches_what_was_under_it() {
    let mut bench = Bench::new("Ana");
    let listo = bench.spot(Key::Done);
    bench.touch_down(1, listo, true);
    assert!(bench.keyboard.is_none(), "«Listo» closes at the touch");
    bench.wait(80);
    bench.touch_up(1, listo, true);
    bench.wait(100);
    bench.click(listo); // Windows' own press and release for the touch
    assert_eq!(bench.under_listo, 0);
    bench.wait(600);
    bench.click(listo);
    assert_eq!((bench.under_listo, bench.line.as_str()), (1, "Ana"));
}

#[test]
fn a_held_or_slid_press_types_once() {
    let mut bench = Bench::new("");
    let a = bench.spot(Key::Char('a'));
    bench.touch_down(1, a, true);
    bench.wait(2000);
    bench.touch_move(1, a, true);
    bench.touch_up(1, a, true);
    assert_eq!(bench.line, "A");
    bench.wait(600);
    let s = bench.spot(Key::Char('s'));
    bench.touch_down(2, s, true);
    bench.touch_move(2, s + vec2(20.0, 0.0), true);
    bench.touch_up(2, s + vec2(20.0, 0.0), true);
    assert_eq!(bench.line, "As");
    // The mouse, held 2 s.
    bench.wait(600);
    let d = bench.spot(Key::Char('d'));
    bench.frame(vec![Event::PointerMoved(d), pointer(d, true)]);
    bench.wait(2000);
    bench.frame(vec![pointer(d, false)]);
    assert_eq!(bench.line, "Asd");
}

#[test]
fn two_fingers_in_one_frame_type_in_order() {
    let mut bench = Bench::new("");
    let (h, o) = (bench.spot(Key::Char('h')), bench.spot(Key::Char('o')));
    bench.frame(vec![
        touch(1, TouchPhase::Start, h),
        Event::PointerMoved(h),
        pointer(h, true),
        touch(2, TouchPhase::Start, o),
    ]);
    assert_eq!(bench.line, "Ho");
}

#[test]
fn a_second_finger_types_while_the_first_is_down() {
    let mut bench = Bench::new("");
    let (a, s) = (bench.spot(Key::Char('a')), bench.spot(Key::Char('s')));
    bench.touch_down(1, a, true);
    bench.wait(100);
    bench.touch_down(2, s, false);
    assert_eq!(bench.line, "As");
}

#[test]
fn the_gaps_belong_to_the_nearest_key() {
    let rects = key_rects(keyboard_panel(screen()), &Keyboard::open_for("").rows());
    let q = rects[0][0];
    let (x, y) = (q.center().x, q.center().y);
    assert_eq!(key_at(q.center(), &rects), Some((0, 0)));
    assert_eq!(key_at(pos2(q.right() + 3.0, y), &rects), Some((0, 0)));
    assert_eq!(key_at(pos2(q.right() + 7.0, y), &rects), Some((0, 1)));
    assert_eq!(key_at(pos2(x, q.bottom() + 4.0), &rects), Some((0, 0)));
    assert_eq!(key_at(pos2(x, q.bottom() + 6.0), &rects), Some((1, 0)));
    assert_eq!(key_at(pos2(q.left() - 4.0, y), &rects), Some((0, 0)));
    assert_eq!(key_at(pos2(q.left() - 6.0, y), &rects), None);
    assert_eq!(key_at(pos2(x, q.top() - 6.0), &rects), None);
    assert_eq!(key_at(pos2(20.0, y), &rects), None);
}

#[test]
fn taps_between_keys_and_beside_them() {
    let mut bench = Bench::new("Ana");
    let q = bench.spot(Key::Char('q'));
    let w = bench.spot(Key::Char('w'));
    // Nearer «w» than «q» in the gap between them.
    bench.click(pos2(w.x - 46.0, q.y));
    assert_eq!(bench.line, "Anaw");
    bench.click(beside());
    assert_eq!(bench.line, "Anaw");
    assert!(bench.keyboard.is_some());
}

#[test]
fn a_press_on_the_field_keeps_the_keyboard_and_one_elsewhere_closes_it() {
    let mut bench = Bench::new("Ana");
    bench.click(FIELD.center());
    assert!(bench.keyboard.is_some());
    bench.touch_down(1, pos2(900.0, 330.0), true);
    assert!(bench.keyboard.is_none());
    assert_eq!(bench.line, "Ana");
}

#[test]
fn mayus_double_tap_counts_between_presses() {
    // Two presses 450 ms apart lock Mayús.
    let mut bench = Bench::new("Ana");
    let (shift, b) = (bench.spot(Key::Shift), bench.spot(Key::Char('b')));
    bench.touch_down(1, shift, true);
    bench.wait(300);
    bench.touch_up(1, shift, true);
    bench.wait(150);
    bench.touch_down(2, shift, true);
    bench.touch_up(2, shift, true);
    bench.wait(600);
    bench.click(b);
    bench.click(b);
    assert_eq!(bench.line, "AnaBB");
    // Presses 550 ms apart are two single taps, though the second came
    // 100 ms after the first lifted.
    let mut bench = Bench::new("Ana");
    bench.touch_down(1, shift, true);
    bench.wait(450);
    bench.touch_up(1, shift, true);
    bench.wait(100);
    bench.touch_down(2, shift, true);
    bench.touch_up(2, shift, true);
    bench.wait(600);
    bench.click(b);
    bench.click(b);
    assert_eq!(bench.line, "Anabb");
}

#[test]
fn keys_in_one_frame_follow_each_other() {
    // The first key fills the line, so the second finds it full.
    let full = "x".repeat(39);
    let mut bench = Bench::new(&full);
    let (a, b) = (bench.spot(Key::Char('a')), bench.spot(Key::Char('b')));
    bench.frame(vec![touch(1, TouchPhase::Start, a), touch(2, TouchPhase::Start, b)]);
    assert_eq!(bench.line, format!("{full}a"));
    // «123» turns the page, so the next key is read on the signs page.
    let mut bench = Bench::new("");
    let (signs, q) = (bench.spot(Key::Signs), bench.spot(Key::Char('q')));
    bench.frame(vec![touch(1, TouchPhase::Start, signs), touch(2, TouchPhase::Start, q)]);
    assert_eq!(bench.line, "1");
}

#[test]
fn a_pressed_key_flashes_for_150_ms() {
    let mut bench = Bench::new("Ana");
    let a = bench.spot(Key::Char('a'));
    bench.touch_down(1, a, true);
    let keyboard = bench.keyboard.clone().expect("the keyboard shows");
    let look = |after: u64| keyboard.rows_at(bench.now() + Duration::from_millis(after))[1][0].look;
    assert_eq!([look(0), look(149), look(150)], [Look::On, Look::On, Look::Plain]);
    // Mayús shows its state, never a flash.
    bench.touch_up(1, a, true);
    bench.wait(600);
    let shift = bench.spot(Key::Shift);
    bench.click(shift);
    let keyboard = bench.keyboard.clone().expect("the keyboard shows");
    assert_eq!(keyboard.rows_at(bench.now()), keyboard.rows());
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked keyboard::`
Expected: the build fails on `key_at`, `rows_at`, `keep_covering`, `Shown::Closed(_)` and `show`'s new parameter.

- [ ] **Step 3: Implement `show`, `key_at`, the flash and the shield**

`show`, for one frame:
1. When `closed_by` this frame's events: `Closed(None)`.
2. Each position in `presses.at`, in order, on the line as the keys before it left it:
   - outside the panel and every field: return `Closed(Some(line))` if a key changed the line this frame, else `Closed(None)`;
   - on a field: nothing;
   - on the panel: `key_at(pos, &key_rects(panel, &self.rows()))`. Nothing: nothing. «Listo»: return `Closed` as above. Any other key: `press(key, &line, field_selection(ctx, id, &line), now)`; when the line changes, keep it and `place_cursor`; flash the key (`flashes.push((key, now))`) unless it is «Mayús» or «´».
3. Draw the panel with `rows_at(now)`, after dropping flashes older than `FLASH`. After a key, `request_repaint()`; while a flash shows, `request_repaint_after` its end.
4. `Typed(line)` if a key changed the line, else `Open`.

`on_screen_keyboard`: as today, with `presses`. On `Closed(typed)`: apply `typed` if any (with `text_changed`), drop the keyboard and raise the shield. Then, with no keyboard and the shield up: `self.keyboard_shield = keep_covering(ctx, screen, presses)`. `read_input` takes the touches and `now`; `ui()` passes `&input.presses` to `show_event_screen`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Walk through the keyboard under Xvfb**

Run `--test-pattern --windowed` as CLAUDE.md shows. Click "Texto 1era línea" with `xdotool mousemove … click 1`: the keyboard opens. Click «q», then the gap between «w» and «e» 3 points right of «w», then «Listo». Screenshot after each.
Expected: the line reads "Qw" and the keyboard closes; nothing under «Listo» reacts.

- [ ] **Step 6: Commit** — "Type on the press of every finger, between keys too, and keep the keyboard's place covered after it closes"

---

### Task 4: Mirrored on screen, a 7-second countdown, «el menú» and a tap-only prompt

**Files:**
- Modify: `src/ui/booth_screen.rs`, `src/ui/event_screen.rs`, `src/ui/mod.rs`, `src/config.rs`, `photobooth.example.toml`

**Interfaces:**
- Produces, in `booth_screen`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum OnScreen { Live, Frozen, Photo, Print }`
  - `pub fn mirrored(what: OnScreen, mirror_preview: bool) -> bool`: `mirror_preview` for all but `Print`, which never is.
  - `pub const QUESTION_TITLE: &str = "¿Volver al menú?";` and `pub const BACK_TO_MENU: &str = "Volver al menú";`
  - `pub const RETRY_NOW: &str = "Se vuelve a intentar cada pocos segundos. Toca la pantalla para intentarlo ahora.";` (the camera message's last line)
  - `idle_prompt(shots)`: «Toca la pantalla para tomar 3 fotos»; «Toca la pantalla para tomar una foto» with one shot.
- In `ui/mod.rs`: `const ESC_TO_MENU: &str = "Presiona Esc otra vez para volver al menú";`
- `Config::default().countdown_seconds` is 7.

- [ ] **Step 1: Write the failing tests**

In `booth_screen`'s tests (and change `idle_prompt_counts_the_photos` to the new texts):

```rust
#[test]
fn the_picture_is_mirrored_wherever_the_camera_shows() {
    use OnScreen::*;
    for what in [Live, Frozen, Photo] {
        assert!(mirrored(what, true), "{what:?}");
    }
    assert!(!mirrored(Print, true));
    for what in [Live, Frozen, Photo, Print] {
        assert!(!mirrored(what, false), "{what:?}");
    }
    // A whole photo, flipped.
    assert_eq!(
        crop_uv((0, 0, 1080, 1080), 1080, 1080, true),
        Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0))
    );
}

#[test]
fn the_way_back_is_called_the_menu() {
    assert_eq!((QUESTION_TITLE, BACK_TO_MENU), ("¿Volver al menú?", "Volver al menú"));
    assert_eq!(
        RETRY_NOW,
        "Se vuelve a intentar cada pocos segundos. Toca la pantalla para intentarlo ahora."
    );
}
```

In `ui/mod.rs`'s tests: `assert_eq!(ESC_TO_MENU, "Presiona Esc otra vez para volver al menú");`. In `config`'s tests: `defaults_match_design` expects `(7, 20)`, `durations` expects 7 s, and `given_keys_override_the_defaults` reads `countdown_seconds = 5` and expects 5.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked`
Expected: the build fails on `OnScreen`, `mirrored`, the constants; then the copy and countdown assertions fail.

- [ ] **Step 3: Implement**

- `Captured` paints `self.captured` with `mirrored(OnScreen::Frozen, mirror)`, the same crop as the live view. `paint_processing` paints each photo with `crop_uv((0, 0, w, h), w, h, mirrored(OnScreen::Photo, mirror))` and the print with `mirrored(OnScreen::Print, mirror)`. The live views (booth and event screen) use `mirrored(OnScreen::Live, …)`.
- `paint_question` draws `QUESTION_TITLE` and `BACK_TO_MENU`; `booth_input` logs "Volver al menú was pressed"; the booth's Esc toast is `ESC_TO_MENU`; doc comments that quote the old texts follow.
- The camera message ends with `RETRY_NOW`.
- `countdown_seconds` defaults to 7; `photobooth.example.toml` shows `# countdown_seconds = 7`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Keep the camera's picture mirrored on screen, count down 7 seconds, call the way back the menu, ask only for a tap"

---

### Task 5: The hint when the event starts

**Files:**
- Modify: `src/ui/booth_screen.rs`, `src/ui/mod.rs`, `src/ui/event_screen.rs` (`start_event`)

**Interfaces:**
- Produces, in `booth_screen`:
  - `pub const HINT_TEXT: &str = "Mantén presionada esta esquina para regresar al menú";`
  - `pub fn hint_fade(elapsed: f32) -> Option<f32>`: the opacity `elapsed` seconds after «Comenzar evento»: in over 0.4 s, 1.0 until 5.0 s, out by 5.6 s, then `None`.
  - `#[derive(Debug, Default)] pub struct CornerHint { since: Option<Instant> }` with `pub fn start(&mut self, now: Instant)`, `pub fn end(&mut self)`, `pub fn since(&self) -> Option<Instant>` and `pub fn update(&mut self, now: Instant, corner_pressed: bool, session_started: bool, question_open: bool) -> Option<f32>`: any of the three ends it at once; past the fade it ends; else the opacity.
  - `pub fn hint_pulse(elapsed: f32) -> (f32, f32)`: the pulsing ring's radius in design points and its stroke's opacity: with `t = (elapsed % 1.4) / 1.4` and `e = 1 − (1 − t)²`, radius `48 × (0.85 + 0.45 e)`, opacity `0.9 × (1 − e)`.
  - `pub struct HintLayout { pub scale: f32, pub ring_center: Pos2, pub ring_radius: f32, pub arrow: [Pos2; 4], pub head: [Pos2; 3], pub label: Rect }`
  - `pub fn hint_layout(screen: Rect, text_height: f32) -> HintLayout`: with `TR = screen.right_top()` and `s = design_scale(screen)`, the spec's points (decision 9) as `TR + vec2(x, y) * s`; `label` is the box: right edge `27 s` from the screen's right, top `200 s`, width `360 s`, height `(16 + 18) s + text_height`.
- `PhotoboothApp` field `hint: CornerHint`.

- [ ] **Step 1: Write the failing tests** (in `booth_screen`'s tests)

```rust
#[test]
fn the_hint_fades_in_stays_and_fades_out() {
    let fade = |t: f32| hint_fade(t).map(|a| (a * 1000.0).round() / 1000.0);
    assert_eq!(
        [0.0, 0.2, 0.4, 5.0, 5.3].map(fade),
        [Some(0.0), Some(0.5), Some(1.0), Some(1.0), Some(0.5)]
    );
    assert_eq!((fade(5.6), fade(9.0)), (None, None));
}

#[test]
fn the_hint_ends_at_once() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    for (corner, session, question) in [(true, false, false), (false, true, false), (false, false, true)] {
        let mut hint = CornerHint::default();
        hint.start(t0);
        assert_eq!(hint.update(at(1000), false, false, false), Some(1.0));
        assert_eq!(hint.update(at(1100), corner, session, question), None);
        assert_eq!(hint.update(at(1200), false, false, false), None);
    }
    let mut hint = CornerHint::default();
    hint.start(t0);
    assert_eq!(hint.update(at(5600), false, false, false), None);
    assert_eq!(hint.since(), None);
    // The next «Comenzar evento» shows it again; leaving the booth screen ends it.
    hint.start(at(9000));
    assert!(hint.update(at(9200), false, false, false).is_some());
    hint.end();
    assert_eq!(hint.since(), None);
}

#[test]
fn a_tap_the_entry_guard_ignores_keeps_the_hint() {
    let t0 = Instant::now();
    let mut hint = CornerHint::default();
    hint.start(t0);
    let half = t0 + Duration::from_millis(500);
    assert!(!booth_accepts_press(t0, half));
    assert_eq!(hint.update(half, false, false, false), Some(1.0));
}

#[test]
fn the_ring_pulses_every_1_4_seconds() {
    let close = |(r, a): (f32, f32), (er, ea): (f32, f32)| (r - er).abs() < 1e-3 && (a - ea).abs() < 1e-3;
    assert!(close(hint_pulse(0.0), (40.8, 0.9)));
    assert!(close(hint_pulse(0.7), (57.0, 0.225)));
    assert!(close(hint_pulse(1.4), (40.8, 0.9)));
    assert!(close(hint_pulse(2.1), (57.0, 0.225)));
}

#[test]
fn the_hint_sits_at_the_top_right_corner() {
    let l = hint_layout(rect(0.0, 0.0, 1280.0, 720.0), 99.0);
    assert_eq!((l.ring_center, l.ring_radius), (pos2(1220.0, 60.0), 38.0));
    assert_eq!(
        l.arrow,
        [pos2(1060.0, 196.0), pos2(1080.0, 140.0), pos2(1128.0, 108.0), pos2(1184.0, 96.0)]
    );
    assert_eq!(l.head, [pos2(1163.0, 89.0), pos2(1184.0, 96.0), pos2(1168.0, 111.0)]);
    assert_eq!(l.label, rect(893.0, 200.0, 360.0, 133.0));
    let l = hint_layout(rect(0.0, 0.0, 1920.0, 1080.0), 148.5);
    assert_eq!((l.ring_center, l.ring_radius), (pos2(1830.0, 90.0), 57.0));
    assert_eq!(l.label, rect(1339.5, 300.0, 540.0, 199.5));
    // Screens of other shapes: the hint follows the real corner.
    assert_eq!(hint_layout(rect(0.0, 0.0, 1280.0, 1024.0), 99.0).ring_center, pos2(1220.0, 60.0));
    assert_eq!(hint_layout(rect(0.0, 0.0, 1600.0, 720.0), 99.0).ring_center, pos2(1540.0, 60.0));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked booth_screen::`
Expected: the build fails on `hint_fade`, `CornerHint`, `hint_pulse` and `hint_layout`.

- [ ] **Step 3: Implement the hint and `paint_hint`**

`paint_booth` paints the hint while `self.hint.since()` is set and `hint_fade(now − since)` is `Some(fade)`, after the toast and the banners and before the hold's ring and the question. Every color is multiplied by `fade`; sizes are design points × `s`:
- the static ring: radius 38, stroke 4 `#C7A34F`, filled `#C7A34F` at 18 %;
- the pulsing ring: `hint_pulse` radius, stroke 4 `#E8CD86` at the pulse's opacity;
- the arrow: an `epaint::CubicBezierShape` through `arrow`, stroke 5 `#E8CD86`, no fill, and the head as a line through `head`; round ends as dots of radius 2.5 at `arrow[0]`, `head[0]` and `head[2]`;
- the label: the box filled `#1D1316` at 94 %, border 2 `#C7A34F`, corner 14, shadow offset (0, 12), blur 34, black at 60 %; `HINT_TEXT` in Crimson Pro 30 pt ivory `#F7EEDC`, centered, wrapped at `316 s`, its top 16 below the box's.

Wiring:
- `start_event` calls `self.hint.start(now)`; `leave_booth` calls `self.hint.end()`.
- In `ui()`'s booth branch, after `booth_input` and the trigger: `self.hint.update(now, input.press.is_some_and(|p| corner_spot(screen).contains(p)), <whether self.booth.press(now) returned true this frame>, self.question.is_some())`.
- The screen repaints while `self.hint.since()` is set.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Look at it under Xvfb**

The CLAUDE.md walk up to `booth.png` (2 s after Enter), then one more screenshot 5 s later.
Expected: `booth.png` shows the ring at the top right corner, the arrow from the label toward it and the label in three rows; the later one shows none of it.

- [ ] **Step 6: Commit** — "Show where to hold to go back to the menu when the event starts"

---

### Task 6: More confetti

**Files:**
- Modify: `src/ui/backdrop.rs`

**Interfaces:**
- Produces: `CONFETTI_COLORS: [Color32; 9]`: today's five, then `#EF5A5A`, `#F4D03F`, `#B39DF0` and `#8FD3F5`. `const CONFETTI_PIECES: f32 = 210.0;`, `const CONFETTI_SPEED: f32 = 1.4;`, `const CANNON_PIECES: usize = 90;`. The doc comments name `FondoConfetiMas.dc.html` at its defaults.

- [ ] **Step 1: Write the failing tests**

Change `confetti_keeps_the_same_amount` to 210, 473 and 210, and the cannon tests' 90 to 180. Add:

```rust
#[test]
fn confetti_comes_in_nine_colors() {
    let mut confetti = Confetti::new(7);
    confetti.step(0.0, vec2(1920.0, 1080.0), false);
    for color in CONFETTI_COLORS {
        assert!(confetti.pieces.iter().any(|p| p.color == color), "{color:?}");
    }
    for hex in [[0xEF, 0x5A, 0x5A], [0xF4, 0xD0, 0x3F], [0xB3, 0x9D, 0xF0], [0x8F, 0xD3, 0xF5]] {
        assert!(CONFETTI_COLORS.contains(&Color32::from_rgb(hex[0], hex[1], hex[2])));
    }
}

#[test]
fn falling_pieces_move_at_the_mockups_speed() {
    let (mut confetti, size) = (Confetti::new(7), vec2(1280.0, 720.0));
    confetti.step(0.0, size, false);
    let before: Vec<_> = confetti
        .pieces
        .iter()
        .map(|p| (p.y, p.fall, p.angle, p.spin, p.flip, p.flip_speed))
        .collect();
    confetti.step(0.1, size, false);
    for (p, &(y, fall, angle, spin, flip, flip_speed)) in confetti.pieces.iter().zip(&before) {
        assert!((p.y - (y + fall * 1.4 * 0.1)).abs() < 1e-3);
        assert!((p.angle - (angle + spin * 1.4 * 0.1)).abs() < 1e-3);
        assert!((p.flip - (flip + flip_speed * 1.4 * 0.1)).abs() < 1e-3);
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked backdrop::`
Expected: the amounts, the cannons, the colors and the speed fail.

- [ ] **Step 3: Implement** the script's `step`: the clock moves by `dt × CONFETTI_SPEED`; a falling piece's fall and sway move by `× CONFETTI_SPEED`; every piece's spin and flip by `× CONFETTI_SPEED`; a cannon piece's flight (gravity, drag) is unchanged and it starts falling when `vy > fall`, unscaled. Falling pieces: `round(CONFETTI_PIECES × w × h / 921 600)`; `CANNON_PIECES` from each cannon per burst, at the same times.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Three times the confetti, in nine colors and livelier"

---

### Task 7: The margins file

**Files:**
- Create: `src/print/margins.rs`
- Modify: `src/print/mod.rs` (`pub mod margins;`)

**Interfaces:**
- Produces, in `print::margins` (dead-code markers: `MARGINS_FILE`, `load` and `get` are used from Task 8; `step`, `save` and `MAX_MARGIN_MM` from Task 9):
  - `pub const MARGINS_FILE: &str = "impresoras.toml";`, `pub const MAX_MARGIN_MM: f32 = 5.0;`, `pub const MARGIN_STEP_MM: f32 = 0.5;`
  - `pub fn tidy_margin(value: f64) -> Option<f32>`: `None` for NaN; else clamped to 0–5 and rounded to the nearest half millimeter.
  - `#[derive(Debug, Clone, Default, PartialEq)] pub struct Margins { mm: BTreeMap<String, f32> }`, the names exactly as Windows lists them:
    - `pub fn get(&self, printer: &str) -> f32`: 0.0 for a printer never adjusted.
    - `pub fn step(&mut self, printer: &str, steps: i32) -> f32`: moves it by `steps × 0.5` through `tidy_margin`, keeps it and returns it.
    - `pub fn from_toml(text: &str) -> Result<(Margins, Vec<String>), String>`: `Err` with the parser's message when the text is not TOML; warnings for each skipped value and for a `margins_mm` that is not a table. Integers count as numbers.
    - `pub fn to_toml(&self) -> String`: one `[margins_mm]` table with every printer, names quoted as TOML keys.
    - `pub fn load(path: &Path) -> (Margins, Vec<String>)`: missing: no margins and no warning; unreadable or not TOML: no margins and a warning naming the file and why.
    - `pub fn save(&self, path: &Path) -> anyhow::Result<()>`: writes `<path>.tmp` and renames it over `path`, as `LastEvent::save` does, with the file in the error's context.

Warnings are English log lines, such as `impresoras.toml: the margin of "g" is not a number; skipped`.

- [ ] **Step 1: Write the failing tests** (in `margins.rs`)

```rust
#[test]
fn a_printer_never_adjusted_has_no_margin() {
    assert_eq!(Margins::default().get("Canon G1010 series"), 0.0);
}

#[test]
fn steps_are_half_millimeters_from_0_to_5() {
    let mut m = Margins::default();
    assert_eq!([1, 1, -1, -3, 20, 1].map(|steps| m.step("Canon", steps)), [0.5, 1.0, 0.5, 0.0, 5.0, 5.0]);
    assert_eq!((m.get("Canon"), m.get("Epson")), (5.0, 0.0));
}

#[test]
fn the_file_reads_as_the_design_shows() {
    let (m, warnings) = Margins::from_toml("[margins_mm]\n\"Canon G1010 series\" = 1.0\n").unwrap();
    assert_eq!((m.get("Canon G1010 series"), warnings.len()), (1.0, 0));
    let text = m.to_toml();
    assert!(text.contains("[margins_mm]") && text.contains("\"Canon G1010 series\" = 1.0"), "{text}");
}

#[test]
fn printer_names_round_trip_whatever_their_characters() {
    let names = [
        "Canon G1010 series",
        "Impresora de María (copia 1)",
        "HP \"Sala\" [2]",
        "EPSON L8050 Series.Fotos",
        "a=b # c",
    ];
    let mut m = Margins::default();
    for (steps, name) in (1..).zip(names) {
        m.step(name, steps);
    }
    assert_eq!(Margins::from_toml(&m.to_toml()).unwrap(), (m, vec![]));
}

#[test]
fn odd_values_are_clamped_rounded_or_skipped() {
    let text = "[margins_mm]\na = 1\nb = -2.0\nc = 7.3\nd = 1.26\ne = inf\nf = nan\ng = \"2\"\nh = true\n";
    let (m, warnings) = Margins::from_toml(text).unwrap();
    let mut expected = Margins::default();
    for (name, steps) in [("a", 2), ("b", 0), ("c", 10), ("d", 3), ("e", 10)] {
        expected.step(name, steps);
    }
    assert_eq!(m, expected);
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    for name in ["\"f\"", "\"g\"", "\"h\""] {
        assert!(warnings.iter().any(|w| w.contains(name)), "{warnings:?}");
    }
    let (m, warnings) = Margins::from_toml("margins_mm = 3\n").unwrap();
    assert_eq!((m, warnings.len()), (Margins::default(), 1));
}

#[test]
fn a_missing_file_gives_no_margins_and_no_warning() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Margins::load(&dir.path().join(MARGINS_FILE)), (Margins::default(), vec![]));
}

#[test]
fn an_invalid_or_unreadable_file_gives_no_margins_and_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(MARGINS_FILE);
    std::fs::write(&path, "[margins_mm\n").unwrap();
    let (m, warnings) = Margins::load(&path);
    assert_eq!((m, warnings.len()), (Margins::default(), 1));
    assert!(warnings[0].contains(MARGINS_FILE), "{warnings:?}");
    let folder = dir.path().join("carpeta");
    std::fs::create_dir(&folder).unwrap();
    let (m, warnings) = Margins::load(&folder);
    assert_eq!((m, warnings.len()), (Margins::default(), 1));
}

#[test]
fn a_save_writes_every_margin_through_a_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(MARGINS_FILE);
    let mut m = Margins::default();
    m.step("Canon G1010 series", 2);
    m.save(&path).unwrap();
    m.step("EPSON L8050 Series", 1);
    m.save(&path).unwrap();
    assert_eq!(Margins::load(&path), (m, vec![]));
    assert!(!dir.path().join("impresoras.toml.tmp").exists());
}

#[test]
fn a_save_that_fails_says_so_and_keeps_the_margin() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Margins::default();
    m.step("Canon G1010 series", 2);
    let error = m.save(&dir.path().join("no-existe").join(MARGINS_FILE)).unwrap_err();
    assert!(format!("{error:#}").contains(MARGINS_FILE), "{error:#}");
    assert_eq!(m.get("Canon G1010 series"), 1.0);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked margins::`
Expected: the build fails on `Margins`.

- [ ] **Step 3: Implement** with the `toml` crate already in use: `toml::Table`, `toml::Value::{Float, Integer}`, `toml::to_string`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "Keep a margin per printer in impresoras.toml"

---

### Task 8: Printing with the margin

**Files:**
- Modify: `src/print/printer.rs`, `src/print/windows.rs`, `src/ui/booth_screen.rs` (the print job), `src/ui/mod.rs`

**Interfaces:**
- Consumes: Task 7's `Margins`, `MARGINS_FILE`.
- Produces, in `print::printer` (both `#[cfg_attr(not(windows), allow(dead_code))]`):
  - `pub fn margin_pixels(mm: f32, dpi: i32) -> i32`: `round(mm × dpi / 25.4)`; 0 when `dpi ≤ 0`.
  - `pub fn place_with_margin(image: (u32, u32), area: (i32, i32), margin: (i32, i32)) -> Option<Placement>`: `place_on_page` on the area less `margin.0` on the left and right and `margin.1` on the top and bottom, its offsets moved by the margin; `None` when that leaves less than half the area's width or height.
  - `send_print(target: &PrintTarget, file: &Path, image: &RgbImage, margin_mm: f32)`, and the same `margin_mm: f32` last on `print_directly`, `windows::print_image` and `Document::print_page`.
- `PhotoboothApp` field `margins: Margins`.

- [ ] **Step 1: Write the failing tests** (in `printer`'s tests)

```rust
#[test]
fn no_margin_places_as_before() {
    for (image, area) in [
        ((1200, 1800), (1200, 1800)),
        ((1200, 1800), (4760, 7200)),
        ((1800, 1200), (1200, 1800)),
        ((1200, 1800), (7200, 4760)),
    ] {
        assert_eq!(place_with_margin(image, area, (0, 0)), Some(place_on_page(image, area)));
    }
}

#[test]
fn a_margin_shrinks_and_centers() {
    let placed = |x, y, width, height| Some(Placement { rotate: false, x, y, width, height });
    // 1 mm at 300 dpi.
    assert_eq!(margin_pixels(1.0, 300), 12);
    assert_eq!(place_with_margin((1200, 1800), (1200, 1800), (12, 12)), placed(12, 18, 1176, 1764));
    // 1 mm at 600 dpi.
    assert_eq!(margin_pixels(1.0, 600), 24);
    assert_eq!(place_with_margin((1200, 1800), (2400, 3600), (24, 24)), placed(24, 36, 2352, 3528));
}

#[test]
fn a_margin_that_leaves_less_than_half_is_ignored() {
    assert_eq!(place_with_margin((1200, 1800), (100, 150), (26, 0)), None);
    assert!(place_with_margin((1200, 1800), (100, 150), (25, 0)).is_some());
    assert_eq!(place_with_margin((1200, 1800), (100, 150), (0, 38)), None);
}

#[test]
fn margin_pixels_handle_odd_resolutions() {
    assert_eq!(
        [(1.0, 0), (1.0, -5), (0.0, 600), (5.0, 300), (1.0, 360)].map(|(mm, dpi)| margin_pixels(mm, dpi)),
        [0, 0, 0, 59, 14]
    );
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked printer::`
Expected: the build fails on `margin_pixels` and `place_with_margin`.

- [ ] **Step 3: Implement**

- The two functions in `printer.rs`; `margin_mm` through `send_print` and `print_directly` (the non-Windows one ignores it).
- `windows.rs`, in `print_page`: the margin is `(margin_pixels(margin_mm, caps(LOGPIXELSX)), margin_pixels(margin_mm, caps(LOGPIXELSY)))`; `place_with_margin`, or `place_on_page` with `log::warn!` naming the margin when it leaves too little. The printer's log line also names the margin in millimeters and in pixels.
- `new()` loads `Margins::load(Path::new(MARGINS_FILE))` into `self.margins` and logs each warning with `log::warn!`.
- The booth's print job takes `margin = self.margins.get(name)` for `PrintTarget::Printer(name)` and 0.0 otherwise, when it starts, and passes it to `send_print`.

- [ ] **Step 4: Run the tests and the Windows type-check**

Run: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, then the Windows type-check from CLAUDE.md (Gotchas) with the new `printer.rs` and `windows.rs`.
Expected: all pass, no warnings, and `cargo check --target x86_64-pc-windows-msvc --all-targets` is clean.

- [ ] **Step 5: Commit, push, wait** — "Print inside the printer's margin". Push and wait for "Lint and test (windows-latest)" and the Windows release build to pass.

---

### Task 9: The «Configuración» panel

**Files:**
- Modify: `src/ui/maintenance.rs`, `src/ui/mod.rs`, `src/ui/event_screen.rs` (`printer_view` and `step_margin`; `QUICK_CLEANING_TIP` moves to `maintenance`; `open_printer_maintenance` becomes `pub(super)`)

**Interfaces:**
- Consumes: Task 7's `Margins`, `MAX_MARGIN_MM`, `MARGINS_FILE` (remove the last markers); `print_target` and `PrintTarget`.
- Produces, in `maintenance`:
  - Sizes: `PANEL_WIDTH = 1232.0`, `PADDING_X = 36.0`, `PADDING_Y = 28.0`, `GAP = 20.0` (title to columns, columns to «Cerrar»), `COLUMN_GAP = 40.0`, `PRINTER_WIDTH = 360.0`, `PROGRAM_WIDTH = 760.0`, `BUTTON_WIDTH = 260.0`, `TEXT_GAP = 20.0`, `TEXT_WIDTH = 480.0`, `ITEM_GAP = 14.0`, `ROW_GAP = 16.0`, `BUTTON_HEIGHT = 64.0`, `TITLE_HEIGHT = 44.0`, `HEADING_HEIGHT = 31.0`, `NAME_HEIGHT = 24.0`, `VERSION_HEIGHT = 22.0`, `MARGIN_LABEL_WIDTH = 70.0`, `MARGIN_VALUE_WIDTH = 104.0`, `MARGIN_GAP = 10.0`, `SHORT_BUTTON_WIDTH = 200.0`, `CLOSE_WIDTH = 120.0`, `TEXT_ROWS = 4`, `CHECK_ROWS = 5`, `ERROR_ROWS = 5`.
  - Texts, verbatim: `MARGIN_NOTE` «Si la impresora corta las orillas de la foto, súbelo de medio en medio milímetro.»; `MARGIN_UNSAVED` «No se pudo guardar el margen; se usará hasta cerrar el programa.»; `NO_PRINTER_MARGIN` «No hay una impresora elegida. Elige una en la pantalla del evento para ajustar su margen.»; `COMMAND_MARGIN` «Se imprime con el comando de impresión de photobooth.toml, así que el margen no aplica.»; `QUICK_CLEANING_TIP` (moved, unchanged). On screen also: the title «Configuración», the headings «Impresora» and «Programa», «Margen», «−» (U+2212) and «+», «Mantenimiento de la impresora», «Cerrar».
  - `pub fn text_galley(painter: &egui::Painter, lines: &[(String, Tone)], width: f32, max_rows: usize) -> Arc<Galley>` (20 pt, then «…»).
  - `pub fn name_galley(painter: &egui::Painter, name: &str) -> Arc<Galley>`: 22 pt ivory, `PRINTER_WIDTH` wide, one row, then «…» (`max_rows = 1` with `break_anywhere`, as egui advises for one row).
  - `pub fn margin_text(mm: f32) -> String`: "0.0 mm" … "5.0 mm".
  - `#[derive(Debug, Clone, PartialEq)] pub enum MarginView { Printer { name: String, mm: f32, unsaved: bool }, NoPrinter, Command }`, `pub fn margin_view(target: &PrintTarget, margins: &Margins, unsaved: bool) -> MarginView` and `pub fn note(&self) -> (&'static str, Tone)`: `MARGIN_NOTE`, or `MARGIN_UNSAVED` as a problem while unsaved; `NO_PRINTER_MARGIN`; `COMMAND_MARGIN`.
  - `pub fn margin_buttons(mm: f32) -> (bool, bool)`: whether «−» and «+» are enabled.
  - `pub struct PrinterView { pub margin: MarginView, pub maintenance: bool, pub maintenance_error: Option<String> }`
  - `pub struct PrinterParts { pub chosen: bool, pub text: f32, pub maintenance: Option<MaintenanceParts> }` and `pub struct MaintenanceParts { pub error: Option<f32>, pub tip: f32 }`: whether the name and margin rows show, and the measured heights.
  - `pub struct PrinterLayout { pub heading: Rect, pub name: Option<Rect>, pub margin_label: Option<Rect>, pub margin_down: Option<Rect>, pub margin_value: Option<Rect>, pub margin_up: Option<Rect>, pub text: Rect, pub maintenance: Option<Rect>, pub error: Option<Rect>, pub tip: Option<Rect> }`
  - `PanelParts` gains `printer: PrinterParts`; `PanelLayout` gains `printer: PrinterLayout` and `program_heading: Rect`.
  - `PanelAction` gains `MarginDown`, `MarginUp` and `PrinterMaintenance`.
  - `pub(super) fn show_panel(ctx: &egui::Context, screen: Rect, view: &PanelView, printer: &PrinterView) -> Option<PanelAction>`.
- In `ui/mod.rs`: field `margin_unsaved: bool`.
- In `event_screen.rs`'s `impl PhotoboothApp`, which can read the event screen's chosen printer (a private field of `EventScreen`): `pub(super) fn printer_view(&self) -> PrinterView` and `pub(super) fn step_margin(&mut self, steps: i32)`.

The layout, in points from the panel's top-left corner (the panel is `PANEL_WIDTH` wide and centered on the screen):
- The title at (36, 28), 1160 × 44. The columns start at y 92.
- «Impresora» at x 36, 360 wide, items 14 apart: the heading (31); with `chosen`, the name (24) and the margin row (64): «Margen» at x 36 (70 wide), «−» at x 116 (64 × 64), the value at x 190 (104 wide), «+» at x 304 (64 × 64); the text; with `maintenance`, the button (360 × 64), the error if any, the tip.
- «Programa» at x 436: the heading (31); the version (22), 14 under it, if any; then the rows, 14 under the heading or the version and 16 apart: each as tall as its text or 64, the 260-wide button at x 436 and the 480-wide text at x 716, both centered on the row; the confirmation row: «Empezar la reparación» (260 × 64) at x 436 and «Cancelar» (200 × 64) at x 716.
- «Cerrar» (120 × 64) at x 1076, 20 under the taller column. The panel is `204 +` the taller column tall.

- [ ] **Step 1: Write the failing tests** (in `maintenance`'s tests; replace `a_long_text_stops_at_four_rows` and `the_fullest_panel_fits_and_nothing_overlaps`)

```rust
/// The panel at its fullest (spec decision 6), with the texts measured.
fn fullest(painter: &Painter) -> PanelParts {
    let long = [("palabra ".repeat(200), Tone::Problem)];
    let height = |lines: &[(String, Tone)], width, rows| text_galley(painter, lines, width, rows).size().y;
    PanelParts {
        version: true,
        check_text: height(&long, TEXT_WIDTH, CHECK_ROWS),
        reinstall_text: Some(height(&long, TEXT_WIDTH, TEXT_ROWS)),
        repair_text: Some(height(&long, TEXT_WIDTH, TEXT_ROWS)),
        confirm: true,
        printer: PrinterParts {
            chosen: true,
            text: height(&[(MARGIN_UNSAVED.into(), Tone::Problem)], PRINTER_WIDTH, TEXT_ROWS),
            maintenance: Some(MaintenanceParts {
                error: Some(height(&long, PRINTER_WIDTH, ERROR_ROWS)),
                tip: height(&[(QUICK_CLEANING_TIP.into(), Tone::Note)], PRINTER_WIDTH, TEXT_ROWS),
            }),
        },
    }
}

#[test]
fn texts_stop_at_their_rows() {
    let p = painter(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
    let long = [("palabra ".repeat(200), Tone::Note)];
    for (width, rows) in [(TEXT_WIDTH, TEXT_ROWS), (TEXT_WIDTH, CHECK_ROWS), (PRINTER_WIDTH, ERROR_ROWS)] {
        let galley = text_galley(&p, &long, width, rows);
        assert!(galley.elided && galley.rows.len() == rows && galley.size().x <= width);
    }
    assert_eq!((TEXT_ROWS, CHECK_ROWS, ERROR_ROWS), (4, 5, 5));
}

#[test]
fn the_fullest_panel_fits_and_nothing_overlaps() {
    for size in [vec2(1280.0, 720.0), vec2(1280.0, 960.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let l = panel_layout(screen, &fullest(&painter(screen)));
        assert!(screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH, "{size:?}: {:?}", l.panel);
        assert!((l.panel.center() - screen.center()).length() < 1.0);
        let p = &l.printer;
        let buttons = [p.margin_down, p.margin_up, p.maintenance, Some(l.check), l.reinstall, l.repair, l.start_repair, l.cancel_repair, Some(l.close)]
            .map(Option::unwrap);
        assert!(buttons.iter().all(|button| button.height() >= 64.0));
        let printer = [p.heading, p.name.unwrap(), p.margin_label.unwrap(), p.margin_down.unwrap(), p.margin_value.unwrap(), p.margin_up.unwrap(), p.text, p.maintenance.unwrap(), p.error.unwrap(), p.tip.unwrap()];
        let program = [l.program_heading, l.version.unwrap(), l.check, l.check_text, l.reinstall.unwrap(), l.reinstall_text.unwrap(), l.repair.unwrap(), l.repair_text.unwrap(), l.start_repair.unwrap(), l.cancel_repair.unwrap()];
        let right = printer.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
        let left = program.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
        assert!(left - right >= 40.0, "the columns are {} apart", left - right);
        let all: Vec<Rect> = [l.title, l.close].into_iter().chain(printer).chain(program).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(l.panel.contains_rect(*a), "{a:?}");
            for b in &all[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} and {b:?}");
            }
        }
    }
}

#[test]
fn the_columns_sit_where_the_mockup_puts_them() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
    let l = panel_layout(screen, &fullest(&painter(screen)));
    // «Impresora» is the taller column: 509, and 204 around it.
    assert_eq!(l.panel, Rect::from_min_size(pos2(24.0, 3.5), vec2(1232.0, 713.0)));
    let p = &l.printer;
    assert_eq!(p.heading, Rect::from_min_size(pos2(60.0, 95.5), vec2(360.0, 31.0)));
    assert_eq!([p.margin_label, p.margin_down, p.margin_value, p.margin_up].map(|r| r.unwrap().left()), [60.0, 140.0, 214.0, 328.0]);
    assert_eq!([p.margin_down, p.margin_up].map(|r| r.unwrap().size()), [vec2(64.0, 64.0); 2]);
    assert_eq!(p.maintenance.unwrap().size(), vec2(360.0, 64.0));
    assert_eq!((l.program_heading.left(), l.check.left(), l.check.width()), (460.0, 460.0, 260.0));
    assert_eq!((l.check_text.left(), l.check_text.width()), (740.0, 480.0));
    let (start, cancel) = (l.start_repair.unwrap(), l.cancel_repair.unwrap());
    assert_eq!((start.left(), cancel.left(), cancel.width()), (460.0, 740.0, 200.0));
    assert_eq!(l.close, Rect::from_min_size(pos2(1100.0, 624.5), vec2(120.0, 64.0)));
}

#[test]
fn every_check_result_shows_whole_with_the_longest_date() {
    let p = painter(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
    let reason = "Acceso denegado. (os error 5)";
    let states = || {
        [
            FileState::Intact { version: "2026-09-30 abcdef0".into() },
            FileState::Damaged,
            FileState::NotSealed,
            FileState::Missing,
            FileState::Unreadable(reason.into()),
        ]
    };
    let mut count = 0;
    for running in states() {
        for other in states() {
            for same_build in [false, true] {
                for backup_made in [None, Some(Ok(())), Some(Err(reason.to_string()))] {
                    for (as_backup, windows) in [(false, false), (false, true), (true, false), (true, true)] {
                        let checked = Checked { running: running.clone(), other: other.clone(), same_build, backup_made: backup_made.clone() };
                        let lines = check_message(&checked, as_backup, windows).lines;
                        assert!(!text_galley(&p, &lines, TEXT_WIDTH, CHECK_ROWS).elided, "{lines:?}");
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 600);
}

#[test]
fn a_long_printer_name_stays_on_one_row() {
    let p = painter(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
    let long = name_galley(&p, &"Impresora de la sala de eventos ".repeat(4));
    assert!(long.elided && long.rows.len() == 1 && long.size().x <= PRINTER_WIDTH);
    assert!(!name_galley(&p, "Canon G1010 series").elided);
}

#[test]
fn the_printer_column_says_what_the_margin_does() {
    let mut margins = Margins::default();
    margins.step("Canon G1010 series", 2);
    let canon = PrintTarget::Printer("Canon G1010 series".into());
    assert_eq!(
        margin_view(&canon, &margins, false),
        MarginView::Printer { name: "Canon G1010 series".into(), mm: 1.0, unsaved: false }
    );
    assert_eq!(margin_view(&canon, &margins, false).note(), (MARGIN_NOTE, Tone::Note));
    assert_eq!(margin_view(&canon, &margins, true).note(), (MARGIN_UNSAVED, Tone::Problem));
    assert_eq!(margin_view(&PrintTarget::Nowhere, &margins, true).note(), (NO_PRINTER_MARGIN, Tone::Note));
    let command = PrintTarget::Command(vec!["lp".into(), "{file}".into()]);
    assert_eq!(margin_view(&command, &margins, false).note(), (COMMAND_MARGIN, Tone::Note));
    assert_eq!(MARGIN_NOTE, "Si la impresora corta las orillas de la foto, súbelo de medio en medio milímetro.");
    assert_eq!(MARGIN_UNSAVED, "No se pudo guardar el margen; se usará hasta cerrar el programa.");
    assert_eq!(NO_PRINTER_MARGIN, "No hay una impresora elegida. Elige una en la pantalla del evento para ajustar su margen.");
    assert_eq!(COMMAND_MARGIN, "Se imprime con el comando de impresión de photobooth.toml, así que el margen no aplica.");
}

#[test]
fn the_margin_buttons_stop_at_the_ends() {
    assert_eq!([0.0, 0.5, 4.5, 5.0].map(margin_buttons), [(false, true), (true, true), (true, true), (true, false)]);
    assert_eq!([0.0, 1.5, 5.0].map(margin_text), ["0.0 mm", "1.5 mm", "5.0 mm"]);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked maintenance::`
Expected: the build fails on the new names.

- [ ] **Step 3: Implement the layout, the views and the drawing**

- `panel_layout` as above; `show_panel` measures every text with `text_galley` (the check's with `CHECK_ROWS`, the other program texts with `TEXT_ROWS`, the printer's text with `TEXT_ROWS`, its error with `ERROR_ROWS`, the tip with `TEXT_ROWS`, all of the printer's at `PRINTER_WIDTH`) and the name with `name_galley`.
- Drawing: the title «Configuración» 40 pt ivory; the headings 28 pt `#E8CD86`; «Margen» 22 pt ivory; «−» and «+» with `outline_button_enabled` at 34 pt, enabled per `margin_buttons`; the value 26 pt ivory, centered; the printer's text in its tone; «Mantenimiento de la impresora» with `outline_button_enabled` at 22 pt; the error in the problem color; the tip in the note color; «Programa»'s rows as today, at their new places; «Cerrar» as today, 120 wide. The widgets are made in this order: «−», «+», «Mantenimiento de la impresora», then «Programa»'s buttons, then «Cerrar», so Tab follows it.
- `printer_view` is `PrinterView { margin: margin_view(&print_target(&self.config.print_command, self.event.printer.as_deref()), &self.margins, self.margin_unsaved), maintenance: cfg!(windows), maintenance_error: self.event.maintenance_error.clone() }`; `show_maintenance` passes it to `show_panel`.
- `MarginDown` and `MarginUp` call `step_margin(-1)` and `step_margin(1)`. It acts only when that target is `PrintTarget::Printer(name)`: `self.margins.step(&name, steps)`, then `save(Path::new(MARGINS_FILE))`. Saved: `margin_unsaved = false`, `log::info!` with the printer and the margin. Failed: `margin_unsaved = true`, `log::error!` with the printer, the margin and the error.
- `PrinterMaintenance` calls `open_printer_maintenance(ctx)`; its error shows in the panel.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit** — "The Configuración panel: the printer's margin and maintenance beside the program's"

---

### Task 10: «Configuración» on the event screen

**Files:**
- Modify: `src/ui/event_screen.rs`, `src/program.rs`, `src/ui/maintenance.rs` (doc comments), `src/ui/mod.rs` (doc comments)

**Interfaces:**
- Consumes: Task 9's panel.
- Produces: `start_row(row: Rect, configuration_width: f32, quit_width: f32) -> [Rect; 3]` (the parameter renamed); `program::DAMAGED_NOTE` and `program::BACKUP_NOTE` with the new text.

- [ ] **Step 1: Write the failing test** (in `program`'s tests)

```rust
#[test]
fn the_notes_point_to_configuracion() {
    assert_eq!(DAMAGED_NOTE, "El programa está dañado. Toca «Configuración» para revisarlo.");
    assert_eq!(
        BACKUP_NOTE,
        "Estás usando el respaldo del programa. Toca «Configuración» para revisar el programa principal."
    );
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked program::tests::the_notes_point_to_configuracion`
Expected: FAIL, the notes still say «Mantenimiento».

- [ ] **Step 3: Implement**

- `show_start_row`: «Configuración» in «Mantenimiento»'s place and look (outline, 22 pt, its text's width + 56), logging "Configuración was pressed"; the order stays «Comenzar evento», «Configuración», «Salir».
- The printer row keeps the drop-down and its notice only: «Mantenimiento de la impresora», its error and the tip are gone from it.
- The notes' text; doc comments that say «Mantenimiento» say «Configuración».

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Walk through it under Xvfb**

From CLAUDE.md's start: ten Tabs, then Enter.
Expected: the panel opens over the dimmed screen with «Configuración», «Impresora» (here «No imprimir» is chosen, so its text says there is no printer) and «Programa»; Esc closes it. Nine Tabs and Enter still open the booth screen. Keep the screenshot for the PR.

- [ ] **Step 6: Commit** — "Configuración on the event screen; the printer row keeps only the printer"

---

### Task 11: The program icon

**Files:**
- Create: `assets/icon.svg`, `assets/make-icon.js`, `assets/icon.ico`, `assets/icon.png`, `build.rs`
- Modify: `Cargo.toml`, `Cargo.lock`, `src/ui/window.rs`

**Interfaces:**
- Produces: `pub fn window_icon() -> Arc<egui::IconData>` in `ui::window`: `eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png"))`, or `log::warn!` and `IconData::default()`; `viewport` adds `with_icon(window_icon())`.

- [ ] **Step 1: Draw the icon** — `assets/icon.svg`, the mockup's symbol `ico-a` unchanged:

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
  <defs>
    <linearGradient id="fondo" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#B3203A"/>
      <stop offset="1" stop-color="#6A0B1A"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="240" height="240" rx="54" fill="url(#fondo)"/>
  <path d="M56 92 H94 L106 72 H150 L162 92 H200 A16 16 0 0 1 216 108 V188 A16 16 0 0 1 200 204 H56 A16 16 0 0 1 40 188 V108 A16 16 0 0 1 56 92 Z" fill="#E8CD86"/>
  <circle cx="128" cy="148" r="46" fill="#6A0B1A"/>
  <circle cx="128" cy="148" r="34" fill="#1D1316"/>
  <circle cx="115" cy="135" r="10" fill="#F7EEDC"/>
  <rect x="178" y="104" width="22" height="12" rx="4" fill="#6A0B1A"/>
</svg>
```

- [ ] **Step 2: Make the PNG and the ICO**

`assets/make-icon.js` (run from the repository's root as `node assets/make-icon.js`): with `require('playwright')`'s Chromium, render `assets/icon.svg` at 16, 20, 24, 32, 40, 48, 64 and 256 pixels on a transparent background (`omitBackground: true`), write the 256 one as `assets/icon.png`, and write `assets/icon.ico`: the header (0, 1, count; little-endian `u16`s), one 16-byte entry per size (width and height bytes, 0 for 256; 0 colors; 0; 1 plane; 32 bits; the PNG's length and offset as `u32`) and the PNGs after the entries. Run it.

- [ ] **Step 3: Write the failing tests** (in `window`'s tests)

```rust
#[test]
fn the_icon_file_holds_eight_sizes() {
    let ico: &[u8] = include_bytes!("../../assets/icon.ico");
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    let mut sizes = vec![];
    for entry in ico[6..6 + 16 * count].chunks(16) {
        let size = if entry[0] == 0 { 256 } else { u32::from(entry[0]) };
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let image = image::load_from_memory(&ico[offset..offset + length]).unwrap();
        assert_eq!((image.width(), image.height()), (size, size));
        sizes.push(size);
    }
    assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 256]);
}

#[test]
fn the_window_icon_is_256_pixels() {
    let icon = window_icon();
    assert_eq!((icon.width, icon.height, icon.rgba.len()), (256, 256, 256 * 256 * 4));
    // Transparent outside the rounded square, solid in the middle.
    assert_eq!(icon.rgba[3], 0);
    assert_eq!(icon.rgba[(128 * 256 + 128) * 4 + 3], 255);
    assert!(viewport(true).icon.is_some());
}
```

- [ ] **Step 4: Run them to see them fail**

Run: `cargo test --locked window::`
Expected: the build fails on `window_icon`.

- [ ] **Step 5: Implement**

- `window_icon`, and `with_icon` in `viewport`.
- `Cargo.toml`: `[target.'cfg(windows)'.build-dependencies]` with `winresource = { version = "0.1.34", default-features = false }`.
- `build.rs`: print `cargo:rerun-if-changed=build.rs` and `cargo:rerun-if-changed=assets/icon.ico`; under `#[cfg(windows)]`, when `CARGO_CFG_TARGET_OS` is `windows`, `winresource::WindowsResource::new().set_icon("assets/icon.ico").compile()`, panicking with a message naming `assets/icon.ico` when it fails. On other hosts it does nothing.

- [ ] **Step 6: Run the tests and check the lock**

Run: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, and `git diff Cargo.lock`.
Expected: all pass; the lock adds only `winresource 0.1.34`.

- [ ] **Step 7: Commit, push, wait, check the download** — "A program icon: in photobooth.exe and on the window"

Push and wait for "Lint and test (windows-latest)" and the Windows release build to pass, then download the `photobooth-windows` artifact into a new empty folder and check, with a Python script run with `-I` from elsewhere, that every PNG of `assets/icon.ico` appears byte for byte in `photobooth.exe` (Windows keeps each icon size as a resource).
Expected: all eight found.

---

### Task 12: Docs and the walk

**Files:**
- Modify: `README.md`, `CLAUDE.md`, `docs/superpowers/specs/2026-12-04-photobooth-design.md`, `docs/superpowers/specs/2026-12-04-event-setup-design.md`, `docs/superpowers/specs/2026-12-05-maintenance-design.md`

- [ ] **Step 1: README.md** (English; the spec's decision 13)

- The guests' steps: the start screen asks for a tap («Toca la pantalla para tomar 3 fotos»); a 7-second countdown, 25.5 s from the tap to «Procesando…»; the frozen frame and the three photos stay mirrored like the live view, the print does not.
- «Configuración» on the event screen and what is in it: the printer's margin (0 to 5 mm in half millimeters, per printer, for a printer that cuts the print's edges), «Mantenimiento de la impresora» and the tip (moved from the printer row), and the program's maintenance.
- «¿Volver al menú?», «Volver al menú» and the Esc notice; the hint at the corner for about 5 seconds after «Comenzar evento».
- The icon. `impresoras.toml` among the files the program keeps (what it holds, that it can be deleted to forget every margin). The settings table's `countdown_seconds` default is 7.

- [ ] **Step 2: CLAUDE.md**

- The module map: `ui/window.rs`, `ui/touch.rs`, `print/margins.rs`, and `ui/maintenance.rs` as the «Configuración» panel.
- The mirror convention: "Saved photos and prints are never mirrored; on screen the camera's picture is, wherever it shows, but the print preview is not."
- The walk: «Configuración» where it says "Mantenimiento"; `sleep 26; import -window root processing.png` (the session takes 25.5 s from the tap); the Expect text: the hint in `booth.png`, «Procesando…»'s photos with the marker right of center (mirrored, as in the live view) and the print with it left of center, «¿Volver al menú?» and «Volver al menú».
- How to make the icon's files again: `node assets/make-icon.js` from the repository's root.
- Gotchas: `build.rs` embeds `assets/icon.ico` with `winresource` (Windows hosts only; a failure stops the build); `embed-resource` does the same job if `winresource` ever cannot find the resource compiler.

- [ ] **Step 3: The older specs** — under each header, a line naming what `2026-12-08-booth-feedback-design.md` replaces, as its decision 13 lists.

- [ ] **Step 4: The walk**

`cargo build --release --locked`, then CLAUDE.md's walk as updated, from an empty folder; also open «Configuración» (ten Tabs, Enter) and take a screenshot.
Expected: everything CLAUDE.md's Expect says, `app.log` has "Window: 1280 x 720 pixels, windowed", and `fotos/<event day>/` gets three photos and one print, none mirrored.

- [ ] **Step 5: Verify**

Run: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, and `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'`.
Expected: clean, all pass, and the grep prints nothing.

- [ ] **Step 6: Commit, push** — "Docs for the changes after the first booth test". Push, and wait for CI to pass.
