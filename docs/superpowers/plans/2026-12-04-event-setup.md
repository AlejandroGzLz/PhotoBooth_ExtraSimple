# Event Setup, Spanish Screens and Direct Printing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the MVP into the owner's event workflow on Windows: an event setup screen (template, two lines of text, color, background, printer), Spanish screens in Crimson Pro on the background chosen for the event (red curtain, confetti or fireworks), a 5-second countdown with beeps, a 20-second "Procesando…" pause showing the photos, square originals in one folder per day with a yearly cleanup, the event text drawn on the print, and prints sent straight to the Canon printer; all of it also with a touchscreen alone (an on-screen keyboard, the top-right corner held for 5 seconds to go back, a button to try another camera).

**Architecture:** Same binary crate. New pure, unit-tested modules (`event.rs`, `print/text.rs`, `sound.rs`, `ui/backdrop.rs`, `ui/keyboard.rs`) and pure additions to `config.rs`, `session.rs`, `storage.rs`, `print/layout.rs`, `print/compose.rs` and `print/printer.rs` carry the rules. Thin shells do the rest: `print/windows.rs` (GDI printing, printer list, shell) and `ui/` (split into the app, the event screen and the booth screen). Slow work (template decoding, previews, prints, saving, deleting, printing, drawing the curtain) runs in background jobs.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), image 0.25, harfrust 0.15 + skrifa 0.49 + vello_cpu 0.4 (already compiled by egui), windows-sys 0.61 (Windows only, already compiled by winit), chrono 0.4, serde + toml 1, anyhow, log; tempfile for tests.

**Spec:** `docs/superpowers/specs/2026-12-04-event-setup-design.md` (builds on `docs/superpowers/specs/2026-12-04-photobooth-design.md`). Read the spec before each task: it holds the reasons; this plan holds the names, values and tests.

## Global Constraints

- The booth runs Windows 10 or 11 with Canon's G1110 driver. The app still builds, lints and passes its tests on Ubuntu, Windows and macOS (CI); off Windows there is no native printing and no sound.
- Rust 2024, `rust-version = "1.95"`; eframe 0.38 with `eframe::Renderer::Glow` (never wgpu).
- New dependencies, exactly these and nothing else:
  - `harfrust = "0.15.0"`
  - `skrifa = { version = "0.49.0", default-features = false, features = ["std"] }`
  - `vello_cpu = { version = "0.4.0", default-features = false, features = ["std", "u8_pipeline"] }`
  - under `[target.'cfg(windows)'.dependencies]`: `windows-sys = { version = "0.61.2", features = ["Win32_Foundation", "Win32_Graphics_Gdi", "Win32_Graphics_Printing", "Win32_Storage_Xps", "Win32_Media_Audio", "Win32_UI_Shell", "Win32_UI_WindowsAndMessaging"] }`
- The packages in `Cargo.lock` never change: `diff <(git show 1847d58:Cargo.lock | grep -A1 '^name = ') <(grep -A1 '^name = ' Cargo.lock)` prints nothing (only the root package's dependency list may change).
- Font: `assets/fonts/CrimsonPro.ttf` (sha256 `16aa9fb7300a93637da51fac03a071b2ff08b6bbf65f99c794c25f040b58af6a`, 246,324 bytes) and its license `assets/fonts/OFL.txt` (sha256 `1820869bd5baa1c2d88fa87c89eea532cf9442d841008acab720654b7f82823d`, 4,393 bytes).
- Language: code, comments, logs, docs and commit messages in English. Every text on screen is in Spanish, informal ("tú"). Error messages shown on screen are logged as shown.
- Names, relative to the folder the app starts in: photos `fotos`, templates `plantillas`, remembered event `ultimo-evento.toml`. Day folders are `AAAA-MM-DD` (`%Y-%m-%d`); prints go to the day folder's `impresiones`. File names stay `photobooth_AAAAMMDD_HHMMSS_N.jpg` and `…_print.jpg`.
- Values: countdown 5 s (1–10); "Procesando…" 20 s (1–60); beep 880 Hz for 150 ms, shutter 1320 Hz for 300 ms, 5 ms fades; event day = date of (now − 6 h); back to the event screen after 2 h without a session on a new event day; a day folder is old when its date is more than 12 calendar months before the event day; colors Naranja `#D57C2F`, Dorado `#C7A34F`, Gris oscuro `#3B3B3B`; text boxes (x, y, width, height) (108, 1385, 380, 168) and (708, 1385, 380, 168) in a 1200 × 1800 template; 10 px between two lines; at most 40 characters per line; a line under 32 px gets a warning.
- A photo or print is never overwritten. Saved photos and prints are never mirrored; only the live preview is.
- The look (spec decision 15): the mockups in `docs/superpowers/specs/2026-12-04-backgrounds/` fix the screens' positions, sizes and colors and the drawing of the backgrounds; their numbers are for a 1280 × 720 screen. A booth layout maps them to the screen with `s = min(width / 1280, height / 720)`, the 1280 × 720 box centered. Every text on screen is Crimson Pro. Booth colors: text ivory `#F7EEDC` with a dark shadow, frames and bar gold `#C7A34F`, the countdown number `#F0D78E`.
- Nothing slow runs on the UI thread: decoding a template, composing a preview or print, saving, deleting, printing and opening the maintenance tool or a folder all go through `spawn_job`. One exception: the embedded template may be decoded once at startup, before the first frame.
- A new item that only a later task uses gets `#[allow(dead_code)] // used from Task N` (N: the first task whose Consumes names it), and Task N removes it. Every task marks its own new items this way; clippy's `-D warnings` fails otherwise. An item used only by Windows code (`print/windows.rs`, `sound::play`) gets `#[cfg_attr(not(windows), allow(dead_code))]` for good; Task 9 converts Task 8's markers on such items. At the end, `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'` prints nothing.
- Before every commit: `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- Windows-only code (`#[cfg(windows)]`) cannot be built for Windows in this container (`mozjpeg-sys` needs MSVC's `lib.exe`). After a task that adds or changes it (Tasks 9 and 10), push the branch and wait for the "Lint and test (windows-latest)" CI job to pass before the next task. Tests never print and never open windows.
- Work on branch `claude/nifty-newton-jyddwg`. Every commit message ends with the two attribution lines from the session (`Co-Authored-By: ...` and `Claude-Session: ...`).

## Review Focus

1. **A double click or double tap on "Comenzar evento"** (or Enter pressed twice). The second press lands on the booth screen. A reasonable person expects no photo session to start. Pinned by `presses_right_after_starting_the_event_are_ignored` in Task 15 and the double-Enter check in Task 21.
2. **A print result that arrives late:** after the next group's session started, or after the operator went back to the event screen. Expected: "Procesando…" shows only the current session's print state; a late failure still shows as a red message. Pinned by `print_progress_ignores_other_sessions` in Task 14.
3. **A template that isn't 1200 × 1800, or is a JPEG.** Expected: the text boxes and the color sample scale with it, and the text stays inside the scaled boxes. Pinned by `text_boxes_scale_with_the_template`, `decoration_is_sampled_where_the_line_is_at_any_size` and `from_file_reads_png_and_jpeg` in Task 3, and `text_stays_inside_the_scaled_boxes_of_a_smaller_template` in Task 5.
4. **Printer names with spaces, accents or "(Copia 1)".** Expected: printing, matching the remembered printer and the maintenance fallback all use the exact name. Pinned by `printer_names_keep_accents_and_spaces` in Task 8 and `a_missing_printer_falls_back_to_the_default_with_a_note` in Task 16.
5. **The guest button pressed while the event screen is open** (it types Space or Enter, and stays plugged in). Expected: it never starts the event, quits or changes a choice; at worst it adds a space that trimming removes. Pinned by the event screen opening with the cursor in "Texto 1era línea" (Task 15) and the Space-and-Enter check in Task 21.
6. **A slow booth computer, or a window that changes size** (an old laptop; `--windowed` resized). Expected: the screen keeps responding while the curtain is drawn (the plain curtain color shows until then), the curtain is redrawn for the new size, and the amount of confetti and stars follows the size instead of growing without end. Pinned by `the_curtain_texture_is_made_once_per_size` in Task 18 and `confetti_keeps_the_same_amount` and `stars_follow_the_screen_size` in Task 17.
7. **A guest who finds the top-right corner** (a tap there, a hand resting on it, a finger that slides out of it). Expected: a tap takes photos as anywhere else; only an unbroken 5-second hold asks the question, and nothing else happens; the question goes away by itself after 15 seconds and never starts photos. Pinned by `a_short_tap_in_the_corner_takes_photos_when_lifted`, `lifting_or_leaving_the_corner_early_cancels` and `the_question_closes_without_photos_unless_the_operator_goes_back` in Task 20.
8. **The guest button while the question or the on-screen keyboard is open.** Expected: with the question open it closes it and no photos start; on the event screen it closes the keyboard and types as a real key does there (at worst a space that trimming removes). Pinned by `the_question_closes_without_photos_unless_the_operator_goes_back` and the Space check in Task 20, and the touch walk in Task 21.

## Calls this plan makes

The spec leaves these to the builder. The tasks below carry them out, with a test wherever the rule is pure.

- **Text position:** the width fit and the horizontal centering use the shaped ink width (glyph bounds, kerning included). Vertically, a line box from the font's ascender down to the lowest point of Spanish text (−231 units, the `j`; the font's own descender is −220 and would cut tails off) is centered, so lines with and without descenders share a baseline. The spec's "ink centered within 2 px" test is the horizontal one. Sizes are whole pixels (rounded down).
- **Unprintable characters:** they are removed before fitting; a line left empty is dropped, so the other line gets the whole box.
- **Double press protection:** the booth screen ignores presses for 1 s after "Comenzar evento".
- **Keyboard on the event screen:** it opens with the cursor in "Texto 1era línea". C, R and F11 work there only while no text field has the cursor. Enter in a text field never starts the event.
- **The date line and folder line** use the event day (6 a.m. rule), so at 1 a.m. they still show the evening's date, matching the folder.
- **Settings warnings** name each problem setting in one Spanish sentence; the other settings apply.
- **A print failure** shows in red under the bar while its own "Procesando…" is on screen, and as a red toast otherwise.
- **The terminal** (`--list-cameras`, `--help`) stays in English: it is not the screen the staff use.
- **Backgrounds:**
  - All three use the curtain mockups' positions.
  - The curtain's fabric is computed in a job at the screen's size in pixels, closed and open, and kept as two textures. Its gold trim is painted with egui shapes every frame.
  - Confetti and fireworks are simulated in screen points with a seeded generator and painted with egui shapes. The fireworks' "lighter" blending is egui's additive color (`Color32::additive`).
  - There is no setting to stop the motion.
- **Scale:** egui's zoom factor is set so the window is at least 1280 × 720 points with the design's proportions (`ui_scale`). The event screen keeps the mockup's sizes on any monitor.
- **The countdown ring** empties during each second, starting full when the number changes.
- **The on-screen keyboard** (spec decision 16):
  - The signs page is `1 2 3 4 5 6 7 8 9 0`, `- / : ; ( ) & @ " '`, `Mayús . , ¿ ? ¡ ! # Borrar` and `abc ü espacio Listo`: ü takes the place of ´.
  - Mayús: two taps within 0.5 s, with no other key between them, lock it; a tap that unlocks never counts as the first of two. On for one letter, it waits for a letter: digits, signs and espacio leave it on.
  - Mayús does not cancel ´, so ´, Mayús, a types Á.
  - Moving to the other text field starts the keyboard afresh on the letters page, so an empty field starts with a capital again; tapping the field that has it keeps its page and Mayús.
  - Any key press or typed text from a real keyboard closes it.
- **The corner** is the screen's own top-right corner, also on screens with other proportions, where the 1280 × 720 box is centered and does not reach it. The question's buttons act on the press, as the rest of the booth screen does.
- **"Probar otra cámara"** is always on the event screen, under the camera status: a camera that works can still be the wrong one (a laptop's own), and a touchscreen has no C. On the booth screen it comes only with the camera message, on the dial's dark color so it shows on every background.

---

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `src/config.rs`, `photobooth.example.toml` | Settings, loaded key by key | 1 |
| `src/event.rs` (new) | Event day, lines, colors, backgrounds, Spanish date, the new-day rule, `ultimo-evento.toml` | 2 |
| `assets/print-template.png` (moved from `Plantilla_sin_logos.png`) | The included template | 3 |
| `src/print/layout.rs` | Included template, text boxes, decoration color, template files | 3 |
| `assets/fonts/CrimsonPro.ttf`, `assets/fonts/OFL.txt` (new) | Font and license | 4 |
| `src/print/text.rs` (new) | Missing characters, fitting lines, drawing them | 4 |
| `src/print/compose.rs` | Event text on the print, square originals | 5 |
| `src/session.rs` | Countdown announcements, "Procesando…", the time left in the countdown | 6, 18 |
| `src/storage.rs` | Day folders, cleanup decision and deletion, Spanish errors | 7 |
| `src/print/printer.rs` | Where a print goes, page placement, bitmap rows, messages, maintenance helpers, the cross-platform facade | 8, 9 |
| `src/print/windows.rs` (new, Windows only) | Printer list, GDI printing, shell | 9 |
| `src/sound.rs` (new) | Tone WAVs and playing them | 10 |
| `src/ui/mod.rs` (was `src/ui.rs`) | The app: screens, camera, jobs, reports, shared drawing, font and scale, the booth screen's input | 11–16, 18–20 |
| `src/ui/booth_screen.rs` (new) | Guest screen: layouts, preview, countdown, photos, "Procesando…", painting the background, the corner, the question, the camera button | 11–15, 18, 20 |
| `src/ui/event_screen.rs` (new) | Event setup screen, the on-screen keyboard's place on it, the camera button | 15, 16, 19, 20 |
| `src/ui/backdrop.rs` (new) | The three backgrounds: the curtain's fabric and trim, the confetti, the fireworks, the plain grounds | 17 |
| `src/ui/keyboard.rs` (new) | The on-screen keyboard: its pages, Mayús, the accent, typing at the cursor, the keys' places | 19 |
| `src/camera/mod.rs`, `src/camera/webcam.rs` | Spanish failure reasons | 12 |
| `src/main.rs` | Module list, startup | 1, 2, 3, 10, 13 |
| `.github/workflows/ci.yml`, `README.md`, `CLAUDE.md`, `.gitignore` | Windows download, docs | 21 |
| `docs/superpowers/specs/2026-12-04-backgrounds/` | The approved mockups: the reference for the look (read, never built) | 15, 17–20 |

---

### Task 1: Settings, loaded key by key

**Files:**
- Modify: `src/config.rs`, `photobooth.example.toml`, `src/main.rs`, `src/ui.rs`

**Interfaces:**
- Produces:
  - `pub const KEYS: [&str; 11] = ["camera_index", "camera_width", "camera_height", "countdown_seconds", "processing_seconds", "output_dir", "templates_dir", "fullscreen", "mirror_preview", "sound", "print_command"];`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Config { pub camera_index: u32, pub camera_width: u32, pub camera_height: u32, pub countdown_seconds: u64, pub processing_seconds: u64, pub output_dir: PathBuf, pub templates_dir: PathBuf, pub fullscreen: bool, pub mirror_preview: bool, pub sound: bool, pub print_command: Vec<String> }`; `Default` gives 0, 1920, 1080, 5, 20, `fotos`, `plantillas`, true, true, true, `[]`.
  - `impl Config { pub fn from_toml_str(text: &str) -> anyhow::Result<(Config, Vec<String>)>; pub fn countdown(&self) -> Duration; pub fn processing(&self) -> Duration }` — `Err` only when the text is not TOML; otherwise every problem uses that setting's default and is described in the `Vec` (Spanish, naming the setting). `review()`, `validate()` and the `Deserialize` derive go away.
  - `LoadedConfig { config, path, warning }` and `pub fn load(explicit: Option<&Path>) -> LoadedConfig` keep their shape; `path` is `Some` whenever the file was parsed.

- [ ] **Step 1: Replace the tests in `src/config.rs` with these**

```rust
#[test]
fn defaults_match_design() {
    let c = Config::default();
    assert_eq!((c.camera_index, c.camera_width, c.camera_height), (0, 1920, 1080));
    assert_eq!((c.countdown_seconds, c.processing_seconds), (5, 20));
    assert_eq!((c.output_dir, c.templates_dir), (PathBuf::from("fotos"), PathBuf::from("plantillas")));
    assert!(c.fullscreen && c.mirror_preview && c.sound);
    assert!(c.print_command.is_empty());
}

#[test]
fn empty_file_gives_defaults() {
    assert_eq!(Config::from_toml_str("").unwrap(), (Config::default(), vec![]));
}

#[test]
fn given_keys_override_the_defaults() {
    let (c, problems) =
        Config::from_toml_str("countdown_seconds = 7\nsound = false\nprint_command = [\"lp\", \"{file}\"]").unwrap();
    let expected = Config { countdown_seconds: 7, sound: false, print_command: vec!["lp".into(), "{file}".into()], ..Config::default() };
    assert_eq!((c, problems), (expected, vec![]));
}

#[test]
fn a_bad_value_uses_its_default_and_the_other_settings_still_apply() {
    for (text, key) in [
        ("countdown_seconds = 0", "countdown_seconds"), ("countdown_seconds = 11", "countdown_seconds"),
        ("processing_seconds = 0", "processing_seconds"), ("processing_seconds = 61", "processing_seconds"),
        ("camera_width = 0", "camera_width"), ("camera_height = 0", "camera_height"),
        ("camera_index = \"1\"", "camera_index"), ("sound = \"no\"", "sound"),
        ("output_dir = 5", "output_dir"), ("print_command = [\"\"]", "print_command"),
    ] {
        let (c, problems) = Config::from_toml_str(&format!("{text}\nfullscreen = false")).unwrap();
        assert_eq!(c, Config { fullscreen: false, ..Config::default() }, "{text}");
        assert_eq!(problems.len(), 1, "{text}: {problems:?}");
        assert!(problems[0].contains(key), "{text}: {problems:?}");
    }
}

#[test]
fn removed_and_unknown_settings_are_ignored_and_named() {
    let (c, problems) = Config::from_toml_str(
        "review_seconds = 5\nprint_template = \"x.png\"\ncountdwn = 3\ncountdown_seconds = 4",
    )
    .unwrap();
    assert_eq!(c, Config { countdown_seconds: 4, ..Config::default() });
    let all = problems.join(" ");
    for key in ["review_seconds", "print_template", "countdwn"] {
        assert!(all.contains(key), "{all}");
    }
}

#[test]
fn text_that_is_not_toml_is_an_error() {
    assert!(Config::from_toml_str("countdown_seconds = ").is_err());
}

#[test]
fn example_file_changes_nothing_as_shipped() {
    let text = include_str!("../photobooth.example.toml");
    assert_eq!(Config::from_toml_str(text).unwrap(), (Config::default(), vec![]));
}

#[test]
fn example_file_uncommented_lists_every_setting_at_its_default() {
    let text = include_str!("../photobooth.example.toml");
    let settings: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("# "))
        .filter(|line| {
            line.split_once(" = ")
                .is_some_and(|(key, _)| !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        })
        .collect();
    let keys: Vec<&str> = settings.iter().map(|line| line.split_once(" = ").unwrap().0).collect();
    assert_eq!(keys, KEYS);
    assert_eq!(Config::from_toml_str(&settings.join("\n")).unwrap(), (Config::default(), vec![]));
}

#[test]
fn durations() {
    let c = Config::default();
    assert_eq!((c.countdown(), c.processing()), (Duration::from_secs(5), Duration::from_secs(20)));
}

#[test]
fn missing_default_file_is_silent() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = load_from(&dir.path().join("photobooth.toml"), false);
    assert_eq!((loaded.config, loaded.path, loaded.warning), (Config::default(), None, None));
}

#[test]
fn missing_explicit_file_warns() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = load(Some(&dir.path().join("party.toml")));
    assert_eq!(loaded.config, Config::default());
    assert!(loaded.warning.unwrap().contains("party.toml"));
}

#[test]
fn load_keeps_good_settings_next_to_a_bad_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photobooth.toml");
    std::fs::write(&path, "countdown_seconds = 99\ncamera_index = 2").unwrap();
    let loaded = load(Some(&path));
    assert_eq!(loaded.config, Config { camera_index: 2, ..Config::default() });
    assert_eq!(loaded.path, Some(path));
    let warning = loaded.warning.unwrap();
    assert!(warning.contains("countdown_seconds") && warning.contains("photobooth.toml"), "{warning}");
}

#[test]
fn load_unreadable_file_warns_and_uses_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photobooth.toml");
    std::fs::write(&path, "countdown_seconds = ").unwrap();
    let loaded = load(Some(&path));
    assert_eq!((loaded.config, loaded.path), (Config::default(), None));
    assert!(loaded.warning.unwrap().contains("photobooth.toml"));
}

#[test]
fn load_good_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photobooth.toml");
    std::fs::write(&path, "processing_seconds = 7").unwrap();
    let loaded = load(Some(&path));
    assert_eq!(loaded.config.processing_seconds, 7);
    assert_eq!((loaded.path, loaded.warning), (Some(path), None));
}
```

- [ ] **Step 2: Run `cargo test config`.** Expected: compile errors (`KEYS`, `processing_seconds`, the new return type).
- [ ] **Step 3: Implement.** Parse the text into a `toml::Table`, then take each key of `KEYS` out of it and convert it on its own with `toml::Value::try_into`; check ranges (`countdown_seconds` 1–10, `processing_seconds` 1–60, `camera_width` and `camera_height` at least 1, `print_command` empty or with a non-blank first item). Problem texts:
  - out of range: `"{key} debe estar entre {min} y {max} (tiene {value})"`, or `"{key} debe ser al menos {min} (tiene {value})"`;
  - wrong type: `"{key} no tiene un valor válido"`;
  - `print_command`: `"print_command: el primer elemento debe ser el programa que imprime"`;
  - keys left in the table: `"review_seconds ya no existe (ahora es processing_seconds)"`, `"print_template ya no existe (la plantilla se elige en la pantalla del evento)"`, anything else `"{key} no es un ajuste conocido"`.

  Warnings from `load_from`: problems give `"Revisa {path}: {problems joined with "; "}. En su lugar se usan los valores predeterminados."`; text that is not TOML or a read error gives `"No se pudo leer el archivo de configuración {path} ({error}). Se usa la configuración predeterminada."`; a missing `--config` file gives `"No se encontró el archivo de configuración {path}. Se usa la configuración predeterminada."`
- [ ] **Step 4: Rewrite `photobooth.example.toml`.** A header in English: copy to `photobooth.toml` next to the program; every setting is commented out, so the copy changes nothing; remove the `# ` in front of a setting to change it. Then each setting of `KEYS`, in that order, as one line `# key = default` under one or two prose comment lines (prose lines never have the form `# key = value`). `output_dir`: photos go to one folder per day inside it, prints to that folder's `impresiones`. `templates_dir`: the templates offered on the event screen. `sound`: beeps during the countdown. `print_command`: leave empty on Windows (prints go to the printer chosen on the event screen); give `["lp", "{file}"]` only as an example for macOS and Linux. Drop the `mspaint` advice.
- [ ] **Step 5: Adjust callers.** `main.rs`: drop `config.print_template`; call `load_layout(None)` (the template choice moves to the event screen). `ui.rs`: `Booth::new(layout.shots(), config.countdown(), config.processing())`.
- [ ] **Step 6: Run `cargo test` and `cargo clippy --all-targets --locked -- -D warnings`.** Expected: all pass, no warnings.
- [ ] **Step 7: Commit** — "Settings: new event settings, loaded key by key".

---

### Task 2: Event rules

**Files:**
- Create: `src/event.rs`
- Modify: `src/main.rs` (`mod event;`)

**Interfaces:**
- Produces:
  - `pub const MAX_LINE_CHARS: usize = 40;`, `pub const IDLE_BEFORE_NEW_DAY: Duration = Duration::from_secs(2 * 60 * 60);` (std), `pub const LAST_EVENT_FILE: &str = "ultimo-evento.toml";`
  - `pub fn event_day(now: NaiveDateTime) -> NaiveDate` — the date of `now − 6 h`.
  - `pub fn event_lines(first: &str, second: &str) -> Vec<String>` — each trimmed, cut to `MAX_LINE_CHARS` characters and trimmed again (a cut never leaves a space at the end); empty ones dropped; order kept.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum TextColor { Naranja, Dorado, GrisOscuro }` with `pub const ALL: [TextColor; 3]` (that order), `pub fn rgb(self) -> [u8; 3]`, `pub fn label(self) -> &'static str` ("Naranja", "Dorado", "Gris oscuro").
  - `pub fn suggest_color(rgb: [u8; 3]) -> Option<TextColor>` — the closest color if its Euclidean RGB distance is at most 60.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum Background { #[default] RedCurtain, Confetti, Fireworks }` with `pub const ALL: [Background; 3]` (that order) and `pub fn label(self) -> &'static str` ("Telón rojo", "Confeti", "Fuegos artificiales") — the guests' screen background (spec decision 15).
  - `pub fn long_date_es(day: NaiveDate) -> String`
  - `pub fn back_to_event_screen(event_day: NaiveDate, last_activity: NaiveDateTime, now: NaiveDateTime) -> bool` — `event_day(now) != event_day` and `now − last_activity ≥ IDLE_BEFORE_NEW_DAY` (a negative difference, from a clock set back, is never enough).
  - `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] pub struct LastEvent { pub template: Option<String>, pub line1: String, pub line2: String, pub color: TextColor, pub background: Background, pub printer: Option<String>, pub event_day: String }` — `template` is a file name in the templates folder (`None`: the included template); `printer` `None` means "No imprimir"; `event_day` is `%Y-%m-%d`.
  - `impl LastEvent { pub fn load(path: &Path) -> Option<LastEvent>; pub fn save(&self, path: &Path) -> anyhow::Result<()>; pub fn lines_for(&self, today: NaiveDate) -> Option<(String, String)> }` — `load` gives `None` for a missing or unreadable file; `save` writes a temporary file next to it and renames it over the old one; `lines_for` gives both lines (each cut to `MAX_LINE_CHARS`) only when `event_day` is `today`.

- [ ] **Step 1: Write the failing tests**

```rust
fn day(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }
fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime { day(y, m, d).and_hms_opt(h, min, 0).unwrap() }
fn sample() -> LastEvent {
    LastEvent { template: Some("Boda naranja.png".into()), line1: "Valentina".into(), line2: "Mis XV años".into(),
        color: TextColor::Naranja, background: Background::Fireworks, printer: Some("Canon G1010 series".into()),
        event_day: "2026-12-04".into() }
}

#[test]
fn the_event_day_changes_at_six_in_the_morning() {
    assert_eq!(event_day(at(2026, 12, 5, 5, 59)), day(2026, 12, 4));
    assert_eq!(event_day(at(2026, 12, 5, 6, 0)), day(2026, 12, 5));
    assert_eq!(event_day(at(2026, 12, 4, 23, 30)), day(2026, 12, 4));
}

#[test]
fn lines_are_trimmed_and_empty_ones_dropped() {
    assert_eq!(event_lines("  Valentina ", "Mis XV años"), ["Valentina", "Mis XV años"]);
    assert_eq!(event_lines("", "Mis XV años"), ["Mis XV años"]);
    assert_eq!(event_lines("Valentina", "   "), ["Valentina"]);
    assert_eq!(event_lines(" ", ""), Vec::<String>::new());
}

#[test]
fn long_lines_are_cut_to_the_limit() {
    assert_eq!(event_lines(&"ñ".repeat(45), "")[0].chars().count(), 40);
}

#[test]
fn a_cut_line_does_not_end_in_a_space() {
    let line = format!("{} y más texto", "a".repeat(39));
    assert_eq!(event_lines(&line, ""), ["a".repeat(39)]);
}

#[test]
fn the_three_colors() {
    assert_eq!(TextColor::ALL.map(TextColor::rgb), [[0xD5, 0x7C, 0x2F], [0xC7, 0xA3, 0x4F], [0x3B, 0x3B, 0x3B]]);
    assert_eq!(TextColor::ALL.map(TextColor::label), ["Naranja", "Dorado", "Gris oscuro"]);
}

#[test]
fn the_three_backgrounds() {
    assert_eq!(Background::ALL.map(Background::label), ["Telón rojo", "Confeti", "Fuegos artificiales"]);
    assert_eq!(Background::default(), Background::RedCurtain);
}

#[test]
fn color_suggestions() {
    assert_eq!(suggest_color([0xC7, 0xA3, 0x4F]), Some(TextColor::Dorado));
    assert_eq!(suggest_color([220, 130, 40]), Some(TextColor::Naranja));
    assert_eq!(suggest_color([59, 59, 119]), Some(TextColor::GrisOscuro)); // exactly 60 away
    assert_eq!(suggest_color([59, 59, 120]), None); // 61 away
    assert_eq!(suggest_color([30, 90, 200]), None);
}

#[test]
fn long_date_in_spanish() {
    for (d, text) in [
        (day(2026, 12, 4), "viernes 4 de diciembre de 2026"), (day(2026, 12, 5), "sábado 5 de diciembre de 2026"),
        (day(2026, 12, 2), "miércoles 2 de diciembre de 2026"), (day(2027, 1, 1), "viernes 1 de enero de 2027"),
        (day(2026, 3, 2), "lunes 2 de marzo de 2026"), (day(2028, 2, 29), "martes 29 de febrero de 2028"),
        (day(2026, 9, 13), "domingo 13 de septiembre de 2026"),
    ] {
        assert_eq!(long_date_es(d), text);
    }
}

#[test]
fn back_to_the_event_screen_only_after_two_idle_hours_on_a_new_day() {
    let event = day(2026, 12, 4);
    assert!(!back_to_event_screen(event, at(2026, 12, 4, 22, 0), at(2026, 12, 5, 3, 0))); // same event day
    assert!(!back_to_event_screen(event, at(2026, 12, 5, 5, 0), at(2026, 12, 5, 6, 30))); // new day, 1 h 30 idle
    assert!(back_to_event_screen(event, at(2026, 12, 5, 4, 30), at(2026, 12, 5, 6, 30))); // new day, 2 h idle
    assert!(back_to_event_screen(event, at(2026, 12, 5, 1, 0), at(2026, 12, 11, 19, 0))); // laptop closed for days
    assert!(!back_to_event_screen(event, at(2026, 12, 5, 5, 40), at(2026, 12, 5, 6, 30))); // party past 6 a.m.
    assert!(!back_to_event_screen(event, at(2026, 12, 5, 10, 0), at(2026, 12, 5, 8, 0))); // clock set back
}

#[test]
fn the_last_event_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(LAST_EVENT_FILE);
    sample().save(&path).unwrap();
    assert_eq!(LastEvent::load(&path), Some(sample()));
    let no_printer = LastEvent { printer: None, template: None, ..sample() };
    no_printer.save(&path).unwrap();
    assert_eq!(LastEvent::load(&path), Some(no_printer));
}

#[test]
fn a_missing_or_broken_last_event_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(LAST_EVENT_FILE);
    assert_eq!(LastEvent::load(&path), None);
    for text in ["color = 5", "esto no es toml ="] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(LastEvent::load(&path), None, "{text}");
    }
}

#[test]
fn lines_are_restored_only_on_the_same_event_day() {
    let last = sample();
    assert_eq!(last.lines_for(day(2026, 12, 4)), Some(("Valentina".into(), "Mis XV años".into())));
    assert_eq!(last.lines_for(day(2026, 12, 5)), None);
    assert_eq!(LastEvent { event_day: "mañana".into(), ..sample() }.lines_for(day(2026, 12, 4)), None);
}
```

- [ ] **Step 2: Run `cargo test event`.** Expected: compile errors (module missing).
- [ ] **Step 3: Implement `src/event.rs`.** Weekdays from `Weekday::num_days_from_monday()`: lunes, martes, miércoles, jueves, viernes, sábado, domingo. Months: enero … diciembre (septiembre). Mark the items with `#[allow(dead_code)] // used from Task 13/15/16` as needed.
- [ ] **Step 4: Run `cargo test event::`.** Expected: 12 passed. Then the full suite and clippy.
- [ ] **Step 5: Commit** — "Add event rules: event day, lines, colors, remembering".

---

### Task 3: The included template, text boxes and template files

**Files:**
- Move: `Plantilla_sin_logos.png` → `assets/print-template.png` (`git mv`)
- Modify: `src/print/layout.rs`, `src/print/compose.rs` (tests), `src/main.rs`

**Interfaces:**
- Consumes: `Slot`, `detect_slots`, `group_rows`, `Layout::from_template` (existing).
- Produces:
  - `pub const DESIGN_SIZE: (u32, u32) = (1200, 1800);`
  - `pub const TEXT_BOXES: [Slot; 2] = [Slot { x: 108, y: 1385, width: 380, height: 168 }, Slot { x: 708, y: 1385, width: 380, height: 168 }];`
  - `pub const COLOR_SAMPLE_AT: (u32, u32) = (298, 1372);`
  - `pub const INCLUDED_TEMPLATE_PNG: &[u8] = include_bytes!("../../assets/print-template.png");`
  - `impl Layout { pub fn included() -> Layout; pub fn from_file(path: &Path) -> anyhow::Result<Layout>; pub fn text_boxes(&self) -> [Slot; 2] }`
  - `pub fn text_boxes(width: u32, height: u32) -> [Slot; 2]` — x and width scaled by `width / 1200`, y and height by `height / 1800`, in integer arithmetic rounded down (`108 * width / 1200`).
  - `pub fn decoration_color(template: &RgbImage) -> [u8; 3]` — the rounded average of the 11 × 3 pixels around `COLOR_SAMPLE_AT`, whose x and y scale like the text boxes (the patch keeps its size), clamped to the image.
  - `pub fn template_files(dir: &Path) -> Vec<String>` — names of the files directly in `dir` ending in `.png`, `.jpg` or `.jpeg` (any case), sorted case-insensitively; empty when `dir` is missing.
  - `pub fn template_label(file_name: &str) -> String` — the name without its last extension.
  - Errors in Spanish: an unreadable file gives `"No se pudo abrir la plantilla {file}: {error}"`; no spots gives `"No se encontraron los espacios para las fotos (deben ser recuadros grandes de un solo color)"`.
  - Removed from the program: `BUILTIN_SIZE`, `BUILTIN_SLOTS`, `builtin_template`, `Layout::builtin`, `load_layout`. The drawn template moves into the test module (as `drawn_template()` and `DRAWN_SLOTS`) for the detection tests.

- [ ] **Step 1: Move the template** — `mkdir -p assets && git mv Plantilla_sin_logos.png assets/print-template.png` (`git mv` does not create the folder).
- [ ] **Step 2: Write the failing tests** (keep the existing detection tests, now on `drawn_template()`)

```rust
#[test]
fn the_included_template_takes_three_square_photos() {
    let layout = Layout::included();
    assert_eq!(layout.template.dimensions(), DESIGN_SIZE);
    assert_eq!(layout.shots(), 3);
    assert_eq!(layout.photo_shape(), (431, 431));
    assert!(layout.rows.iter().all(|row| row.len() == 2));
}

#[test]
fn text_boxes_scale_with_the_template() {
    assert_eq!(text_boxes(1200, 1800), TEXT_BOXES);
    assert_eq!(
        text_boxes(600, 900),
        [Slot { x: 54, y: 692, width: 190, height: 84 }, Slot { x: 354, y: 692, width: 190, height: 84 }]
    );
    assert_eq!(Layout::included().text_boxes(), TEXT_BOXES);
}

#[test]
fn the_owners_decoration_is_gold() {
    assert_eq!(decoration_color(&Layout::included().template), [0xC7, 0xA3, 0x4F]);
}

#[test]
fn decoration_is_sampled_where_the_line_is_at_any_size() {
    let mut template = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
    for x in 140..160 {
        for y in 684..=688 {
            template.put_pixel(x, y, Rgb([213, 124, 47]));
        }
    }
    assert_eq!(decoration_color(&template), [213, 124, 47]);
}

#[test]
fn template_files_lists_images_sorted_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["b.png", "A.JPG", "c.jpeg", "notas.txt", "d.gif"] {
        std::fs::write(dir.path().join(name), b"x").unwrap();
    }
    std::fs::create_dir(dir.path().join("e.png")).unwrap();
    assert_eq!(template_files(dir.path()), ["A.JPG", "b.png", "c.jpeg"]);
    assert_eq!(template_files(&dir.path().join("missing")), Vec::<String>::new());
}

#[test]
fn template_labels_drop_the_extension() {
    assert_eq!(template_label("Boda dorada.png"), "Boda dorada");
    assert_eq!(template_label("XV.naranja.JPEG"), "XV.naranja");
}

#[test]
fn from_file_reads_png_and_jpeg() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("dorada.png");
    std::fs::write(&png, INCLUDED_TEMPLATE_PNG).unwrap();
    assert_eq!(Layout::from_file(&png).unwrap().shots(), 3);
    let jpeg = dir.path().join("dorada.jpg");
    Layout::included()
        .template
        .write_with_encoder(JpegEncoder::new_with_quality(std::fs::File::create(&jpeg).unwrap(), 90))
        .unwrap();
    assert_eq!(Layout::from_file(&jpeg).unwrap().shots(), 3);
}

#[test]
fn from_file_explains_problems_in_spanish() {
    let dir = tempfile::tempdir().unwrap();
    let missing = format!("{:#}", Layout::from_file(&dir.path().join("no.png")).unwrap_err());
    assert!(missing.contains("No se pudo abrir la plantilla"), "{missing}");
    let plain = dir.path().join("blanca.png");
    RgbImage::from_pixel(120, 180, Rgb([255, 255, 255])).save(&plain).unwrap();
    let no_spots = format!("{:#}", Layout::from_file(&plain).unwrap_err());
    assert!(no_spots.contains("No se encontraron los espacios para las fotos"), "{no_spots}");
}
```

- [ ] **Step 3: Run `cargo test layout`.** Expected: compile errors.
- [ ] **Step 4: Implement.** `Layout::included()` decodes `INCLUDED_TEMPLATE_PNG` and `expect`s it (a test proves it works). `main.rs` uses `Layout::included()`. In `compose.rs` tests, use `Layout::included()`; the "rows without a photo" test compares against `layout.template`'s own pixel instead of the drawn gray.
- [ ] **Step 5: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 6: Commit** — "Embed the owner's template; add text boxes, color sample and template files".

---

### Task 4: Drawing the event text

**Files:**
- Create: `assets/fonts/CrimsonPro.ttf`, `assets/fonts/OFL.txt`, `src/print/text.rs`
- Modify: `Cargo.toml`, `Cargo.lock`, `src/print/mod.rs`

**Interfaces:**
- Consumes: `Slot` (layout).
- Produces:
  - `pub const FONT: &[u8] = include_bytes!("../../assets/fonts/CrimsonPro.ttf");`, `pub const LINE_GAP: u32 = 10;`, `pub const MIN_READABLE_SIZE: f32 = 32.0;`
  - `#[derive(Debug, Clone, PartialEq)] pub struct FittedLine { pub text: String, pub size: f32, pub area: Slot }` — `size` in pixels per em.
  - `pub fn missing_chars(text: &str) -> Vec<char>` — characters the font has no glyph for (whitespace excepted), each once, in order.
  - `pub fn line_areas(text_box: Slot, count: usize) -> Vec<Slot>` — 1: the box; 2: top and bottom halves of `(height − LINE_GAP) / 2` with `LINE_GAP` between them; 0: none.
  - `pub fn line_width(text: &str, size: f32) -> f32` — the shaped ink width in pixels at `size`; `fit_lines` uses it.
  - `pub fn fit_lines(lines: &[String], text_box: Slot) -> Vec<FittedLine>` — removes missing characters, trims, drops lines left empty, then fits each kept line in its area.
  - `pub fn draw_lines(image: &mut RgbImage, lines: &[FittedLine], color: [u8; 3])`

How it works (the tests check the results):
- **Shaping:** harfrust (`Font::new(Blob::from(FONT), 0)`, `Buffer::push_str`, `guess_segment_properties`, `shape` with `ShaperFont`). Glyph x positions in font units come from the running sum of `x_advance` plus `x_offset`, so kerning applies.
- **Ink extent:** the union of each glyph's bounds from skrifa's `glyph_metrics(Size::unscaled(), LocationRef::default()).bounds(glyph)`, shifted by the glyph's x position.
- **Size:** `floor(min(area.height × upm / (ascent − bottom), area.width × upm / ink_width))`, with skrifa's metrics (upm 1024, ascent 918) and `bottom` −231, the lowest point of the Spanish letters and punctuation (`j`), below the font's −220 descender, so descenders are never cut off (Task 4 review ruling).
- **Position:** horizontally, the ink is centered in the area; vertically, the line box (ascent − bottom) is centered, so the baseline is `(area.height − (ascent − bottom) × scale) / 2 + ascent × scale` below the area's top.
- **Drawing:** for each line, a `vello_cpu::RenderContext` the size of its area (`RenderSettings { num_threads: 0, .. }`), glyph outlines from skrifa (`outline_glyphs().get(glyph).draw(DrawSettings::unhinted(Size::new(size), LocationRef::default()), &mut pen)` with a pen that flips y into a `kurbo::BezPath`), filled in opaque white, rendered into a `Pixmap`. Each image pixel moves toward `color` by the pixmap alpha `a`: `(p × (255 − a) + c × a + 127) / 255`. Because the pixmap is the area, nothing lands outside it. epaint 0.38's `text/font_face.rs` (`VelloPen`, `rasterize`) is the reference; the throwaway spike at `/tmp/claude-0/s/590634723599/scratchpad/spike/examples/spike_text.rs` shows the exact calls.

- [ ] **Step 1: Add the font.**

```bash
mkdir -p assets/fonts
curl -sSfo assets/fonts/CrimsonPro.ttf 'https://raw.githubusercontent.com/google/fonts/main/ofl/crimsonpro/CrimsonPro%5Bwght%5D.ttf'
curl -sSfo assets/fonts/OFL.txt 'https://raw.githubusercontent.com/google/fonts/main/ofl/crimsonpro/OFL.txt'
sha256sum assets/fonts/*
```

Expected: the two sums from Global Constraints. If they differ (upstream changed), copy the verified files from `/tmp/claude-0/s/590634723599/scratchpad/fontcheck/` instead.
- [ ] **Step 2: Add the three crates** to `[dependencies]` exactly as in Global Constraints and run `cargo build` (it adds them to the root package's entry in `Cargo.lock`). Expected: the Global Constraints `diff` prints nothing.
- [ ] **Step 3: Write the failing tests**

```rust
fn text_box() -> Slot { Slot { x: 108, y: 1385, width: 380, height: 168 } }

#[test]
fn one_line_gets_the_whole_box_two_lines_split_it_with_a_gap() {
    assert_eq!(line_areas(text_box(), 0), vec![]);
    assert_eq!(line_areas(text_box(), 1), vec![text_box()]);
    assert_eq!(
        line_areas(text_box(), 2),
        vec![Slot { x: 108, y: 1385, width: 380, height: 79 }, Slot { x: 108, y: 1474, width: 380, height: 79 }]
    );
}

#[test]
fn a_short_line_is_limited_by_the_box_height() {
    let fitted = fit_lines(&["Ana".into()], text_box());
    // 168 px × 1024 / (918 + 231) = 149.7
    assert_eq!(fitted, vec![FittedLine { text: "Ana".into(), size: 149.0, area: text_box() }]);
}

#[test]
fn two_short_lines_are_limited_by_their_halves() {
    let fitted = fit_lines(&["Ana".into(), "Luis".into()], text_box());
    assert_eq!(fitted.iter().map(|l| l.size).collect::<Vec<_>>(), [70.0, 70.0]); // 79 × 1024 / 1149 = 70.4
}

#[test]
fn a_long_line_is_limited_by_the_box_width() {
    let text = "Boda de Ana y Luis";
    let fitted = &fit_lines(&[text.into()], text_box())[0];
    assert_eq!(fitted.size, 51.0); // ink 45..7593 units: 380 × 1024 / 7548 = 51.6
    assert!(line_width(text, fitted.size) <= 380.0);
    assert!(line_width(text, fitted.size + 1.0) > 380.0);
}

#[test]
fn longer_text_never_gets_a_larger_size() {
    let mut previous = f32::MAX;
    for text in ["V", "Va", "Val", "Vale", "Valentina", "Valentina y", "Valentina y Fernando", "Valentina y Fernando 2026"] {
        let size = fit_lines(&[text.into()], text_box())[0].size;
        assert!(size <= previous, "{text}: {size} > {previous}");
        previous = size;
    }
}

#[test]
fn drawing_never_changes_a_pixel_outside_the_boxes() {
    let mut image = RgbImage::from_pixel(1200, 1800, Rgb([255, 255, 255]));
    let boxes = crate::print::layout::text_boxes(1200, 1800);
    for b in boxes {
        let lines = fit_lines(&["Valentina".into(), "Mis XV Años, ¡qué fiesta! jg".into()], b);
        draw_lines(&mut image, &lines, [0x3B, 0x3B, 0x3B]);
    }
    let inside = |x: u32, y: u32, b: &Slot| x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height;
    for (x, y, p) in image.enumerate_pixels() {
        if !boxes.iter().any(|b| inside(x, y, b)) {
            assert_eq!(p.0, [255, 255, 255], "({x}, {y})");
        }
    }
    for b in &boxes {
        assert!(image.enumerate_pixels().any(|(x, y, p)| inside(x, y, b) && p.0 != [255, 255, 255]));
    }
}

#[test]
fn ink_is_centered_horizontally_within_two_pixels() {
    let area = Slot { x: 100, y: 50, width: 380, height: 168 };
    for text in ["Ana", "Valentina", "Mis XV Años", "jy", "Fernando"] {
        let mut image = RgbImage::from_pixel(600, 300, Rgb([255, 255, 255]));
        draw_lines(&mut image, &fit_lines(&[text.into()], area), [0, 0, 0]);
        let inked: Vec<u32> = image.enumerate_pixels().filter(|(_, _, p)| p.0 != [255, 255, 255]).map(|(x, _, _)| x).collect();
        let (left, right) = (*inked.iter().min().unwrap(), *inked.iter().max().unwrap());
        let (margin_left, margin_right) = (left - area.x, area.x + area.width - 1 - right);
        assert!(margin_left.abs_diff(margin_right) <= 2, "{text}: {margin_left} vs {margin_right}");
    }
}

#[test]
fn the_font_line_box_is_centered_vertically() {
    // Size 149: the line box is 1149 × 149 / 1024 = 167.2 px; the baseline is 0.4 + 918 × 149 / 1024 = 134.0 px down.
    let area = Slot { x: 0, y: 0, width: 380, height: 168 };
    let mut image = RgbImage::from_pixel(380, 168, Rgb([255, 255, 255]));
    draw_lines(&mut image, &fit_lines(&["Ana".into()], area), [0, 0, 0]);
    let bottom = image.enumerate_pixels().filter(|(_, _, p)| p.0[0] < 128).map(|(_, y, _)| y).max().unwrap();
    assert!((bottom as f32 - 134.0).abs() <= 2.0, "{bottom}");
}

#[test]
fn a_line_limited_by_width_is_centered_vertically() {
    // Long enough to be limited by the width, and no descenders, so the ink ends at the baseline.
    let area = Slot { x: 0, y: 0, width: 380, height: 168 };
    let fitted = fit_lines(&["Valentina Hernandez".into()], area);
    let size = fitted[0].size;
    assert!(size < 100.0, "{size}");
    let baseline = (168.0 - 1149.0 * size / 1024.0) / 2.0 + 918.0 * size / 1024.0;
    let mut image = RgbImage::from_pixel(380, 168, Rgb([255, 255, 255]));
    draw_lines(&mut image, &fitted, [0, 0, 0]);
    let bottom = image.enumerate_pixels().filter(|(_, _, p)| p.0[0] < 128).map(|(_, y, _)| y).max().unwrap();
    assert!((bottom as f32 - baseline).abs() <= 2.0, "{bottom} vs {baseline}");
}

#[test]
fn descenders_are_not_cut_off() {
    // The same line drawn in an area 40 px taller sits exactly 20 px lower, so its ink must be the same.
    let ink = |line: &FittedLine| {
        let mut image = RgbImage::from_pixel(400, 300, Rgb([255, 255, 255]));
        draw_lines(&mut image, std::slice::from_ref(line), [0, 0, 0]);
        image.pixels().filter(|p| p.0 != [255, 255, 255]).count()
    };
    let cases: [&[&str]; 5] = [&["jg"], &["Gaby"], &["¡Hola!"], &["¿Qué?"], &["Ana", "Santiago"]];
    for texts in cases {
        let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
        for fitted in fit_lines(&texts, Slot { x: 0, y: 0, width: 380, height: 168 }) {
            let taller = FittedLine { area: Slot { height: fitted.area.height + 40, ..fitted.area }, ..fitted.clone() };
            assert_eq!(ink(&fitted), ink(&taller), "{}", fitted.text);
        }
    }
}

#[test]
fn missing_characters_are_reported_and_left_out() {
    assert_eq!(missing_chars("Ana 😀 y Luis 😀🎉"), ['😀', '🎉']);
    assert_eq!(missing_chars("Mis XV Años, ¡qué fiesta!"), Vec::<char>::new());
    assert_eq!(fit_lines(&["Ana 😀".into()], text_box())[0].text, "Ana");
    let only_one = fit_lines(&["😀".into(), "Luis".into()], text_box());
    assert_eq!(only_one.len(), 1);
    assert_eq!((only_one[0].text.as_str(), only_one[0].area), ("Luis", text_box()));
}
```

- [ ] **Step 4: Run `cargo test print::text`.** Expected: compile errors.
- [ ] **Step 5: Implement `src/print/text.rs`** as described above. The spike already drew with vello_cpu this way. If it still cannot, the spec's fallback is `ab_glyph_rasterizer`: then the lockfile `diff` shows exactly that one package, and the commit message says why.
- [ ] **Step 6: Run `cargo test print::text`.** Expected: 12 passed (with `the_line_box_holds_every_spanish_character`, which checks that every character of `a–z A–Z áéíóúüñ ÁÉÍÓÚÜÑ 0–9 .,;:¡!¿?'"()-&@` lies between −231 and the ascent). Then the full suite, clippy and the lockfile `diff`.
- [ ] **Step 7: Commit** — "Draw the event text with Crimson Pro".

---

### Task 5: The event text on the print, and square originals

**Files:**
- Modify: `src/print/compose.rs`, `src/ui.rs` (the print job's call)

**Interfaces:**
- Consumes: `fit_lines`, `draw_lines` (Task 4); `Layout::text_boxes`, `Layout::included` (Task 3).
- Produces:
  - `#[derive(Debug, Clone, PartialEq, Eq, Default)] pub struct EventText { pub lines: Vec<String>, pub color: [u8; 3] }` — lines already trimmed (from `event_lines`).
  - `pub fn compose_print(layout: &Layout, shots: &[RgbImage], text: &EventText) -> RgbImage` — photos as before, then the lines fitted and drawn in each of `layout.text_boxes()`.
  - `pub fn crop_to_shape(photo: &RgbImage, shape: (u32, u32)) -> RgbImage` — the `cover_crop` region, not resized, not mirrored.

- [ ] **Step 1: Write the failing tests** (and pass `&EventText::default()` in the existing ones)

```rust
fn changed_pixels(a: &RgbImage, b: &RgbImage) -> Vec<(u32, u32)> {
    a.enumerate_pixels().filter(|(x, y, p)| *p != b.get_pixel(*x, *y)).map(|(x, y, _)| (x, y)).collect()
}

#[test]
fn the_event_text_is_drawn_in_both_strips_and_only_there() {
    let layout = Layout::included();
    let blank = compose_print(&layout, &[], &EventText::default());
    assert_eq!(blank, layout.template);
    let text = EventText { lines: vec!["Valentina".into(), "Mis XV Años".into()], color: [0x3B, 0x3B, 0x3B] };
    let changed = changed_pixels(&compose_print(&layout, &[], &text), &blank);
    let [left, right] = layout.text_boxes();
    let inside = |(x, y): &(u32, u32), b: &Slot| *x >= b.x && *x < b.x + b.width && *y >= b.y && *y < b.y + b.height;
    assert!(changed.iter().all(|p| inside(p, &left) || inside(p, &right)));
    let in_left: Vec<_> = changed.iter().filter(|p| inside(p, &left)).map(|(x, y)| (x + 600, *y)).collect();
    let in_right: Vec<_> = changed.iter().filter(|p| inside(p, &right)).copied().collect();
    assert!(!in_left.is_empty());
    assert_eq!(in_left, in_right);
}

#[test]
fn text_stays_inside_the_scaled_boxes_of_a_smaller_template() {
    let template = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
    let layout = Layout { template: template.clone(), rows: vec![vec![Slot { x: 40, y: 10, width: 200, height: 200 }]] };
    let text = EventText { lines: vec!["Valentina".into()], color: [0, 0, 0] };
    let changed = changed_pixels(&compose_print(&layout, &[], &text), &template);
    let boxes = layout.text_boxes();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|(x, y)| boxes.iter().any(|b| *x >= b.x && *x < b.x + b.width && *y >= b.y && *y < b.y + b.height)));
}

#[test]
fn square_originals_are_cut_from_the_middle_and_not_mirrored() {
    let mut frame = RgbImage::from_pixel(1920, 1080, Rgb([200, 0, 0]));
    for x in 960..1920 {
        for y in 0..1080 {
            frame.put_pixel(x, y, Rgb([0, 0, 200]));
        }
    }
    let square = crop_to_shape(&frame, (431, 431));
    assert_eq!(square.dimensions(), (1080, 1080));
    assert_eq!(square.get_pixel(10, 540).0, [200, 0, 0]);
    assert_eq!(square.get_pixel(1069, 540).0, [0, 0, 200]);
}
```

- [ ] **Step 2: Run `cargo test compose`.** Expected: compile errors.
- [ ] **Step 3: Implement**, and pass `&EventText::default()` from the print job in `ui.rs` (Task 13 passes the event's text).
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Commit** — "Put the event text on the print; add square cropping".

---

### Task 6: Countdown announcements and "Procesando…"

**Files:**
- Modify: `src/session.rs`, `src/ui.rs`

**Interfaces:**
- Produces:
  - `Phase::Processing { started_at: Instant }` replaces `Phase::Review`; `REVIEW_GRACE` goes away.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Action { Number(u64), TakePhoto { shot: u32 } }`
  - `impl Booth { pub fn new(shots: u32, countdown: Duration, processing: Duration) -> Booth; pub fn press(&mut self, now: Instant) -> bool; pub fn tick(&mut self, now: Instant) -> Option<Action>; pub fn processing_left(&self, now: Instant) -> Option<f32> }` — `press` is true when it started a session, and only does in `Idle`. `tick` returns at most one action: `TakePhoto` when the countdown ends; otherwise `Number(n)` the first time `countdown_number` shows `n` in this countdown (numbers skipped by a stall are never announced). `processing_left` is 1.0 when "Procesando…" starts, 0.0 at its end, `None` in other phases. `reset`, `countdown_number` and `flash_alpha` stay.

- [ ] **Step 1: Write the failing tests** (with `fn booth() -> Booth { Booth::new(3, secs(5), secs(20)) }`). Update the old session tests:
  - Delete `press_during_review_grace_is_ignored_then_starts_new_session`; `presses_during_processing_are_ignored_until_it_ends` below replaces it, and `REVIEW_GRACE` goes away.
  - Re-time the rest to the 5 s countdown and 20 s "Procesando…"; `countdown_numbers` expects 5, 4, 3, 2, 1.
  - `press` now returns a bool.
  - Where an old test asserted `tick(..) == None` during a countdown, it now gets `Some(Action::Number(n))`. Keep only the `TakePhoto` actions where the test is about photos, for example `filter(|a| matches!(a, Action::TakePhoto { .. }))`.
  - Sessions end in `Phase::Processing`, not `Phase::Review`.

```rust
#[test]
fn each_number_is_announced_once_then_the_photo() {
    let (mut b, t0) = (booth(), Instant::now());
    assert!(b.press(t0));
    let heard: Vec<Action> = (0..=50).filter_map(|step| b.tick(t0 + ms(step * 100))).collect();
    assert_eq!(heard, [Action::Number(5), Action::Number(4), Action::Number(3), Action::Number(2), Action::Number(1), Action::TakePhoto { shot: 1 }]);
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
}

#[test]
fn reset_mid_countdown_takes_no_photo() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0);
    b.reset();
    assert_eq!(b.tick(t0 + secs(5)), None);
    assert_eq!(b.phase(), Phase::Idle);
}
```

- [ ] **Step 2: Run `cargo test session`.** Expected: compile errors.
- [ ] **Step 3: Implement.** Keep the last announced number in `Booth`, cleared whenever a countdown starts. In `ui.rs`: `Phase::Processing` is painted like the old review (the print, or the last photo until it arrives) without "press again"; `Action::Number` is ignored until Task 14.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Commit** — "Session: announce countdown numbers; Procesando replaces the review".

---

### Task 7: Day folders and the yearly cleanup

**Files:**
- Modify: `src/storage.rs`

**Interfaces:**
- Produces:
  - `pub const PRINTS_DIR: &str = "impresiones";`
  - `pub fn day_dir(output_dir: &Path, day: NaiveDate) -> PathBuf` (`output_dir/AAAA-MM-DD`) and `pub fn prints_dir(output_dir: &Path, day: NaiveDate) -> PathBuf` (`…/AAAA-MM-DD/impresiones`).
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum CleanupPlan { Delete(Vec<String>), FutureFolder, AllOld }`
  - `pub fn plan_cleanup(names: &[String], today: NaiveDate) -> CleanupPlan` — a name counts only if it equals its date formatted back with `%Y-%m-%d`. Old: before `today − 12 months` (chrono `checked_sub_months`, which turns Feb 29 into Feb 28). Any counted date after `today` gives `FutureFolder`. When some are old and none of the other counted folders (today's excluded) is recent, `AllOld`. Otherwise `Delete` with the old names, sorted; today's folder never counts.
  - `#[derive(Debug, Clone, PartialEq, Eq, Default)] pub struct CleanupReport { pub deleted: Vec<String>, pub message: Option<String> }`
  - `pub fn clean_old_days(output_dir: &Path, today: NaiveDate) -> CleanupReport` — looks only at directories directly inside `output_dir` (`DirEntry::file_type().is_dir()`, so links are skipped), plans, deletes with `fs::remove_dir_all`, and keeps going when one fails. A missing `output_dir` gives the default report.
  - Messages: `FutureFolder` → `"No se borraron fotos antiguas: hay carpetas con fecha posterior a hoy. Revisa la fecha de la computadora."`; `AllOld` → `"No se borraron fotos antiguas porque todas tienen más de un año. Revisa la fecha de la computadora."`; deleted 1 → `"Se borró 1 carpeta de fotos de hace más de un año."`; deleted n → `"Se borraron {n} carpetas de fotos de hace más de un año."`; each failure adds `" No se pudo borrar {name}: {error}."`; nothing to do → `None`.
  - Existing error texts in Spanish: `"no se pudo crear la carpeta {dir}"`, `"no se pudo crear {path}"`, `"no se pudo escribir {path}"`, `"hay demasiados archivos llamados {base} en {dir}"`, `"no se pueden guardar archivos en {dir}"`.

- [ ] **Step 1: Write the failing tests**

```rust
fn day(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }
fn names(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

#[test]
fn day_folders() {
    let out = Path::new("fotos");
    assert_eq!(day_dir(out, day(2026, 12, 4)), out.join("2026-12-04"));
    assert_eq!(prints_dir(out, day(2026, 12, 4)), out.join("2026-12-04").join("impresiones"));
}

#[test]
fn only_real_dates_count() {
    let list = names(&["2026-11-20", "2025-01-01", "fiesta", "2025-13-01", "2025-1-01", "2025-02-30", "2025-01-01-copia"]);
    assert_eq!(plan_cleanup(&list, day(2026, 12, 4)), CleanupPlan::Delete(names(&["2025-01-01"])));
}

#[test]
fn exactly_twelve_months_is_kept() {
    let list = names(&["2026-11-20", "2025-12-04", "2025-12-03"]);
    assert_eq!(plan_cleanup(&list, day(2026, 12, 4)), CleanupPlan::Delete(names(&["2025-12-03"])));
}

#[test]
fn a_folder_from_the_future_blocks_everything() {
    let list = names(&["2025-01-01", "2026-11-20", "2026-12-05"]);
    assert_eq!(plan_cleanup(&list, day(2026, 12, 4)), CleanupPlan::FutureFolder);
}

#[test]
fn when_everything_is_old_nothing_is_deleted() {
    assert_eq!(plan_cleanup(&names(&["2024-05-01", "2025-01-01"]), day(2026, 12, 4)), CleanupPlan::AllOld);
    assert_eq!(plan_cleanup(&names(&["2026-12-04", "2025-01-01"]), day(2026, 12, 4)), CleanupPlan::AllOld);
}

#[test]
fn todays_folder_never_counts() {
    assert_eq!(plan_cleanup(&names(&["2026-12-04"]), day(2026, 12, 4)), CleanupPlan::Delete(vec![]));
    assert_eq!(plan_cleanup(&[], day(2026, 12, 4)), CleanupPlan::Delete(vec![]));
    let list = names(&["2026-12-04", "2026-11-20", "2025-01-01"]);
    assert_eq!(plan_cleanup(&list, day(2026, 12, 4)), CleanupPlan::Delete(names(&["2025-01-01"])));
}

#[test]
fn leap_days() {
    let list = names(&["2028-01-10", "2027-02-27", "2027-02-28"]);
    assert_eq!(plan_cleanup(&list, day(2028, 2, 29)), CleanupPlan::Delete(names(&["2027-02-27"])));
    let list = names(&["2025-02-10", "2024-02-29"]);
    assert_eq!(plan_cleanup(&list, day(2025, 3, 1)), CleanupPlan::Delete(names(&["2024-02-29"])));
}

#[test]
fn clean_old_days_deletes_only_old_day_folders() {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["2025-01-01", "2026-11-20", "fiesta"] {
        std::fs::create_dir(dir.path().join(folder)).unwrap();
    }
    std::fs::write(dir.path().join("2025-01-01").join("photobooth_1.jpg"), b"x").unwrap();
    std::fs::write(dir.path().join("2024-01-01"), b"a file, not a folder").unwrap();
    let report = clean_old_days(dir.path(), day(2026, 12, 4));
    assert_eq!(report.deleted, ["2025-01-01"]);
    assert_eq!(report.message.as_deref(), Some("Se borró 1 carpeta de fotos de hace más de un año."));
    assert!(!dir.path().join("2025-01-01").exists());
    assert!(dir.path().join("2026-11-20").is_dir() && dir.path().join("fiesta").is_dir());
    assert!(dir.path().join("2024-01-01").is_file());
}

#[test]
fn clean_old_days_explains_a_blocked_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["2025-01-01", "2027-01-01"] {
        std::fs::create_dir(dir.path().join(folder)).unwrap();
    }
    let report = clean_old_days(dir.path(), day(2026, 12, 4));
    assert!(report.deleted.is_empty() && dir.path().join("2025-01-01").is_dir());
    assert!(report.message.unwrap().contains("posterior a hoy"));
}

#[test]
fn several_deleted_folders_use_the_plural() {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["2024-01-01", "2024-06-01", "2025-01-01", "2026-11-20"] {
        std::fs::create_dir(dir.path().join(folder)).unwrap();
    }
    let report = clean_old_days(dir.path(), day(2026, 12, 4));
    assert_eq!(report.message.as_deref(), Some("Se borraron 3 carpetas de fotos de hace más de un año."));
}

#[test]
fn a_missing_photos_folder_needs_no_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(clean_old_days(&dir.path().join("fotos"), day(2026, 12, 4)), CleanupReport::default());
}

```

And change two existing tests instead of adding a new one (no duplicate setup):
- `check_writable_fails_when_path_is_a_file` also asserts that the message contains `"no se pueden guardar archivos en"`.
- `save_into_path_that_is_a_file_fails_with_path_in_message` also asserts that it contains `"no se pudo crear la carpeta"`.

- [ ] **Step 2: Run `cargo test storage`.** Expected: compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Commit** — "Storage: day folders and the yearly cleanup".

---

### Task 8: Where a print goes, and how it is laid on the page

**Files:**
- Modify: `src/print/printer.rs`

**Interfaces:**
- Consumes: `PRINTS_DIR` (Task 7).
- Produces:
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum PrintTarget { Command(Vec<String>), Printer(String), Nowhere }` and `pub fn print_target(command: &[String], printer: Option<&str>) -> PrintTarget` — a non-empty `print_command` wins, then the chosen printer.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Placement { pub rotate: bool, pub x: i32, pub y: i32, pub width: i32, pub height: i32 }` and `pub fn place_on_page(image: (u32, u32), area: (i32, i32)) -> Placement` — rotate when one is landscape and the other is not; scale to fit keeping the shape (sides rounded to the nearest pixel), centered (offsets rounded down).
  - `pub fn bgr_rows(image: &RgbImage, rotate: bool) -> (u32, u32, Vec<u8>)` — width, height and top-down rows of BGR bytes, each row padded with zeros to a multiple of 4; rotated clockwise (`imageops::rotate90`) when asked.
  - `pub fn wide(text: &str) -> Vec<u16>` — UTF-16 with a trailing 0.
  - `pub fn print_error_message(target: &PrintTarget, reason: &str, saved: &Path) -> String` — `Printer(name)`: `"No se pudo imprimir en «{name}»: {reason}. La impresión quedó guardada en {shown}."`; otherwise `"No se pudo imprimir: {reason}. La impresión quedó guardada en {shown}."`, where `{shown}` is `Path::new(PRINTS_DIR).join(file name)`.
  - `pub fn maintenance_args(printer: &str) -> Vec<String>` — `["printui.dll,PrintUIEntry", "/e", "/n", printer]` (Rust's `Command` quotes the name).
  - `pub fn find_maintenance_shortcut(paths: &[PathBuf]) -> Option<PathBuf>` — the first path whose file name contains "ij printer assistant tool" and ends in ".lnk", ignoring case.
  - `send_to_printer` errors in Spanish: `"No se pudo ejecutar el comando de impresión «{program}»"`, `"El comando de impresión «{program}» falló ({status})"`.

- [ ] **Step 1: Write the failing tests** (update `missing_program_is_reported_by_name` and `exit_status_is_checked` only where their messages changed)

```rust
#[test]
fn the_print_command_wins_then_the_chosen_printer() {
    assert_eq!(print_target(&["lp".into()], Some("Canon")), PrintTarget::Command(vec!["lp".into()]));
    assert_eq!(print_target(&[], Some("Canon G1010 series")), PrintTarget::Printer("Canon G1010 series".into()));
    assert_eq!(print_target(&[], None), PrintTarget::Nowhere);
}

#[test]
fn a_portrait_print_fills_a_portrait_page() {
    assert_eq!(place_on_page((1200, 1800), (4800, 7200)), Placement { rotate: false, x: 0, y: 0, width: 4800, height: 7200 });
}

#[test]
fn a_landscape_page_rotates_the_print() {
    assert_eq!(place_on_page((1200, 1800), (7200, 4800)), Placement { rotate: true, x: 0, y: 0, width: 7200, height: 4800 });
}

#[test]
fn other_shapes_are_centered_without_cropping() {
    assert_eq!(place_on_page((1200, 1800), (4760, 7000)), Placement { rotate: false, x: 46, y: 0, width: 4667, height: 7000 });
    assert_eq!(place_on_page((1200, 1800), (4800, 8000)), Placement { rotate: false, x: 0, y: 400, width: 4800, height: 7200 });
}

#[test]
fn bitmap_rows_are_bgr_and_padded_to_four_bytes() {
    let image = RgbImage::from_raw(3, 2, (1..=18).collect()).unwrap();
    assert_eq!(bgr_rows(&image, false), (3, 2, vec![3, 2, 1, 6, 5, 4, 9, 8, 7, 0, 0, 0, 12, 11, 10, 15, 14, 13, 18, 17, 16, 0, 0, 0]));
    assert_eq!(bgr_rows(&image, true), (2, 3, vec![12, 11, 10, 3, 2, 1, 0, 0, 15, 14, 13, 6, 5, 4, 0, 0, 18, 17, 16, 9, 8, 7, 0, 0]));
}

#[test]
fn printer_names_keep_accents_and_spaces() {
    let name = "Impresora Añil (Copia 1)";
    let w = wide(name);
    assert_eq!(w.last(), Some(&0));
    assert_eq!(String::from_utf16(&w[..w.len() - 1]).unwrap(), name);
    assert_eq!(maintenance_args(name), ["printui.dll,PrintUIEntry", "/e", "/n", name]);
}

#[test]
fn print_errors_name_the_printer_and_the_saved_file() {
    let saved = Path::new("fotos").join("2026-12-04").join("impresiones").join("photobooth_20261204_210000_print.jpg");
    let shown = Path::new("impresiones").join("photobooth_20261204_210000_print.jpg").display().to_string();
    let message = print_error_message(&PrintTarget::Printer("Canon G1010 series".into()), "la impresora no respondió", &saved);
    assert_eq!(message, format!("No se pudo imprimir en «Canon G1010 series»: la impresora no respondió. La impresión quedó guardada en {shown}."));
    let message = print_error_message(&PrintTarget::Command(vec!["lp".into()]), "falló", &saved);
    assert!(message.starts_with("No se pudo imprimir: falló.") && message.contains(&shown));
}

#[test]
fn the_maintenance_shortcut_is_found_regardless_of_case() {
    let start = PathBuf::from_iter(["ProgramData", "Microsoft", "Windows", "Start Menu", "Programs", "Canon Utilities"]);
    let paths = vec![start.join("IJ Scan Utility.lnk"), start.join("canon ij printer assistant tool.LNK"), start.join("Léeme.txt")];
    assert_eq!(find_maintenance_shortcut(&paths), Some(paths[1].clone()));
    assert_eq!(find_maintenance_shortcut(&paths[..1]), None);
    assert_eq!(find_maintenance_shortcut(&[start.join("IJ Printer Assistant Tool.exe")]), None);
}
```

- [ ] **Step 2: Run `cargo test printer`.** Expected: compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Commit** — "Printing: target, page placement, bitmap rows, messages".

---

### Task 9: Printing on Windows

**Files:**
- Create: `src/print/windows.rs` (`#[cfg(windows)]`)
- Modify: `src/print/mod.rs`, `src/print/printer.rs`, `Cargo.toml`, `Cargo.lock`

**Interfaces:**
- Consumes: `PrintTarget`, `place_on_page`, `bgr_rows`, `wide`, `maintenance_args`, `find_maintenance_shortcut`, `send_to_printer` (Task 8).
- Produces, in `printer.rs`, on every system:
  - `pub fn installed_printers() -> Vec<String>` — sorted case-insensitively; empty off Windows or on error (logged).
  - `pub fn default_printer() -> Option<String>` — `None` off Windows.
  - `pub fn send_print(target: &PrintTarget, file: &Path, image: &RgbImage) -> anyhow::Result<()>` — `Command`: `send_to_printer`; `Printer(name)`: `windows::print_image(name, &format!("PhotoBooth {file name}"), image)`, and off Windows an error `"imprimir directo solo funciona en Windows"`; `Nowhere`: `Ok(())`.
  - `pub fn open_maintenance(printer: Option<&str>) -> anyhow::Result<()>` — Windows: the Assistant Tool shortcut if found and it opens; otherwise (no shortcut, or opening it failed) `rundll32` with `maintenance_args`, which needs a chosen printer (without one, the error `"elige una impresora"`); if that fails too, its error. Off Windows an error.
  - `pub fn open_folder(dir: &Path) -> anyhow::Result<()>` — creates `dir`, then opens it: Windows with `ShellExecuteW`, macOS `open`, others `xdg-open`.
- Produces, in `windows.rs`: `installed_printers() -> anyhow::Result<Vec<String>>` (`EnumPrintersW(PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS, null, 4, …)` twice: size, then data; `PRINTER_INFO_4W::pPrinterName`), `default_printer() -> Option<String>` (`GetDefaultPrinterW` twice), `print_image(printer: &str, document: &str, image: &RgbImage) -> anyhow::Result<()>`, `open_with_shell(path: &Path) -> anyhow::Result<()>` (`ShellExecuteW(null, "open", path, null, null, SW_SHOWNORMAL)`, success when the result is above 32), `start_menu_shortcuts() -> Vec<PathBuf>` (`.lnk` files up to 4 levels under `%ProgramData%\Microsoft\Windows\Start Menu\Programs` and `%APPDATA%\Microsoft\Windows\Start Menu\Programs`).

`print_image`, in this order, checking every call:
1. `CreateDCW(null, wide(printer), null, null)` (the printer's own default settings); null means `"Windows no encontró la impresora"`.
2. `StartDocW` with `DOCINFOW { cbSize, lpszDocName: wide(document), .. }`, then `StartPage`.
3. `GetDeviceCaps`: `HORZRES`, `VERTRES`, `PHYSICALWIDTH`, `PHYSICALHEIGHT`, `PHYSICALOFFSETX`, `PHYSICALOFFSETY`, `LOGPIXELSX`, `LOGPIXELSY`; log them on one `info!` line.
4. `place_on_page(image.dimensions(), (HORZRES, VERTRES))`, `bgr_rows(image, placement.rotate)`.
5. `SetStretchBltMode(hdc, HALFTONE)`, `SetBrushOrgEx(hdc, 0, 0, null)`, `StretchDIBits` with a `BITMAPINFOHEADER` of 24 bits, `BI_RGB`, negative height (top-down), `DIB_RGB_COLORS`, `SRCCOPY`.
6. `EndPage`, `EndDoc`.

On any failure after `StartDocW`: `AbortDoc`. Always `DeleteDC`. Error texts are plain Spanish and name the step and `GetLastError`, for example `"Windows no pudo enviar la página (StretchDIBits, error 1801)"`. No `unsafe fn`: safe functions with small `unsafe` blocks.

- [ ] **Step 1: Write the failing tests** in `printer.rs`

```rust
#[cfg(not(windows))]
#[test]
fn printing_to_a_printer_needs_windows() {
    let dir = tempfile::tempdir().unwrap();
    let error = send_print(&PrintTarget::Printer("Canon".into()), &dir.path().join("p.jpg"), &RgbImage::new(4, 6)).unwrap_err();
    assert!(format!("{error:#}").contains("Windows"));
    assert!(installed_printers().is_empty() && default_printer().is_none());
    assert!(open_maintenance(Some("Canon")).is_err());
}

#[test]
fn nowhere_prints_nothing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(send_print(&PrintTarget::Nowhere, &dir.path().join("p.jpg"), &RgbImage::new(4, 6)).is_ok());
}

#[cfg(windows)]
#[test]
fn the_printer_list_can_be_read() {
    let printers = installed_printers();
    let mut sorted = printers.clone();
    sorted.sort_by_key(|name| name.to_lowercase());
    assert_eq!(printers, sorted);
    assert!(default_printer().is_none_or(|name| !name.is_empty()));
}
```

- [ ] **Step 2: Run `cargo test printer`.** Expected: compile errors.
- [ ] **Step 3: Implement.** Add `windows-sys` as in Global Constraints and check the lockfile `diff`.
- [ ] **Step 4: Run `cargo test` and clippy here.** Expected: all pass.
- [ ] **Step 5: Type-check the Windows code.** The whole app cannot be checked for Windows here. Copy `src/print/printer.rs` and `src/print/windows.rs` into the scratch crate `/tmp/claude-0/s/590634723599/scratchpad/wincheck/src/` (it has the same `windows-sys` features, `image`, `anyhow` and `log`), with a `lib.rs` that declares them and stubs `crate::storage::PRINTS_DIR`, and run `cargo check --target x86_64-pc-windows-msvc` there. Expected: no errors.
- [ ] **Step 6: Commit** — "Print to the chosen Windows printer with GDI; list printers; open maintenance".
- [ ] **Step 7: Push and wait for CI.** Expected: "Lint and test (windows-latest)" passes.

---

### Task 10: Sounds

**Files:**
- Create: `src/sound.rs`
- Modify: `src/main.rs` (`mod sound;`)

**Interfaces:**
- Produces:
  - `pub const SAMPLE_RATE: u32 = 44_100;`
  - `pub fn tone_wav(frequency: f32, millis: u32, fade_millis: u32) -> Vec<u8>` — 16-bit mono PCM WAV with a 44-byte header; sample `i` of `n` is `round(0.5 × 32767 × gain × sin(2π × frequency × i / SAMPLE_RATE))`, where `gain` rises linearly from 0 over the fade, and falls to 0 at the last sample.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Sound { Beep, Shutter }` with `pub fn wav(self) -> &'static [u8]` — generated once (`OnceLock`): Beep 880 Hz for 150 ms, Shutter 1320 Hz for 300 ms, both with 5 ms fades.
  - `pub fn play(sound: Sound)` — Windows: `PlaySoundW(sound.wav().as_ptr().cast(), null, SND_MEMORY | SND_ASYNC | SND_NODEFAULT)`; a failure is logged at `debug`. Other systems: nothing.

- [ ] **Step 1: Write the failing tests**

```rust
fn u16_at(wav: &[u8], i: usize) -> u16 { u16::from_le_bytes([wav[i], wav[i + 1]]) }
fn u32_at(wav: &[u8], i: usize) -> u32 { u32::from_le_bytes(wav[i..i + 4].try_into().unwrap()) }

#[test]
fn tone_wav_has_a_valid_header_and_length() {
    let wav = tone_wav(880.0, 150, 5);
    assert_eq!(wav.len(), 13_274); // 44 + 6,615 samples × 2 bytes
    assert_eq!((&wav[0..4], u32_at(&wav, 4), &wav[8..16]), (&b"RIFF"[..], 13_266, &b"WAVEfmt "[..]));
    assert_eq!((u32_at(&wav, 16), u16_at(&wav, 20), u16_at(&wav, 22)), (16, 1, 1));
    assert_eq!((u32_at(&wav, 24), u32_at(&wav, 28), u16_at(&wav, 32), u16_at(&wav, 34)), (44_100, 88_200, 2, 16));
    assert_eq!((&wav[36..40], u32_at(&wav, 40)), (&b"data"[..], 13_230));
}

#[test]
fn tones_start_and_end_near_silence_and_are_loud_in_the_middle() {
    let wav = tone_wav(880.0, 150, 5);
    let samples: Vec<i16> = wav[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    assert!(samples[0].unsigned_abs() < 300 && samples[samples.len() - 1].unsigned_abs() < 300);
    assert!(samples.iter().map(|s| s.unsigned_abs()).max().unwrap() > 10_000);
}

#[test]
fn the_photo_sound_is_longer_than_the_beep() {
    assert_eq!((Sound::Beep.wav().len(), Sound::Shutter.wav().len()), (13_274, 26_504));
}
```

- [ ] **Step 2: Run `cargo test sound`.** Expected: compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test` and clippy; type-check `sound.rs` for Windows** in the scratch crate as in Task 9 Step 5. Expected: all pass, no errors.
- [ ] **Step 5: Commit and push** — "Add countdown and photo sounds"; wait for the Windows CI job to pass.

---

### Task 11: Split the screen code

**Files:**
- Move: `src/ui.rs` → `src/ui/mod.rs` (`git mv`)
- Create: `src/ui/booth_screen.rs`

**Interfaces:**
- Produces: the same behavior. `ui/booth_screen.rs` holds what only the guest screen uses: `trigger_allowed`, `crop_uv`, `idle_prompt`, `take_photo`, the booth's painting (`paint` renamed `paint_booth`, `paint_photo`, `paint_shot_number`, `paint_camera_status`) and their tests, as an `impl PhotoboothApp` block plus free functions (a child module can use the parent's private fields). `ui/mod.rs` keeps the app, camera handling, jobs, reports, toasts, banners, input, `fit_rect`, `texture_image`, `set_picture`, the text helpers, `QuitGuard`, `wait_for_jobs` and their tests.

- [ ] **Step 1: Record the test count:** `cargo test 2>&1 | grep 'test result'`.
- [ ] **Step 2: Move the code** (`git mv` first, so history follows the file).
- [ ] **Step 3: Run `cargo test` and clippy.** Expected: the same number of tests pass; no warnings.
- [ ] **Step 4: Commit** — "Split the screen code into ui/mod.rs and ui/booth_screen.rs".

---

### Task 12: The booth screen in Spanish

**Files:**
- Modify: `src/ui/mod.rs`, `src/ui/booth_screen.rs`, `src/camera/mod.rs`, `src/camera/webcam.rs`

**Interfaces:**
- Consumes: `FONT` (Task 4).
- Produces:
  - `idle_prompt(shots)` gives `"Presiona el botón o toca la pantalla para tomar {shots} fotos"`, and `"… para tomar una foto"` for one. The start screen no longer shows the photo folder.
  - `pub fn fonts() -> egui::FontDefinitions` in `ui/mod.rs`: egui's default definitions with `"Crimson Pro"` (`FontData::from_static(FONT)`) inserted first in the `Proportional` family; egui's own fonts stay after it for characters Crimson Pro lacks. `PhotoboothApp::new` calls `cc.egui_ctx.set_fonts(fonts())`, so every text on screen is in Crimson Pro (spec decision 15).

Texts (the spec's table, plus the rest):

| Now | Spanish |
|---|---|
| The camera driver crashed. | El controlador de la cámara falló. |
| The camera stopped sending pictures: {error} | La cámara dejó de enviar imágenes: {error} |
| The camera stopped sending pictures. | La cámara dejó de enviar imágenes. |
| The camera did not start. | La cámara no arrancó. |
| Could not open camera {index}: {error}. Check that it is plugged in and not in use by another app (Zoom, Teams, OBS...). | No se pudo abrir la cámara {index}: {error}. Revisa que esté conectada y que ninguna otra aplicación la esté usando (Zoom, Teams, OBS…). |
| Camera {index} could not start in {format}: {error} | La cámara {index} no arrancó en {format}: {error} |
| Could not list cameras: {error} | No se pudo obtener la lista de cámaras: {error} |
| Camera access was denied. Allow it in System Settings > Privacy & Security > Camera. | Se negó el acceso a la cámara. Permítelo en Configuración del Sistema > Privacidad y seguridad > Cámara. |
| The test pattern is on. Start without --test-pattern to use a camera. | Está activa la imagen de prueba. Abre la app sin --test-pattern para usar una cámara. |
| No other camera found | No se encontró otra cámara |
| Camera {index}: {name}. To start with it next time, set camera_index = {index} in {file}. | Cámara {index}: {name}. Para empezar con ella la próxima vez, pon camera_index = {index} en {file}. |
| Could not take the photo: the camera has no picture | No se pudo tomar la foto: la cámara no tiene imagen |
| Print saved: {file} | Impresión guardada: {file} |
| Print saved: {file}. Sent to the printer. | Impresión guardada: {file}. Enviada a la impresora. |
| Photos are NOT being saved: {reason} | Las fotos NO se están guardando: {reason} |
| could not start saving ({error}) | no se pudo empezar a guardar ({error}) |
| Photo {n} of {total} | Foto {n} de {total} |
| Press Esc again to quit | Presiona Esc otra vez para salir (Task 15 changes it on the booth screen) |
| The camera is not working | La cámara no funciona |
| Is it plugged in? Close other apps that use the camera (Zoom, Teams, OBS...). Press C to try the next camera. | ¿Está conectada? Cierra otras aplicaciones que usen la cámara (Zoom, Teams, OBS…). Presiona C para probar la siguiente cámara. |
| Trying again every few seconds. Press the button to try now. | Se vuelve a intentar cada pocos segundos. Presiona el botón para intentarlo ahora. |
| Starting camera... | Iniciando la cámara… |

`--list-cameras` output and `cli.rs` help stay in English (they are for the terminal, not the screen).

- [ ] **Step 1: Update the tests** that assert these texts (`idle_prompt_counts_the_photos`, the `effective_status` and `shown_status` tests, camera tests that compare reasons) to the Spanish texts, and add:

```rust
#[test]
fn the_screens_use_crimson_pro_first() {
    let fonts = fonts();
    let proportional = &fonts.families[&egui::FontFamily::Proportional];
    assert_eq!(proportional[0], "Crimson Pro");
    assert!(proportional.len() > 1, "egui's fonts stay as fallbacks");
    assert!(fonts.font_data.contains_key("Crimson Pro"));
}
```
- [ ] **Step 2: Run `cargo test`.** Expected: those tests fail with the English texts.
- [ ] **Step 3: Translate, and switch the font.** Remove the `#[allow(dead_code)]` on `FONT` if Task 4 left one and nothing else needs it.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass. `grep -rn '"[A-Z][a-z][^"]*"' src/ui src/camera` shows no English text that reaches the screen.
- [ ] **Step 5: Commit** — "Booth screen and camera messages in Spanish, in Crimson Pro".

---

### Task 13: Saving and printing for the event

**Files:**
- Modify: `src/ui/mod.rs`, `src/ui/booth_screen.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `event_day`, `Background` (Task 2), `Layout::included` (3), `EventText`, `compose_print`, `crop_to_shape` (5), `day_dir`, `prints_dir` (7), `print_target`, `print_error_message`, `send_print` (8, 9).
- Produces:
  - `pub struct EventSetup { pub layout: Arc<Layout>, pub text: EventText, pub printer: Option<String>, pub event_day: NaiveDate, pub background: Background }` with `pub fn default_for(now: NaiveDateTime) -> EventSetup` (included template, no text, no printer, `event_day(now)`, `Background::RedCurtain`). The app holds one; Task 15 builds it from the event screen, and Task 18 paints its background.
  - `PhotoboothApp::new(cc, config, warnings, choice)` (no layout argument; it starts with `EventSetup::default_for(Local::now().naive_local())`).
  - Reports: `PrintReady { session: u64, print: RgbImage, saved: Result<String, String>, sending: bool }` (`sending`: saved and the target is not `Nowhere`) and `Printed { session: u64, result: Result<(), String> }` (`Err` holds the whole `print_error_message`).

Behavior:
- Each photo is `crop_to_shape(frame, layout.photo_shape())`; the session keeps these squares; the captured photo on screen is the square, not mirrored.
- Photos go to `day_dir(output_dir, setup.event_day)`; the print to `prints_dir(…)`.
- The print job: `compose_print(&setup.layout, &photos, &setup.text)`, `save_print`, then `send_print(&print_target(&config.print_command, setup.printer.as_deref()), …)` when the target is not `Nowhere`.
- The startup write check covers the day folder and its `impresiones` (Task 16 moves it to "Comenzar evento").
- Until Task 14, a successful print shows the toast "Impresión guardada: {file}" and a failed one a red toast with the message.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn the_default_setup_uses_the_included_template_and_the_event_day() {
    let setup = EventSetup::default_for(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap().and_hms_opt(3, 0, 0).unwrap());
    assert_eq!(setup.event_day, NaiveDate::from_ymd_opt(2026, 12, 4).unwrap());
    assert_eq!(
        (setup.layout.shots(), setup.text.clone(), setup.printer.clone(), setup.background),
        (3, EventText::default(), None, Background::RedCurtain)
    );
}
```

- [ ] **Step 2: Run `cargo test default_setup`.** Expected: compile error.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Run it headless** (CLAUDE.md recipe, release build, `--test-pattern --windowed`): Space, wait 30 s. Expected in the temporary folder: `fotos/<event day>/photobooth_*_1.jpg` to `_3.jpg` at 1080 × 1080 (`identify`), and `fotos/<event day>/impresiones/photobooth_*_print.jpg` at 1200 × 1800, with no text yet.
- [ ] **Step 6: Commit** — "Save square photos and prints in the event's day folder; print to the event's target".

---

### Task 14: The "Procesando…" screen and the sounds

**Files:**
- Modify: `src/ui/booth_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: `Action`, `processing_left` (Task 6), `Sound`, `play` (10), the reports (13).
- Produces:
  - `pub fn design_scale(screen: Rect) -> f32` — `min(width / 1280, height / 720)` — and `pub fn from_design(screen: Rect, design: Rect) -> Rect` — a rect given in the mockups' 1280 × 720 box, scaled by `design_scale` inside that box centered on the screen (Global Constraints, "The look"). Task 18 uses both.
  - `pub struct ProcessingLayout { pub title: Rect, pub photos: Vec<Rect>, pub print: Rect, pub bar: Rect, pub status: Rect }` and `pub fn processing_layout(screen: Rect, photo_shape: (u32, u32), print_shape: (u32, u32), photos: usize) -> ProcessingLayout` — `Telon-Procesando.dc.html`, in design numbers: title (0, 128, 1280 × 46); the row (96, 200, 800 × 256) split into `photos` equal cells with 16 between them, each photo fitted to `photo_shape` and centered in its cell, in the order taken; the print fitted to `print_shape` and centered in (928, 200, 256 × 384); the bar (96, 486, 800 × 10); the status line (96, 516, 800 × 40).
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum PrintState { Composing, Sending, Printed, Saved, Failed(String) }`
  - `pub struct PrintProgress` with `pub fn new(session: u64) -> PrintProgress` (state `Composing`), `pub fn update(&mut self, session: u64, state: PrintState) -> bool` (false, and nothing changes, for another session), `pub fn state(&self) -> &PrintState`, `pub fn status_text(&self) -> Option<(String, bool)>` (text, is error): `Composing` → `None`; `Sending` → "Enviando a la impresora…"; `Printed` → "¡Listo! Recoge tu foto en la impresora."; `Saved` → "Tu foto quedó guardada."; `Failed(m)` → `(m, true)`.
  - `pub fn sound_for(action: Action) -> Sound` — `Number` → `Beep`, `TakePhoto` → `Shutter`.
  - `pub fn paint_shadowed(painter: &egui::Painter, pos: Pos2, galley: Arc<Galley>, color: Color32, s: f32)` — paints a laid-out text with the text shadow below: the galley in black at 80 % at `pos + (0, 2·s)`, then in `color` at `pos` (`Painter::galley_with_override_text_color`). Every text on the booth screen uses it; Task 18 too.

Behavior:
- `PrintReady` maps to `Failed("No se pudo guardar la impresión: {e}")`, `Sending` or `Saved`; `Printed` to `Printed` or `Failed(message)`.
- A failure shows in the status line while its own session's "Procesando…" is on screen; otherwise (an older session, or after "Procesando…" ended) it shows as a red toast for 8 s. Other reports for an older session change nothing on screen. The success toasts from Task 13 go away.
- Paint `Phase::Processing` as the mockup does, with `s = design_scale(screen)`:
  - "Procesando…" at 46·s, centered in `title`;
  - the session's squares, each with a 2·s gold border inside its rect and a shadow (offset 12·s down, blur 30·s, black at 60 %: `epaint::Shadow` and its `as_shape`);
  - the print once composed, with a shadow (16·s down, blur 40·s, black at 60 %); until then "Preparando tu impresión…" centered in its rect;
  - the bar: a track in ivory at 18 % and, from the left, a gold part `processing_left` of its width (the time left), both with corners of 5·s;
  - the status line at 32·s, centered; errors in `#FF8A80`, a red that reads on the dark backgrounds.
  - Texts are ivory, painted with `paint_shadowed`. The background stays as it is until Task 18.
- Each `Action` plays `sound_for(action)` when `config.sound`, before the photo is taken.

- [ ] **Step 1: Write the failing tests**

```rust
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

fn assert_close(a: Rect, b: Rect) {
    assert!((a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01, "{a:?} != {b:?}");
}

#[test]
fn processing_follows_the_mockup_on_a_1280_by_720_screen() {
    let l = processing_layout(rect(0.0, 0.0, 1280.0, 720.0), (1080, 1080), (1200, 1800), 3);
    assert_eq!(l.photos.len(), 3);
    for (photo, x) in l.photos.iter().zip([96.0, 368.0, 640.0]) {
        assert_close(*photo, rect(x, 200.0, 256.0, 256.0));
    }
    assert_close(l.title, rect(0.0, 128.0, 1280.0, 46.0));
    assert_close(l.print, rect(928.0, 200.0, 256.0, 384.0));
    assert_close(l.bar, rect(96.0, 486.0, 800.0, 10.0));
    assert_close(l.status, rect(96.0, 516.0, 800.0, 40.0));
}

#[test]
fn processing_scales_and_centers_on_other_screens() {
    let wide = processing_layout(rect(0.0, 0.0, 1920.0, 1080.0), (1080, 1080), (1200, 1800), 3);
    assert_close(wide.print, rect(1392.0, 300.0, 384.0, 576.0));
    let square_ish = rect(0.0, 0.0, 1024.0, 768.0);
    let l = processing_layout(square_ish, (1080, 1080), (1200, 1800), 3);
    assert_close(l.photos[0], rect(76.8, 256.0, 204.8, 204.8));
    let mut all = l.photos.clone();
    all.extend([l.title, l.print, l.bar, l.status]);
    assert!(all.iter().all(|r| square_ish.contains_rect(*r)), "{all:?}");
}

#[test]
fn other_photo_shapes_are_fitted_in_equal_cells() {
    let l = processing_layout(rect(0.0, 0.0, 1280.0, 720.0), (400, 300), (1200, 1800), 2);
    assert_close(l.photos[0], rect(121.333, 200.0, 341.333, 256.0));
    assert_close(l.photos[1], rect(529.333, 200.0, 341.333, 256.0));
}

#[test]
fn print_progress_ignores_other_sessions() {
    let mut progress = PrintProgress::new(2);
    assert!(!progress.update(1, PrintState::Failed("vieja".into())));
    assert_eq!((progress.state(), progress.status_text()), (&PrintState::Composing, None));
    assert!(progress.update(2, PrintState::Sending));
    assert_eq!(progress.status_text(), Some(("Enviando a la impresora…".into(), false)));
    progress.update(2, PrintState::Printed);
    assert_eq!(progress.status_text(), Some(("¡Listo! Recoge tu foto en la impresora.".into(), false)));
    progress.update(2, PrintState::Saved);
    assert_eq!(progress.status_text(), Some(("Tu foto quedó guardada.".into(), false)));
    progress.update(2, PrintState::Failed("No se pudo imprimir".into()));
    assert_eq!(progress.status_text(), Some(("No se pudo imprimir".into(), true)));
}

#[test]
fn numbers_beep_and_photos_click() {
    assert_eq!(sound_for(Action::Number(3)), Sound::Beep);
    assert_eq!(sound_for(Action::TakePhoto { shot: 1 }), Sound::Shutter);
}
```

- [ ] **Step 2: Run `cargo test ui`.** Expected: compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Run it headless** (release, `--test-pattern --windowed`): Space, then screenshots at 21 s and 30 s. Expected: three square photos in gold frames with the marker left of center (not mirrored), the print on the right, the bar, "Tu foto quedó guardada."; placed as in `Telon-Procesando.dc.html`; at 30 s the bar is about half; at 42 s the start screen is back.
- [ ] **Step 6: Commit** — "Procesando: show the photos, the print and its state; play sounds".

---

### Task 15: The event screen: template, text, color, preview and start

**Files:**
- Create: `src/ui/event_screen.rs`
- Modify: `src/ui/mod.rs`, `src/ui/booth_screen.rs`

**Interfaces:**
- Consumes: `event_lines`, `TextColor`, `Background`, `suggest_color`, `event_day`, `back_to_event_screen` (Task 2); `Layout::from_file`, `Layout::included`, `template_files`, `template_label`, `decoration_color`, `TEXT_BOXES` (3); `fit_lines`, `missing_chars`, `MIN_READABLE_SIZE` (4); `compose_print`, `EventText` (5); `open_folder` (9); `EventSetup` (13).
- Produces:
  - `pub fn field_warnings(line1: &str, line2: &str, text_box: Slot) -> [Vec<String>; 2]` — per field: `"Estos caracteres no se pueden imprimir: {chars joined with " "}"`, and `"La línea es muy larga; se imprimirá pequeña."` when its fitted size is under `MIN_READABLE_SIZE`. The lines from `fit_lines(&event_lines(line1, line2), text_box)` belong, in order, to the fields that still have text after removing missing characters and trimming.
  - `#[derive(Default)] pub struct Refresh` with `pub fn changed(&mut self)`, `pub fn start(&mut self) -> bool` (true, and the job counts as running, when no preview job runs and the inputs changed since the last one started), `pub fn finished(&mut self)`.
  - `pub fn next_index(current: usize, len: usize, step: i32) -> usize` — moves within `0..len`, without wrapping.
  - `pub const ENTRY_GRACE: Duration = Duration::from_secs(1);` and `pub fn booth_accepts_press(entered_at: Instant, now: Instant) -> bool` (in `booth_screen.rs`).
  - `enum Screen { Event, Booth }` in `mod.rs`; the app starts on `Event`.
  - `pub fn ui_scale(window_px: Vec2) -> f32` in `mod.rs` — `min(width / 1280, height / 720)`, never below 0.5 (a minimized window). Every frame, `PhotoboothApp` computes the window's size in pixels (`ctx.content_rect().size() * ctx.pixels_per_point()`) and, when `ui_scale(size) / ctx.native_pixels_per_point().unwrap_or(1.0)` differs from `ctx.zoom_factor()` by more than 0.001, sets it with `ctx.set_zoom_factor`. Both screens then measure at least 1280 × 720 points, so the mockups' numbers apply as points.

The event screen looks like `Evento.dc.html`. Its numbers are points:
- **Layout:** ground `#1D1316` and ivory text `#F7EEDC`; margins 40 above and below, 48 at the sides. The form fills the left. A column 300 wide sits 48 to its right, holding:
  - the preview, 280 × 420, with a shadow (14 down, blur 36, black at 55 %);
  - under it, the camera view, 120 × 120 with corners 6, and its state at 20 after a dot 12 wide (`#5BBF7A` when the camera is ready).
- **The form:** the title at 40. Then rows, 12 apart, each a label at 21 in a column 190 wide, then 20 before its field.
- **Fields and drop-downs:** 44 high, fill `#2B1E22`, a 1 border `#6E5A3A`, corners 8. Drop-downs are 300 wide with text at 20; text fields are 420 wide with text at 22.
- **Other buttons** ("Abrir carpeta de plantillas", "Mantenimiento de la impresora"): 44 high, no fill, a 1 border `#8C7448`, text at 18.
- **Colors and backgrounds:** round buttons 44 high with corners 22, each a dot 24 wide of its color and the label at 20. The chosen one has a 3 ivory border. Dots:
  - the three text colors, with Gris oscuro's ringed 1 in `#8A8A8A`;
  - Telón rojo `#8E1424`, Confeti `#1C5E5B`, Fuegos artificiales `#1A2350` ringed 1 in `#5A6496`.
- **Notes** at 16 in `#CBBDA9`; warnings in `#E8CD86`; errors in `#FF8A80`.
- **The bottom of the form:** the date and folder lines (Task 16) at 19 in `#E6DACA`. Then the start row:
  - "Comenzar evento": 64 high across the rest of the row, gold `#C7A34F`, text `#1D1316` at 30, corners 10;
  - "Salir": 64 high, no fill, a 1 border `#8C7448`, text at 22.
- The keyboard focus is a 3 outline in `#E8CD86`. The form scrolls if it does not fit.

Top to bottom:
- "Configuración del evento".
- "Plantilla:" drop-down: "Plantilla sin logos (incluida)", then `template_files(config.templates_dir)` shown with `template_label`, re-read on the frame the list opens; next to it "Abrir carpeta de plantillas" (`open_folder` in a job; failure: "No se pudo abrir la carpeta de plantillas: {e}."). Choosing loads the template in a job (`Layout::from_file` or `included`) tagged with a generation number; a result for an older choice is dropped. When loaded, `suggest_color(decoration_color(...))` replaces the color if it gives one. Under the list: "Cargando la plantilla…" or the error.
- "Texto 1era línea:" and "Texto 2da línea:" (`TextEdit::singleline`, `char_limit(40)`), each with its `field_warnings` underneath. The screen opens with the cursor in the first field. Enter in a field only leaves it.
- "Color del texto:" the three colors as round buttons.
- "Fondo:" `Background::ALL` as round buttons with their `label()`, "Telón rojo" first.
- The preview: `compose_print(&layout, &[], &text)` in a job driven by `Refresh` (a change while a job runs is drawn right after it), fitted beside a small live camera view with "Cámara lista", "Iniciando la cámara…" or the failure reason.
- "Comenzar evento", large; disabled while loading ("Espera: se está cargando la plantilla.") or after a failure ("Elige otra plantilla: {reason}"). Pressing it builds `EventSetup { layout, text: EventText { lines: event_lines(line1, line2), color: color.rgb() }, printer: None, event_day: event_day(now), background }` (Task 16 fills the printer), switches to `Booth` and records the time (for `ENTRY_GRACE`) and the wall-clock time of the last activity.
- "Salir" closes the app.
- The existing banners (settings warning, photos not being saved) show on both screens. The camera starts with the app and keeps running on both screens.

Keys:
- Tab moves, Enter and Space press. On a focused (closed) drop-down, ArrowUp and ArrowDown pick the previous or next entry; on a focused color or background button, ArrowLeft and ArrowRight pick the previous or next one in its row (`next_index`; consume the key).
- On the event screen, trigger keys and taps never start sessions, and C, R and F11 work only while `ctx.wants_keyboard_input()` is false. Esc twice closes the app ("Presiona Esc otra vez para salir").
- On the booth screen, Esc twice goes back to the event screen ("Presiona Esc otra vez para volver a la configuración"), resetting the booth and dropping the session; photos being saved keep saving. Presses count only when `booth_accepts_press`, and each started session updates the last activity.
- While the booth is `Idle`, `back_to_event_screen(setup.event_day, last_activity, now)` sends it back to the event screen with both lines emptied and the note "Empezó un nuevo día: escribe el texto del nuevo evento."
- The cursor is visible on the event screen; the booth screen hides it when fullscreen.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn warnings_name_unprintable_characters_and_tiny_lines() {
    let b = TEXT_BOXES[0];
    let [first, second] = field_warnings("Valentina Guadalupe Hernández Rodríguez", "Ana 😀", b);
    assert_eq!(first, ["La línea es muy larga; se imprimirá pequeña."]);
    assert_eq!(second, ["Estos caracteres no se pueden imprimir: 😀"]);
    assert_eq!(field_warnings("Ana", "", b), [Vec::<String>::new(), Vec::new()]);
    assert_eq!(field_warnings("", "Valentina Guadalupe Hernández Rodríguez", b)[1], ["La línea es muy larga; se imprimirá pequeña."]);
}

#[test]
fn previews_run_one_at_a_time_and_always_catch_up() {
    let mut refresh = Refresh::default();
    assert!(!refresh.start()); // nothing changed yet
    refresh.changed();
    assert!(refresh.start());
    assert!(!refresh.start()); // one at a time
    refresh.changed();
    refresh.changed();
    refresh.finished();
    assert!(refresh.start()); // the newest inputs get their own preview
    refresh.finished();
    assert!(!refresh.start());
}

#[test]
fn arrows_move_within_the_list() {
    assert_eq!((next_index(0, 3, -1), next_index(0, 3, 1), next_index(2, 3, 1), next_index(0, 0, 1)), (0, 1, 2, 0));
}

#[test]
fn the_screens_scale_to_the_window() {
    assert_eq!(
        [ui_scale(vec2(1920.0, 1080.0)), ui_scale(vec2(1280.0, 720.0)), ui_scale(vec2(1024.0, 768.0)), ui_scale(vec2(0.0, 0.0))],
        [1.5, 1.0, 0.8, 0.5]
    );
}

#[test]
fn presses_right_after_starting_the_event_are_ignored() {
    let t0 = Instant::now();
    assert!(!booth_accepts_press(t0, t0 + Duration::from_millis(300)));
    assert!(booth_accepts_press(t0, t0 + ENTRY_GRACE));
}
```

- [ ] **Step 2: Run `cargo test ui`.** Expected: compile errors.
- [ ] **Step 3: Implement.** Remove the `#[allow(dead_code)]` of every item this task starts using.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Run it headless** (release, `--test-pattern --windowed`, a `plantillas` folder holding a copy of `assets/print-template.png` recolored orange with ImageMagick: `convert assets/print-template.png -fill '#D57C2F' -opaque '#C7A34F' plantillas/Naranja.png`). Expected: the event screen, laid out and colored as `Evento.dc.html`, with the cursor in the first field; typing "Valentina", Tab, "Mis XV años" updates the preview within about a quarter of a second; choosing "Naranja" switches the color to Naranja; ArrowRight on "Telón rojo" chooses "Confeti"; Tab to "Comenzar evento" and Enter shows the booth screen; Esc twice returns with the text kept; a session's print in `fotos/<day>/impresiones` has both lines in both strips.
- [ ] **Step 6: Commit** — "Add the event screen: template, text, color, preview and start".

---

### Task 16: The event screen: printer, maintenance, date, remembering and cleanup

**Files:**
- Modify: `src/ui/event_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: `LastEvent`, `LAST_EVENT_FILE`, `Background`, `long_date_es` (Task 2); `day_dir`, `prints_dir`, `check_writable`, `clean_old_days` (7); `installed_printers`, `default_printer`, `open_maintenance` (9).
- Produces:
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Choices { pub template: Option<String>, pub color: Option<TextColor>, pub background: Background, pub printer: Option<String>, pub line1: String, pub line2: String, pub restored_text: bool, pub notes: Vec<String> }` — `template` `None`: the included one; `color` `None`: take the template's suggestion (Dorado when there is none); `printer` `None`: "No imprimir".
  - `pub fn initial_choices(last: Option<&LastEvent>, templates: &[String], printers: &[String], default_printer: Option<&str>, today: NaiveDate) -> Choices` — the remembered template if it is in `templates`, otherwise the included one; the remembered color when the remembered template is found or was the included one (a missing template's color is dropped, so the included template suggests one); the remembered background, else `Telón rojo`; the remembered printer if it is in `printers`, a remembered "No imprimir" as is, otherwise `default_printer` if it is in `printers`, otherwise `None`; the lines from `lines_for(today)`. Notes: `"La plantilla «{label}» ya no está en la carpeta de plantillas; se eligió la plantilla incluida."` and `"La impresora «{name}» ya no está instalada; se eligió «{other}»."` (`{other}` is the printer chosen instead, or "No imprimir").
  - `pub fn printer_notice(printers: &[String], command: &[String], windows: bool) -> Option<&'static str>` — a command: "Se usa el comando de impresión de photobooth.toml."; on Windows with no printers: "No hay impresoras instaladas: las impresiones solo se guardarán."; otherwise `None`.
  - `pub fn date_line(day: NaiveDate) -> String` ("Hoy es {long_date_es}") and `pub fn folder_line(output_dir: &Path, day: NaiveDate) -> String` ("Las fotos se guardan en: {day_dir}").

Behavior:
- At startup: `initial_choices(LastEvent::load(Path::new(LAST_EVENT_FILE)).as_ref(), &template_files(…), &installed_printers(), default_printer().as_deref(), event_day(now))`; restored lines show "Texto recuperado del evento de hoy. Cámbialo si es otro evento." under the fields; notes show on the event screen. When `Choices.color` is `Some`, the first load of that template keeps it instead of the suggestion; later template choices suggest as in Task 15.
- "Impresora:" drop-down: the printers, then "No imprimir" (off Windows only "No imprimir"); `printer_notice` under it. On Windows only: "Mantenimiento de la impresora" (`open_maintenance` in a job; failure: "No se pudo abrir el mantenimiento de la impresora: {e}.") and, under it, "Limpieza rápida sin computadora: mantén presionado el botón REANUDAR/CANCELAR de la impresora y suéltalo cuando la luz de alarma parpadee 1 vez."
- Above "Comenzar evento": `date_line` and `folder_line` for `event_day(now)`, with the absolute `output_dir`.
- "Comenzar evento" also: saves `LastEvent`, the background included (a failure is logged), runs `check_writable` on the day folder and its `impresiones` (a failure sets the red banner, shown on both screens), starts `clean_old_days` in a job whose message shows on the event screen and in the log, and puts the chosen printer in `EventSetup`. The startup write check from Task 13 goes away.

- [ ] **Step 1: Write the failing tests**

```rust
fn day(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }
fn last() -> LastEvent {
    LastEvent { template: Some("Boda naranja.png".into()), line1: "Ana".into(), line2: "Luis".into(),
        color: TextColor::Naranja, background: Background::Fireworks, printer: Some("Canon G1010 series".into()), event_day: "2026-12-04".into() }
}
fn strings(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

#[test]
fn everything_is_remembered_on_the_same_event_day() {
    let c = initial_choices(Some(&last()), &strings(&["Boda naranja.png"]), &strings(&["Canon G1010 series", "Microsoft Print to PDF"]), Some("Microsoft Print to PDF"), day(2026, 12, 4));
    assert_eq!(c, Choices { template: Some("Boda naranja.png".into()), color: Some(TextColor::Naranja), background: Background::Fireworks,
        printer: Some("Canon G1010 series".into()), line1: "Ana".into(), line2: "Luis".into(), restored_text: true, notes: vec![] });
}

#[test]
fn the_color_is_remembered_with_the_included_template() {
    let included = LastEvent { template: None, ..last() };
    let c = initial_choices(Some(&included), &[], &strings(&["Canon G1010 series"]), None, day(2026, 12, 4));
    assert_eq!((c.template, c.color, c.notes), (None, Some(TextColor::Naranja), vec![]));
}

#[test]
fn the_next_event_starts_with_empty_lines() {
    let c = initial_choices(Some(&last()), &strings(&["Boda naranja.png"]), &strings(&["Canon G1010 series"]), None, day(2026, 12, 11));
    assert_eq!((c.line1.as_str(), c.line2.as_str(), c.restored_text), ("", "", false));
    assert_eq!((c.template.as_deref(), c.printer.as_deref()), (Some("Boda naranja.png"), Some("Canon G1010 series")));
}

#[test]
fn a_missing_template_falls_back_to_the_included_one_with_a_note() {
    let c = initial_choices(Some(&last()), &[], &strings(&["Canon G1010 series"]), None, day(2026, 12, 4));
    assert_eq!((c.template, c.color), (None, None));
    assert_eq!(c.notes, ["La plantilla «Boda naranja» ya no está en la carpeta de plantillas; se eligió la plantilla incluida."]);
}

#[test]
fn a_missing_printer_falls_back_to_the_default_with_a_note() {
    let renamed = "Canon G1010 series (Copia 1)";
    let c = initial_choices(Some(&last()), &strings(&["Boda naranja.png"]), &strings(&[renamed]), Some(renamed), day(2026, 12, 4));
    assert_eq!(c.printer.as_deref(), Some(renamed));
    assert_eq!(c.notes, [format!("La impresora «Canon G1010 series» ya no está instalada; se eligió «{renamed}».")]);
    let c = initial_choices(Some(&last()), &strings(&["Boda naranja.png"]), &[], None, day(2026, 12, 4));
    assert_eq!(c.printer, None);
    assert_eq!(c.notes, ["La impresora «Canon G1010 series» ya no está instalada; se eligió «No imprimir»."]);
}

#[test]
fn a_remembered_no_printer_stays() {
    let no_printer = LastEvent { printer: None, ..last() };
    let c = initial_choices(Some(&no_printer), &strings(&["Boda naranja.png"]), &strings(&["Canon G1010 series"]), Some("Canon G1010 series"), day(2026, 12, 4));
    assert_eq!((c.printer, c.notes), (None, vec![]));
}

#[test]
fn without_a_last_event_the_defaults_apply() {
    let c = initial_choices(None, &strings(&["Boda naranja.png"]), &strings(&["Canon G1010 series"]), Some("Canon G1010 series"), day(2026, 12, 4));
    assert_eq!(c, Choices { template: None, color: None, background: Background::RedCurtain, printer: Some("Canon G1010 series".into()),
        line1: String::new(), line2: String::new(), restored_text: false, notes: vec![] });
}

#[test]
fn printer_notices() {
    assert_eq!(printer_notice(&[], &strings(&["lp"]), false), Some("Se usa el comando de impresión de photobooth.toml."));
    assert_eq!(printer_notice(&[], &[], true), Some("No hay impresoras instaladas: las impresiones solo se guardarán."));
    assert_eq!(printer_notice(&strings(&["Canon"]), &[], true), None);
    assert_eq!(printer_notice(&[], &[], false), None);
}

#[test]
fn date_and_folder_lines() {
    assert_eq!(date_line(day(2026, 12, 4)), "Hoy es viernes 4 de diciembre de 2026");
    let out = Path::new("fotos");
    assert_eq!(folder_line(out, day(2026, 12, 4)), format!("Las fotos se guardan en: {}", out.join("2026-12-04").display()));
}
```

- [ ] **Step 2: Run `cargo test ui`.** Expected: compile errors.
- [ ] **Step 3: Implement.** Remove the remaining `#[allow(dead_code)]`.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass; the dead-code `grep` from Global Constraints prints nothing.
- [ ] **Step 5: Run it headless** from a temporary folder holding `fotos/<today − 2 years>/old.jpg` and `fotos/<today − 14 days>/` (dates from `date -d`). Expected: "Hoy es …" with today's date, the folder line, "Impresora:" with only "No imprimir". After choosing "Fuegos artificiales" and "Comenzar evento", `ultimo-evento.toml` exists with `background = "fireworks"` and the old folder is gone; Esc twice shows "Se borró 1 carpeta de fotos de hace más de un año."; restarting the app shows the lines again with "Texto recuperado del evento de hoy…" and "Fuegos artificiales" chosen.
- [ ] **Step 6: Commit** — "Event screen: printer, maintenance, date and folder, remembering, cleanup".

---

### Task 17: The three backgrounds

**Files:**
- Create: `src/ui/backdrop.rs`
- Modify: `src/ui/mod.rs` (the module line)

**Interfaces:**
- Consumes: `Background` (Task 2).
- Produces:
  - `pub fn curtain_fabric(width: u32, height: u32, open: f32) -> RgbImage` — `FondoTelon.dc.html`'s `draw()` without the trim, pixel for pixel; `open` 0 is closed, 1 open.
  - `pub fn curtain_trim(screen: Rect, open: f32) -> Vec<Shape>` — its `trim()` as egui shapes, in screen points.
  - `pub fn ground(background: Background) -> ColorImage` — 160 × 90, stretched behind everything:
    - Telón rojo: plain `#2A0509` (shown until its fabric is ready);
    - Confeti: radial, `#1C5E5B` at (0.5 w, 0.42 h) to `#0A2A2C`, with t = (distance − 0.05 h) / (0.72 max(w, h) − 0.05 h), clamped;
    - Fuegos artificiales: vertical, `#050817` at the top, `#0D1433` at 65 %, `#1A2350` at the bottom.
  - `pub struct Confetti` with `pub fn new(seed: u64) -> Confetti`, `pub fn step(&mut self, dt: f32, size: Vec2, festejo: bool)`, `pub fn shapes(&self, origin: Pos2) -> Vec<Shape>`, `pub fn falling(&self) -> usize` and `pub fn bursting(&self) -> usize` — `FondoConfeti.dc.html`'s `piece()`, `step()` and `paint()`.
  - `pub struct Fireworks` with `pub fn new(seed: u64) -> Fireworks`, `pub fn step(&mut self, dt: f32, size: Vec2, festejo: bool)`, `pub fn shapes(&self, origin: Pos2) -> Vec<Shape>`, `pub fn rockets(&self) -> usize`, `pub fn sparks(&self) -> usize`, `pub fn stars(&self) -> usize` and `pub fn launched(&self) -> usize` (rockets sent up so far) — `FondoFuegos.dc.html`'s `launch()`, `explode()`, `step()` and `paint()`.

The mockups' scripts are the reference: port their numbers as they are. Where the port differs from them:
- **The curtain:**
  - The fabric is computed per pixel in `f64` and stored rounded and clamped, as the canvas's `Uint8ClampedArray` does.
  - The grain is `(((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663)) & 255) as f64 / 255.0 - 0.5`.
  - A private `curtain_geometry(width: f32, height: f32, open: f32)` returns the mockup's `e0`, `eT`, `eB`, `yT`, `top`, `depth`, `swag` and `fold` as the fields `e0`, `e_t`, `e_b`, `y_t`, `top`, `depth`, `swag` and `fold`; the fabric and the trim share it.
- **Randomness:** a private splitmix64 generator, seeded by `new(seed)`, replaces `Math.random`.
- **Confetti:**
  - Each step: move the pieces; drop those below `h + 30`; top the falling pieces up to `round(70 × w × h / 921600)` (the first step spreads them over the screen, later ones start above it); then the cannons.
  - The first burst comes 0.4 s after `festejo` turns on, then one every 3.8 s.
- **Fireworks:**
  - The stars are made again whenever `size` changes: `round(140 × w × h / 921600)` of them, in the top 85 %.
  - The first step launches a rocket.
  - A spark's trail is its last 6 positions.
  - The fireworks keep their own clock for the twinkling.
- **Shapes:**
  - A confetti rectangle is a 4-point convex polygon and a dot a 12-point one, rotated and squashed like the canvas transform. A ribbon is a 7-point line.
  - The canvas's "lighter" blending is egui's additive color (`Color32::additive()`). A flash's glow is a mesh fan from its center color to transparent.
  - Rockets, trails and spark dots keep the mockup's widths and alphas.

- [ ] **Step 1: Write the failing tests** (in `backdrop.rs`)

```rust
#[test]
fn the_curtain_matches_the_mockup() {
    // FondoTelon.dc.html's draw() without trim(), run in Node at 320 × 180
    // (/tmp/claude-0/s/590634723599/scratchpad/curtain-ref/fabric.js).
    let closed = curtain_fabric(320, 180, 0.0);
    let open = curtain_fabric(320, 180, 1.0);
    let points = [
        ((10, 4), [164, 52, 64], [164, 52, 64]),
        ((32, 12), [94, 11, 23], [94, 11, 23]),
        ((20, 60), [119, 16, 31], [29, 4, 7]),
        ((299, 60), [35, 4, 8], [12, 2, 3]),
        ((160, 86), [97, 10, 23], [97, 10, 23]),
        ((120, 40), [72, 8, 17], [72, 8, 17]),
        ((160, 175), [35, 4, 9], [35, 4, 9]),
        ((30, 119), [44, 4, 10], [96, 30, 38]),
    ];
    for ((x, y), want_closed, want_open) in points {
        for (image, want) in [(&closed, want_closed), (&open, want_open)] {
            let got = image.get_pixel(x, y).0;
            assert!(got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2), "({x}, {y}): {got:?} vs {want:?}");
        }
    }
}

#[test]
fn the_curtain_opens_to_a_quarter() {
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    let closed = curtain_geometry(1280.0, 720.0, 0.0);
    assert!(close(closed.e_t, 211.2) && close(closed.y_t, 475.2) && close(closed.top, 36.0) && close(closed.swag, 256.0));
    let open = curtain_geometry(1280.0, 720.0, 1.0);
    assert!(close(open.e0, 105.6) && close(open.e_t, 52.8) && close(open.e_b, 80.0));
}

#[test]
fn the_trim_stays_on_the_screen_above_the_stage() {
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
        let s = w / 1280.0;
        for open in [0.0, 1.0] {
            let shapes = curtain_trim(screen, open);
            assert!(!shapes.is_empty());
            for shape in shapes {
                let r = shape.visual_bounding_rect();
                assert!(screen.expand(12.0 * s).contains_rect(r) && r.bottom() < 0.8 * h, "{w}x{h} {open}: {r:?}");
            }
        }
    }
}

#[test]
fn the_grounds_are_the_mockups_colors() {
    let near = |c: Color32, want: [u8; 3]| [c.r(), c.g(), c.b()].iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
    assert!(ground(Background::RedCurtain).pixels.iter().all(|c| near(*c, [0x2A, 0x05, 0x09])));
    let sky = ground(Background::Fireworks);
    assert!(near(sky[(0, 0)], [0x05, 0x08, 0x17]) && near(sky[(80, 58)], [0x0D, 0x14, 0x33]) && near(sky[(0, 89)], [0x1A, 0x23, 0x50]));
    let teal = ground(Background::Confetti);
    assert!(near(teal[(80, 38)], [0x1C, 0x5E, 0x5B]) && teal[(0, 0)].g() < teal[(80, 38)].g());
}

#[test]
fn confetti_keeps_the_same_amount() {
    let (small, big) = (vec2(1280.0, 720.0), vec2(1920.0, 1080.0));
    let mut confetti = Confetti::new(7);
    for _ in 0..600 {
        confetti.step(1.0 / 60.0, small, false);
        assert_eq!(confetti.falling(), 70);
    }
    confetti.step(1.0 / 60.0, big, false);
    assert_eq!(confetti.falling(), 158);
    for _ in 0..1800 {
        confetti.step(1.0 / 60.0, small, false);
    }
    assert_eq!(confetti.falling(), 70); // the extra pieces fell off the smaller screen
}

#[test]
fn the_cannons_fire_four_tenths_of_a_second_into_festejo() {
    let size = vec2(1280.0, 720.0);
    let mut confetti = Confetti::new(7);
    for _ in 0..60 {
        confetti.step(1.0 / 60.0, size, false);
    }
    for _ in 0..7 {
        confetti.step(0.05, size, true);
    }
    assert_eq!(confetti.bursting(), 0);
    confetti.step(0.1, size, true);
    assert_eq!(confetti.bursting(), 90);
}

#[test]
fn stars_follow_the_screen_size() {
    let mut fireworks = Fireworks::new(7);
    for (size, stars) in [(vec2(1280.0, 720.0), 140), (vec2(1920.0, 1080.0), 315), (vec2(1280.0, 720.0), 140)] {
        fireworks.step(1.0 / 60.0, size, false);
        assert_eq!(fireworks.stars(), stars);
    }
}

#[test]
fn the_first_rocket_goes_up_at_once_and_bursts_into_sixty_sparks() {
    let mut fireworks = Fireworks::new(7);
    fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), false);
    assert_eq!((fireworks.launched(), fireworks.rockets()), (1, 1));
    for _ in 0..600 {
        if fireworks.sparks() > 0 {
            break;
        }
        fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), false);
    }
    assert_eq!(fireworks.sparks(), 60);
}

#[test]
fn festejo_launches_at_least_twice_as_often() {
    let launched = |festejo| {
        let mut fireworks = Fireworks::new(7);
        for _ in 0..1200 {
            fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), festejo);
        }
        fireworks.launched()
    };
    assert!(launched(true) >= 2 * launched(false), "{} vs {}", launched(true), launched(false));
}

#[test]
fn the_same_seed_draws_the_same_picture() {
    let size = vec2(1280.0, 720.0);
    let (mut a, mut b) = (Fireworks::new(3), Fireworks::new(3));
    let (mut c, mut d) = (Confetti::new(3), Confetti::new(3));
    for _ in 0..120 {
        a.step(1.0 / 60.0, size, true);
        b.step(1.0 / 60.0, size, true);
        c.step(1.0 / 60.0, size, true);
        d.step(1.0 / 60.0, size, true);
    }
    assert!(!a.shapes(Pos2::ZERO).is_empty() && !c.shapes(Pos2::ZERO).is_empty());
    assert_eq!(a.shapes(Pos2::ZERO), b.shapes(Pos2::ZERO));
    assert_eq!(c.shapes(Pos2::ZERO), d.shapes(Pos2::ZERO));
}
```

- [ ] **Step 2: Run `cargo test ui::backdrop`.** Expected: compile errors.
- [ ] **Step 3: Implement.** The new public items get `#[allow(dead_code)] // used from Task 18`.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Commit** — "Add the three backgrounds: curtain, confetti and fireworks".

---

### Task 18: The booth screen's look

**Files:**
- Modify: `src/session.rs`, `src/ui/booth_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: `Background` (Task 2); `EventSetup` (13); `design_scale`, `from_design`, `processing_layout`, `paint_shadowed` (14); `curtain_fabric`, `curtain_trim`, `ground`, `Confetti`, `Fireworks` (17).
- Produces:
  - `impl Booth { pub fn countdown_left(&self, now: Instant) -> Option<Duration> }` — the time left in the current countdown, `None` in other phases; `countdown_number` uses it.
  - `pub struct BoothLayout { pub frame: Rect, pub caption: Rect, pub dial: Rect }` and `pub fn booth_layout(screen: Rect, photo_shape: (u32, u32)) -> BoothLayout` — `Telon-Inicio.dc.html` and `Telon-Cuenta.dc.html` in design numbers: the camera frame is `photo_shape` fitted and centered in (405, 128, 470 × 470); the caption is (330, 612, 620 × 78); the dial is 300 × 300, centered on the frame.
  - `pub fn ring_left(left: Duration) -> f32` — the part of the countdown ring still shown: full when a number appears, empty when its second ends.
  - `#[derive(Default)] pub struct CurtainCache` with:
    - `pub fn needs_job(&mut self, size: [u32; 2]) -> bool` — remembers `size` as the one wanted; true, and a job counts as running, when no job runs and the curtain for `size` is not made yet;
    - `pub fn finished(&mut self, size: [u32; 2]) -> bool` — true to keep a result made for the wanted size, false to drop one made for an old size;
    - `pub fn ready(&self) -> bool`.

Painting, with `s = design_scale(screen)` (Global Constraints, "The look"):
- **The background,** first, over the whole screen:
  - Telón rojo: the closed fabric, or the open one during "Procesando…", as textures; then `curtain_trim(screen, open)`. One job makes both textures at the screen's size in pixels, when `CurtainCache` says so; until they arrive, the plain ground shows.
  - Confeti and Fuegos artificiales: the ground texture, then the simulation's shapes. The simulation steps each frame, by the frame time (at most 0.05 s), at the screen's size in points, with `festejo` during "Procesando…"; then the app asks for the next frame.
  - The background comes from `EventSetup`; the simulators live with the booth screen.
- **The start:**
  - the camera frame with a shadow (18·s down, blur 50·s, black at 65 %), the live view in it (mirrored, as now) and a 3·s gold border;
  - the prompt at 34·s, centered, from the caption's top.
- **The countdown:** the same frame, and over it the dial:
  - a circle in `rgba(26, 4, 8, 0.58)`;
  - a ring of radius 141/150 of the dial's, 6·s wide: the track gold at 28 %; over it, from the top and clockwise, `ring_left` of a full turn in `#E3C574`, with round ends;
  - the number at 230·s in `#F0D78E`, centered 13·s above the dial's center;
  - "Foto {n} de {total}" at 38·s, 12·s below the caption's top.
- **Captured:** the photo just taken, in the frame, with the flash as now.
- **"Procesando…":** Task 14's painting, over the background.
- The camera's messages, the banners and the toasts keep their places, painted with `paint_shadowed`.

- [ ] **Step 1: Write the failing tests**

```rust
// session.rs
#[test]
fn countdown_left_counts_down() {
    let t0 = Instant::now();
    let mut b = Booth::new(3, Duration::from_secs(5), Duration::from_secs(20));
    assert_eq!(b.countdown_left(t0), None);
    assert!(b.press(t0));
    assert_eq!(b.countdown_left(t0 + Duration::from_millis(1500)), Some(Duration::from_millis(3500)));
    assert_eq!(b.countdown_left(t0 + Duration::from_secs(7)), Some(Duration::ZERO));
}

// booth_screen.rs (rect and assert_close are Task 14's)
#[test]
fn the_ring_empties_during_each_second() {
    let ms = Duration::from_millis;
    assert_eq!(
        [ring_left(ms(5000)), ring_left(ms(4500)), ring_left(ms(4000)), ring_left(ms(250)), ring_left(ms(0))],
        [1.0, 0.5, 1.0, 0.25, 0.0]
    );
}

#[test]
fn the_booth_follows_the_mockup_on_a_1280_by_720_screen() {
    let l = booth_layout(rect(0.0, 0.0, 1280.0, 720.0), (1080, 1080));
    assert_close(l.frame, rect(405.0, 128.0, 470.0, 470.0));
    assert_close(l.caption, rect(330.0, 612.0, 620.0, 78.0));
    assert_close(l.dial, rect(490.0, 213.0, 300.0, 300.0));
}

#[test]
fn the_booth_scales_and_centers_on_other_screens() {
    assert_close(booth_layout(rect(0.0, 0.0, 1920.0, 1080.0), (1080, 1080)).frame, rect(607.5, 192.0, 705.0, 705.0));
    assert_close(booth_layout(rect(0.0, 0.0, 1024.0, 768.0), (1080, 1080)).frame, rect(324.0, 198.4, 376.0, 376.0));
    let wide_photo = booth_layout(rect(0.0, 0.0, 1280.0, 720.0), (400, 300));
    assert_close(wide_photo.frame, rect(405.0, 186.75, 470.0, 352.5));
    assert_close(wide_photo.dial, rect(490.0, 213.0, 300.0, 300.0));
}

#[test]
fn the_curtain_texture_is_made_once_per_size() {
    let mut cache = CurtainCache::default();
    assert!(cache.needs_job([1920, 1080]));
    assert!(!cache.needs_job([1920, 1080])); // one job at a time
    assert!(!cache.needs_job([1280, 720])); // the window changed size while it runs
    assert!(!cache.finished([1920, 1080])); // a result for the old size is dropped
    assert!(!cache.ready());
    assert!(cache.needs_job([1280, 720]));
    assert!(cache.finished([1280, 720]));
    assert!(cache.ready());
    assert!(!cache.needs_job([1280, 720])); // made once
}
```

- [ ] **Step 2: Run `cargo test`.** Expected: compile errors.
- [ ] **Step 3: Implement.** Remove the `#[allow(dead_code)]` markers Task 17 left.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Run it headless** (release, `--test-pattern --windowed`), once per background: on the event screen choose it in "Fondo" with the arrow keys, start the event, and take screenshots of the start (after 5 s, once the curtain is in), the countdown and "Procesando…". Expected: the screens look like the mockups (`Telon-*`, `Confeti-*`, `Fuegos-*`, all at the curtain screens' positions); the ring is part empty in the countdown; "Procesando…" shows the open curtain, the cannons' confetti or more fireworks; consecutive screenshots of confetti and fireworks differ.
- [ ] **Step 6: Commit** — "Booth screen: the backgrounds, the camera frame and the countdown dial".

---

### Task 19: The on-screen keyboard

**Files:**
- Create: `src/ui/keyboard.rs`
- Modify: `src/ui/mod.rs` (the module line), `src/ui/event_screen.rs`

**Interfaces:**
- Consumes: `MAX_LINE_CHARS` (Task 2); the event screen's `line_field`, `text_changed`, `font` and colors (Task 15).
- Produces, in `keyboard.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Key { Char(char), Shift, Accent, Signs, Letters, Delete, Space, Done }` — a `Char` holds the key's plain letter or sign (`'a'`, `'ñ'`, `'?'`); `Shift` is "Mayús", `Accent` "´", `Signs` "123", `Letters` "abc", `Delete` "Borrar", `Space` "espacio", `Done` "Listo".
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Look { Plain, Muted, On, Gold }`.
  - `#[derive(Debug, Clone, PartialEq)] pub struct KeyCap { pub key: Key, pub label: String, pub grow: f32, pub size: f32, pub look: Look }` — one key as drawn: its label now, its share of the row (the mockup's `flex`), its font size and its look.
  - `pub struct Keyboard` with:
    - `pub fn open_for(line: &str) -> Keyboard` — the letters page; Mayús on for one letter when `line` is empty;
    - `pub fn rows(&self) -> [Vec<KeyCap>; 4]`;
    - `pub fn press(&mut self, key: Key, line: &str, selection: Range<usize>, now: Instant) -> Option<(String, usize)>` — `selection` is the field's selection in characters, sorted (start = end for a plain cursor); returns the new line and the cursor's place in characters, or `None` when the line does not change.
  - `pub fn keyboard_panel(screen: Rect) -> Rect` and `pub fn key_rects(panel: Rect, rows: &[Vec<KeyCap>; 4]) -> [Vec<Rect>; 4]`.

The keys (spec decision 16, `Teclado.dc.html`):

| Row | Letters page | Signs page |
|---|---|---|
| 1 | `q w e r t y u i o p` | `1 2 3 4 5 6 7 8 9 0` |
| 2 | `a s d f g h j k l ñ` | `- / : ; ( ) & @ " '` |
| 3 | `Mayús z x c v b n m Borrar` | `Mayús . , ¿ ? ¡ ! # Borrar` |
| 4 | `123 ´ espacio Listo` | `abc ü espacio Listo` |

- `grow` and `size`: letters, digits, signs and ü 1 and 26; Mayús, Borrar, 123 and abc 1.5 and 20; ´ 1 and 30; espacio 5 and 20; Listo 2.5 and 24.
- `look`: Listo `Gold`; espacio `Muted`; Mayús `On` while on for one letter and `Gold` while locked; ´ `On` while on; the rest `Plain`.
- Labels: with Mayús on, letters show in uppercase (ñ → Ñ, ü → Ü); with ´ on, a e i o u show á é í ó ú (Á É Í Ó Ú with Mayús).

`press`:
- A letter, sign or espacio replaces the selection, or goes in at the cursor; the cursor ends after it. When the line would pass `MAX_LINE_CHARS` characters, nothing changes: `None`, and the keyboard's state stays as it was.
- With ´ on, a e i o u type á é í ó ú. Every key but Mayús and ´ itself turns ´ off; ´ toggles it.
- Mayús on for one letter is used up by the next letter, not by digits, signs or espacio; locked, it types uppercase until Mayús is tapped again. Two taps on Mayús within 0.5 s, with no other key between them, lock it; a tap while locked turns it off and never counts as the first of two; any other tap switches between off and on for one letter.
- Borrar deletes the selection, or else the character before the cursor; `None` at the start of the line. When it leaves the line empty and Mayús is off, Mayús turns on for one letter.
- 123 and abc switch pages; Mayús stays as it is. Listo returns `None`: the event screen closes the keyboard.

The panel and the keys, in points (`Teclado.dc.html`): the panel is the bottom 290 of `screen`, across its width; the rows are a block 1000 wide, centered, starting 17 below the panel's top (its 1-point border and 16 of padding); keys 56 tall and 10 apart both ways; each row's width less its gaps is shared out by `grow`. (The mockup's 1-point key borders shift some keys by a point; ignore that.)

Painting:
- The panel: `#140D0F`, a 1-point `#6E5A3A` line along its top, the shadow `0 −12 30` black at 50 %.
- The keys, radius 8, each label in Crimson Pro at its `size`, centered: `Plain` filled `#2B1E22` with a 1-point `#6E5A3A` border and `#F7EEDC` text; `Muted` the same with `#CBBDA9` text; `On` filled `#6E5A3A` with `#F7EEDC` text; `Gold` filled `#C7A34F` with `#1D1316` text and no border.

On the event screen (spec decision 16):
- It opens when "Texto 1era línea" or "Texto 2da línea" is tapped or clicked (`response.clicked()`), for that field: `Keyboard::open_for` with its text. Tapping the other field while it is open opens it again for that one. It never opens by itself, also not when the screen opens with the cursor in the first line.
- It closes with Listo; with a press outside the panel and the two fields, which still does what it lands on; and in any frame in which the real keyboard sends a key press or text (`egui::Event::Key { pressed: true, .. }`, `egui::Event::Text`), whose keys then work as before.
- The panel is an `egui::Area` in `Order::Foreground`, so what lies under it cannot be tapped while it shows. The keys sense clicks only (`Sense::CLICK`, not focusable): Tab never lands on them, and a key acts on its click.
- A key's click: take the field's selection from `egui::text_edit::TextEditState::load` (`cursor.char_range()`, `as_sorted_char_range()`; no range: the end of the line) and call `press`. On `Some((line, cursor))`: store the line, call `text_changed()` (the preview and the warnings update as with a real keyboard), and store the cursor with `set_char_range(Some(CCursorRange::one(CCursor::new(cursor))))`.
- While it is open, the field it types into has the focus: give it back (`request_focus`) after every key and in any frame that lost it (a tap between the keys). egui collapses a field's selection at the start of every frame in which the field lacks the focus, and a click elsewhere takes the focus in that click's frame; the field is drawn before the keyboard, so in a key's click frame the stored selection is still the one the operator sees.

- [ ] **Step 1: Write the failing tests** (in `keyboard.rs`)

```rust
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

fn assert_close(a: Rect, b: Rect) {
    assert!((a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01, "{a:?} vs {b:?}");
}

fn labels(keyboard: &Keyboard) -> Vec<Vec<String>> {
    keyboard.rows().iter().map(|row| row.iter().map(|key| key.label.clone()).collect()).collect()
}

/// Taps `key` with the cursor at the end of `line`, as the event screen would.
fn tap(keyboard: &mut Keyboard, line: &mut String, key: Key, at: Instant) {
    let end = line.chars().count();
    if let Some((typed, cursor)) = keyboard.press(key, line, end..end, at) {
        assert_eq!(cursor, typed.chars().count());
        *line = typed;
    }
}

#[test]
fn the_keyboard_follows_the_mockup() {
    let panel = keyboard_panel(rect(0.0, 0.0, 1280.0, 720.0));
    assert_close(panel, rect(0.0, 430.0, 1280.0, 290.0));
    let keyboard = Keyboard::open_for("Valentina");
    let rows = ["q w e r t y u i o p", "a s d f g h j k l ñ", "Mayús z x c v b n m Borrar", "123 ´ espacio Listo"];
    assert_eq!(labels(&keyboard), rows.map(|row| row.split(' ').map(String::from).collect::<Vec<_>>()));
    let keys = key_rects(panel, &keyboard.rows());
    assert_close(keys[0][0], rect(140.0, 447.0, 91.0, 56.0));
    assert_close(keys[1][9], rect(1049.0, 513.0, 91.0, 56.0));
    assert_close(keys[2][0], rect(140.0, 579.0, 138.0, 56.0));
    assert_close(keys[3][2], rect(402.5, 645.0, 485.0, 56.0));
    assert_close(keys[3][3], rect(897.5, 645.0, 242.5, 56.0));
}

#[test]
fn keys_type_at_the_cursor_and_replace_the_selection() {
    let t0 = Instant::now();
    let mut keyboard = Keyboard::open_for("Mis XV Años");
    // The selection and the cursor count characters: "ñ" is two bytes.
    assert_eq!(keyboard.press(Key::Char('s'), "Mis XV Años", 9..9, t0), Some(("Mis XV Añsos".into(), 10)));
    assert_eq!(keyboard.press(Key::Char('n'), "Mis XV Años", 7..11, t0), Some(("Mis XV n".into(), 8)));
    assert_eq!(keyboard.press(Key::Space, "Años", 0..0, t0), Some((" Años".into(), 1)));
}

#[test]
fn borrar_deletes_the_selection_or_the_character_before_the_cursor() {
    let t0 = Instant::now();
    let mut keyboard = Keyboard::open_for("Años");
    assert_eq!(keyboard.press(Key::Delete, "Años", 2..2, t0), Some(("Aos".into(), 1)));
    assert_eq!(keyboard.press(Key::Delete, "Años", 1..3, t0), Some(("As".into(), 1)));
    assert_eq!(keyboard.press(Key::Delete, "Años", 0..0, t0), None);
}

#[test]
fn a_full_line_takes_no_more() {
    let t0 = Instant::now();
    let full = "a".repeat(40);
    let mut keyboard = Keyboard::open_for(&full);
    assert_eq!(keyboard.press(Key::Char('b'), &full, 40..40, t0), None);
    assert_eq!(keyboard.press(Key::Space, &full, 0..0, t0), None);
    assert_eq!(keyboard.press(Key::Char('b'), &full, 0..1, t0), Some((format!("b{}", "a".repeat(39)), 1)));
}

#[test]
fn an_empty_line_starts_with_a_capital() {
    let t0 = Instant::now();
    let mut keyboard = Keyboard::open_for("");
    assert_eq!(labels(&keyboard)[0][0], "Q");
    let mut line = String::new();
    for key in [Key::Char('m'), Key::Char('i'), Key::Char('s')] {
        tap(&mut keyboard, &mut line, key, t0);
    }
    assert_eq!(line, "Mis");
    for _ in 0..3 {
        tap(&mut keyboard, &mut line, Key::Delete, t0);
    }
    assert_eq!(labels(&keyboard)[0][0], "Q");
}

#[test]
fn mayus_once_for_a_letter_and_twice_quickly_to_stay() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut keyboard = Keyboard::open_for("x");
    let mut line = "x".to_string();
    let mut taps = |keyboard: &mut Keyboard, keys: &[(Key, u64)]| {
        for &(key, ms) in keys {
            tap(keyboard, &mut line, key, at(ms));
        }
    };
    // Once: the next letter, not the space before it.
    taps(&mut keyboard, &[(Key::Shift, 0), (Key::Space, 100), (Key::Char('v'), 200), (Key::Char('v'), 300)]);
    // Twice within 0.5 s: locked until tapped again.
    taps(&mut keyboard, &[(Key::Shift, 1000), (Key::Shift, 1400)]);
    assert_eq!(keyboard.rows()[2][0].look, Look::Gold);
    taps(&mut keyboard, &[(Key::Char('x'), 1500), (Key::Char('v'), 1600)]);
    // Unlocking is never the first of two taps.
    taps(&mut keyboard, &[(Key::Shift, 1700), (Key::Shift, 1800)]);
    assert_eq!(keyboard.rows()[2][0].look, Look::On);
    // Two slow taps: on, then off.
    taps(&mut keyboard, &[(Key::Shift, 4000), (Key::Char('v'), 4100)]);
    // A letter between two taps: twice once.
    taps(&mut keyboard, &[(Key::Shift, 5000), (Key::Char('a'), 5100), (Key::Shift, 5200), (Key::Char('b'), 5300), (Key::Char('c'), 5400)]);
    assert_eq!(line, "x VvXVvABc");
}

#[test]
fn the_accent_key_marks_the_next_vowel() {
    let t0 = Instant::now();
    let mut keyboard = Keyboard::open_for("x");
    let mut line = "x".to_string();
    tap(&mut keyboard, &mut line, Key::Accent, t0);
    assert_eq!((labels(&keyboard)[0][2].as_str(), keyboard.rows()[3][1].look), ("é", Look::On));
    tap(&mut keyboard, &mut line, Key::Char('e'), t0);
    assert_eq!(labels(&keyboard)[0][2], "e");
    // Tapping ´ again cancels it, and so does a key that is not a vowel; Mayús does not.
    for key in [Key::Accent, Key::Accent, Key::Char('a'), Key::Accent, Key::Char('n'), Key::Char('o'), Key::Accent, Key::Shift, Key::Char('u')] {
        tap(&mut keyboard, &mut line, key, t0);
    }
    assert_eq!(line, "xéanoÚ");
}

#[test]
fn the_signs_page_has_the_digits_and_the_signs() {
    let t0 = Instant::now();
    let mut keyboard = Keyboard::open_for("x");
    keyboard.press(Key::Signs, "x", 1..1, t0);
    let rows = keyboard.rows();
    let typed: String = rows.iter().flatten().filter_map(|key| match key.key {
        Key::Char(c) => Some(c),
        _ => None,
    }).collect();
    for c in "0123456789.,:;-/&@#'\"()¡!¿?ü".chars() {
        assert!(typed.contains(c), "{c} is missing");
    }
    assert_eq!(rows[3][0].label, "abc");
    keyboard.press(Key::Letters, "x", 1..1, t0);
    assert_eq!(keyboard.rows()[3][0].label, "123");
}
```

- [ ] **Step 2: Run `cargo test ui::keyboard`.** Expected: compile errors.
- [ ] **Step 3: Implement `keyboard.rs`** and add `mod keyboard;` to `src/ui/mod.rs`.
- [ ] **Step 4: Put it on the event screen** as described above.
- [ ] **Step 5: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 6: Run it headless with the mouse alone** (release, `--test-pattern --windowed`, a fresh temporary folder; `xdotool mousemove X Y click 1` stands for a tap; find the window's place with `xdotool getwindowgeometry` and the keys at the places `the_keyboard_follows_the_mockup` pins). Click "Texto 1era línea": the keyboard shows and the first key reads "Q". Type "Mis XV Años" on it (Mayús twice quickly for "XV"). Expected: the field and the print preview show "Mis XV Años"; the field keeps its outline and cursor while keys are clicked. Click "Listo": the keyboard goes away. Click the field again, then press a real key (`xdotool key a`): the keyboard goes away and the "a" is typed. Click the field again, then click "Confeti" in "Fondo": the keyboard goes away and Confeti is chosen. Keep the screenshots for the PR.
- [ ] **Step 7: Commit** — "Event screen: an on-screen keyboard for the text".

---

### Task 20: Going back by touch, and a button to try another camera

**Files:**
- Modify: `src/ui/booth_screen.rs`, `src/ui/mod.rs`, `src/ui/event_screen.rs`

**Interfaces:**
- Consumes: `design_scale`, `from_design`, `paint_shadowed` (Task 14); `paint_dial`'s ring and the `DIAL` color (Task 18); `leave_booth`, `switch_to_next_camera`, `read_input`, `TRIGGER_KEYS` and `booth_accepts_press` (Tasks 11–15); `outline_button` (Task 15).
- Produces, in `booth_screen.rs`:
  - `pub fn corner_spot(screen: Rect) -> Rect` — the screen's own top-right corner, 120·s × 120·s (`s = design_scale(screen)`).
  - `#[derive(Debug, Clone, Copy, PartialEq)] pub enum Hold { Nothing, Tap, Ring(f32), Ask }` and `#[derive(Default)] pub struct CornerHold` with `pub fn update(&mut self, spot: Rect, pointer: Option<Pos2>, down: bool, pressed: bool, now: Instant) -> Hold` — called once a frame on the booth screen with the pointer's position, whether the primary button is down, and whether it went down this frame.
  - `pub struct QuestionLayout { pub panel: Rect, pub title: Rect, pub back: Rect, pub stay: Rect }` and `pub fn question_layout(screen: Rect) -> QuestionLayout` — `Volver.dc.html` through `from_design`: the panel (280, 241, 720 × 238), the title (330, 283, 620 × 46), "Volver a la configuración" (330, 361, 302 × 72), "Seguir con el evento" (648, 361, 302 × 72).
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Answer { None, Back, Stay }` and `pub fn answer_question(layout: &QuestionLayout, press: Option<Pos2>, guest_button: bool, opened: Instant, now: Instant) -> Answer`.
  - `pub fn camera_button(screen: Rect) -> Rect` — the booth screen's "Probar otra cámara": 300·s × 56·s, centered across, its center at 80 % of the screen's height.

The rules (spec decision 16):
- **The hold** (`CornerHold::update`): a press in the spot starts it. While the button stays down in the spot: `Nothing` up to 1 s, then `Ring((t − 1 s) / 4 s)`, `Ask` once at 5 s, then `Nothing`. Leaving the spot while down cancels it. Lifting before 1 s gives `Tap`; lifting later, or after it was cancelled, gives `Nothing`. A press outside the spot starts nothing.
- **The question** (`answer_question`), in this order: a press on "Volver a la configuración" is `Back`; a press on "Seguir con el evento" or outside the panel is `Stay`; the guest button (a trigger key) is `Stay`; 15 s after it opened, `Stay`; anything else (a press on the title or the panel's margins, no press) is `None`.
- **Input on the booth screen** (`mod.rs`; `read_input` reports the press's position, the pointer, whether it is down, and the trigger keys separately):
  - The pointer starts photos with a press outside the corner spot (and outside the camera button while it shows), or with `Hold::Tap`. Trigger keys work as before.
  - `Hold::Ask` opens the question. While it is open: no photos start and no hold starts; `Back` does what Esc twice does (`leave_booth`); `Stay` closes it; the press or key that answers does nothing else; a session in progress goes on behind it; Esc, C, R and F11 work as before. `leave_booth` closes the question and drops a hold.
  - A press on the camera button, while it shows, does what C does and is not a trigger.
  - While a hold runs or the question is open, ask for the next frame: the ring fills and the question times out without other input.
  - (Settled while building:) while the camera button shows, the toast moves to 90 % of the height, under it; the pointer shows while the question is open, even in fullscreen.
- **The event screen:** "Probar otra cámara" (`outline_button`, text 20, radius 10, 44 tall, as wide as its text plus 56), left-aligned with the camera view, 16 below it. It is always there: a camera that works can still be the wrong one (a laptop's own). Its click does what C does. (Settled while building: a long failure reason pushes the button down to 16 below the text, whose room shrinks by 44 + 16; with warning banners the print preview gets shorter, its height min(420, the aside's height − 200), so the camera view, its status and the button stay inside the aside.)

Painting on the booth screen:
- The camera message: its hint drops "Presiona C para probar la siguiente cámara.", and the line under it becomes "Se vuelve a intentar cada pocos segundos. Toca la pantalla o presiona el botón de las fotos para intentarlo ahora." (on a touchscreen, "el botón" alone reads as the button below it). The button: the dial's circle color `rgba(26, 4, 8, 0.58)`, a 1·s `#8C7448` border, radius 10·s, "Probar otra cámara" in ivory at 24·s with `paint_shadowed`.
- Over everything else, while `Ring(share)`: a disc of radius 52·s in `rgba(26, 4, 8, 0.58)` at the spot's center, and the countdown's ring around it (radius 40·s, 6·s wide, the track gold at 28 %, `share` of a full turn in `#E3C574` from the top, clockwise, round ends). Move the ring out of `paint_dial` into `fn paint_ring(painter: &Painter, center: Pos2, radius: f32, width: f32, share: f32)`, which both call.
- Over everything, while the question is open (`Volver.dc.html`): the screen in `rgba(12, 3, 6, 0.62)`; the panel `#1D1316` with a 2·s `#C7A34F` border, radius 14·s, its shadow 18·s down, blur 50·s, black at 65 %; "¿Volver a la configuración?" at 40·s in ivory, centered in `title`; "Volver a la configuración" outlined like "Salir" (1·s `#8C7448`, radius 10·s, ivory text at 24·s); "Seguir con el evento" filled `#C7A34F`, radius 10·s, `#1D1316` text at 26·s.

- [ ] **Step 1: Write the failing tests** (in `booth_screen.rs`; `rect` and `assert_close` are Task 14's)

```rust
#[test]
fn the_corner_spot_is_the_screens_top_right_corner() {
    assert_close(corner_spot(rect(0.0, 0.0, 1280.0, 720.0)), rect(1160.0, 0.0, 120.0, 120.0));
    assert_close(corner_spot(rect(0.0, 0.0, 1920.0, 1080.0)), rect(1740.0, 0.0, 180.0, 180.0));
    assert_close(corner_spot(rect(0.0, 0.0, 1024.0, 768.0)), rect(928.0, 0.0, 96.0, 96.0));
}

#[test]
fn holding_the_corner_for_five_seconds_asks_once() {
    let (spot, inside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)));
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut hold = CornerHold::default();
    assert_eq!(hold.update(spot, inside, true, true, at(0)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, true, false, at(900)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, true, false, at(3000)), Hold::Ring(0.5));
    assert_eq!(hold.update(spot, inside, true, false, at(5000)), Hold::Ask);
    assert_eq!(hold.update(spot, inside, true, false, at(5100)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, false, false, at(5200)), Hold::Nothing);
}

#[test]
fn a_short_tap_in_the_corner_takes_photos_when_lifted() {
    let (spot, inside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)));
    let t0 = Instant::now();
    let mut hold = CornerHold::default();
    assert_eq!(hold.update(spot, inside, true, true, t0), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, false, false, t0 + Duration::from_millis(400)), Hold::Tap);
    assert_eq!(hold.update(spot, None, false, false, t0 + Duration::from_millis(500)), Hold::Nothing);
}

#[test]
fn lifting_or_leaving_the_corner_early_cancels() {
    let (spot, inside, outside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)), Some(pos2(600.0, 300.0)));
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut hold = CornerHold::default();
    // Lifted after 2 s.
    hold.update(spot, inside, true, true, at(0));
    assert_eq!(hold.update(spot, inside, true, false, at(2000)), Hold::Ring(0.25));
    assert_eq!(hold.update(spot, inside, false, false, at(2100)), Hold::Nothing);
    // Slid out of the corner, and back in.
    hold.update(spot, inside, true, true, at(3000));
    assert_eq!(hold.update(spot, outside, true, false, at(3300)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, true, false, at(9000)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, false, false, at(9100)), Hold::Nothing);
    // Pressed outside the corner.
    assert_eq!(hold.update(spot, outside, true, true, at(10_000)), Hold::Nothing);
    assert_eq!(hold.update(spot, inside, true, false, at(16_000)), Hold::Nothing);
}

#[test]
fn the_question_follows_the_mockup() {
    let l = question_layout(rect(0.0, 0.0, 1280.0, 720.0));
    assert_close(l.panel, rect(280.0, 241.0, 720.0, 238.0));
    assert_close(l.title, rect(330.0, 283.0, 620.0, 46.0));
    assert_close(l.back, rect(330.0, 361.0, 302.0, 72.0));
    assert_close(l.stay, rect(648.0, 361.0, 302.0, 72.0));
    assert_close(question_layout(rect(0.0, 0.0, 1920.0, 1080.0)).panel, rect(420.0, 361.5, 1080.0, 357.0));
}

#[test]
fn the_question_closes_without_photos_unless_the_operator_goes_back() {
    let l = question_layout(rect(0.0, 0.0, 1280.0, 720.0));
    let t0 = Instant::now();
    let answer = |press: Option<Pos2>, button: bool, ms: u64| {
        answer_question(&l, press, button, t0, t0 + Duration::from_millis(ms))
    };
    assert_eq!(answer(Some(pos2(480.0, 397.0)), false, 0), Answer::Back);
    assert_eq!(answer(Some(pos2(800.0, 397.0)), false, 0), Answer::Stay);
    assert_eq!(answer(Some(pos2(100.0, 600.0)), false, 0), Answer::Stay); // outside the panel
    assert_eq!(answer(Some(pos2(640.0, 300.0)), false, 0), Answer::None); // the title
    assert_eq!(answer(None, true, 0), Answer::Stay); // the guest button
    assert_eq!(answer(None, false, 14_900), Answer::None);
    assert_eq!(answer(None, false, 15_000), Answer::Stay);
}

#[test]
fn the_camera_button_sits_under_the_camera_message() {
    assert_close(camera_button(rect(0.0, 0.0, 1280.0, 720.0)), rect(490.0, 548.0, 300.0, 56.0));
    assert_close(camera_button(rect(0.0, 0.0, 1920.0, 1080.0)), rect(735.0, 822.0, 450.0, 84.0));
}
```

- [ ] **Step 2: Run `cargo test ui::booth_screen`.** Expected: compile errors.
- [ ] **Step 3: Implement** the functions, the input and the painting above, and the event screen's button.
- [ ] **Step 4: Run `cargo test` and clippy.** Expected: all pass.
- [ ] **Step 5: Run it headless with the mouse alone** (release, `--test-pattern --windowed`, a fresh temporary folder; a hold is `xdotool mousemove X Y mousedown 1`, `sleep`, `mouseup 1`). Start the event with a click on "Comenzar evento", wait 2 s, then:
  - hold the corner 3 s and take a screenshot: the ring is half full; hold on to 5.5 s: the question shows; lift: it stays;
  - click "Seguir con el evento": it closes, and a screenshot 1 s later shows the start, not "Foto 1 de 3";
  - hold 5.5 s again and press Space: it closes and no countdown starts; hold 5.5 s again and wait 16 s: it closes by itself;
  - hold 2 s and lift, or press in the corner and slide out: nothing happens;
  - click the corner quickly: the countdown starts ("Foto 1 de 3"); after the session, hold 5.5 s and click "Volver a la configuración": the event screen shows.

  Then without `--test-pattern` (no camera here): the event screen shows "Probar otra cámara" under the camera status, and clicking it shows the next-camera message; start the event: the booth's camera message has the button and no "Presiona C…", and clicking it shows the same message and starts no photos. Keep the screenshots for the PR.
- [ ] **Step 6: Commit** — "Touch: hold the corner to go back, and a button to try another camera".

---

### Task 21: The program for the booth, docs and the full check

**Files:**
- Modify: `.github/workflows/ci.yml`, `README.md`, `CLAUDE.md`, `.gitignore`

- [ ] **Step 1: CI download.** In the `test` job, after `cargo test --locked`, two steps with `if: runner.os == 'Windows'`: `cargo build --release --locked`, then `actions/upload-artifact@v7` with `name: photobooth-windows`, `path: target/release/photobooth.exe`, `retention-days: 30`, `if-no-files-found: error`.
- [ ] **Step 2: `.gitignore`:** add `/fotos/`, `/plantillas/` and `/ultimo-evento.toml`.
- [ ] **Step 3: README.md** (English): what the booth does now (event screen, Spanish screens in Crimson Pro on the background chosen for the event — red curtain, confetti or fireworks —, 5 s countdown with beeps, "Procesando…", text on the print, printing to the Canon; a touchscreen alone is enough: the on-screen keyboard, the top-right corner held for 5 seconds to go back, "Probar otra cámara"); getting the program (the latest successful CI run on `main` → Artifacts → `photobooth-windows`; unzip `photobooth.exe` into a fixed folder such as `C:\PhotoBooth`, not Downloads; `fotos`, `plantillas` and `ultimo-evento.toml` appear next to it); first setup of the printer (Canon's driver, 10x15 cm photo paper, borderless, set once in the printer's preferences); the event screen field by field (tapping a text field opens the on-screen keyboard); templates (same layout as the included one; copy PNG or JPEG files into `plantillas`); where photos go and the yearly cleanup (with the clock warning); maintenance (the button, the REANUDAR/CANCELAR hint); settings table from Task 1; troubleshooting (no printers, print errors name the saved file, no sound, wrong date); the list "To check on the real booth" from the spec; development (`cargo test`, fmt, clippy, CI; Linux needs `libclang-dev`; Windows-only code is checked by CI). Remove the `mspaint` advice.
- [ ] **Step 4: CLAUDE.md:** module map (`event.rs`, `sound.rs`, `print/text.rs`, `print/windows.rs`, `ui/mod.rs`, `ui/event_screen.rs`, `ui/booth_screen.rs`, `ui/backdrop.rs`, `ui/keyboard.rs`); the look follows the mockups in `docs/superpowers/specs/2026-12-04-backgrounds/` (positions for 1280 × 720, `ui_scale` zooms the screens); conventions (on-screen text in Spanish with "tú", everything else in English); the headless recipe now starts on the event screen (Tab to "Comenzar evento", Enter) and finds photos in `fotos/<event day>/`, and a mouse click stands for a tap (`xdotool mousemove X Y click 1`; a hold is `mousedown 1`, `sleep`, `mouseup 1`); gotchas: harfrust, skrifa and vello_cpu must stay at the versions egui uses; Windows code can only be built by CI here (`mozjpeg-sys` needs `lib.exe`; the scratch type-check); tests never print; the template is `assets/print-template.png` (drop the "not in the repository yet" note).
- [ ] **Step 5: Verify locally.** `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"`, `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, the lockfile `diff`, and the dead-code `grep`. Expected: all pass; the `grep` and the `diff` print nothing.
- [ ] **Step 6: The full headless walk with the keyboard only** (release build, `--test-pattern --windowed`, fresh temporary folder): the event screen opens with the cursor in "Texto 1era línea"; Space then Enter change nothing but a space that trimming removes (Review Focus 5); type "Valentina", Tab, "Mis XV Años" (if `xdotool` cannot type ñ under Xvfb, use "Anos" and say so); Tab to "Fondo" and ArrowRight to "Confeti"; Tab to "Comenzar evento" and press Enter twice quickly: the booth screen shows and no countdown starts (Review Focus 1); Space: "Foto 1 de 3" and three photos; "Procesando…" with the photos, the print with both lines in both strips and "Tu foto quedó guardada."; back to the start after 20 s. The booth screen shows falling confetti, and the cannons fire during "Procesando…". Files: three 1080 × 1080 photos and one 1200 × 1800 print in `fotos/<event day>/…`, and `ultimo-evento.toml` with `background = "confetti"`. Keep the screenshots for the PR.
- [ ] **Step 7: The full headless walk with the mouse alone** (release build, `--test-pattern --windowed`, fresh temporary folder): click "Texto 1era línea" and type "Valentina" on the on-screen keyboard (the V comes in uppercase by itself), then "Listo"; click "Texto 2da línea" and type "Mis XV Años"; click "Fuegos artificiales" (the keyboard goes away and the choice is made); click "Comenzar evento" twice quickly: the booth screen shows and no countdown starts (Review Focus 1); click: three photos, "Procesando…" with more fireworks, back to the start; hold the corner 5 s: the question; press Space: it closes and no photos start (Review Focus 8); hold it again and click "Volver a la configuración": the event screen, with both lines still there. Keep the screenshots for the PR.
- [ ] **Step 8: Commit and push** — "Windows download in CI; README and CLAUDE.md for the event setup"; wait for CI. Expected: all jobs pass and the Windows run lists the `photobooth-windows` artifact.
