# PhotoBooth ExtraSimple MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Set up the repository as a working Rust photobooth app: live webcam preview, three-photo sessions with countdowns, saved JPEGs, and a 4x6 print laid out on a template with two identical strips, with tests, CI and docs.

**Architecture:** One binary crate. Pure, unit-tested modules (config, session state machine, storage, camera format choice, test pattern, print layout and composition) around two thin shells: a camera worker thread and an eframe (OpenGL) UI. The UI asks the state machine what to do, hands slow work (JPEG encoding, print composition, printing) to background threads, and paints.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), nokhwa 0.10 (input-native), image 0.25 (jpeg), serde + toml 1, clap 4 (derive), chrono 0.4, anyhow, log + env_logger; tempfile for tests.

**Spec:** `docs/superpowers/specs/2026-12-04-photobooth-design.md`

## Global Constraints

- Rust stable, `edition = "2024"`, `rust-version = "1.95"`, `publish = false`.
- `eframe = { version = "0.38", default-features = false, features = ["default_fonts", "glow", "wayland", "x11"] }`; the app runs with `eframe::Renderer::Glow`. No wgpu.
- `nokhwa = { version = "0.10.11", features = ["input-native"] }`.
- Repository text (code, comments, docs, UI copy) in English.
- Config keys and defaults: `camera_index = 0`, `camera_width = 1920`, `camera_height = 1080`, `countdown_seconds = 3` (1 to 10), `review_seconds = 5` (1 to 30), `output_dir = "photos"`, `fullscreen = true`, `mirror_preview = true`, `print_template` (unset = built-in), `print_command = []`. Unknown keys are errors.
- Photos: JPEG quality 90 in `output_dir`, named `photobooth_YYYYMMDD_HHMMSS_N.jpg` (session start, photo number). Prints: JPEG quality 95 in `output_dir/prints`, named `photobooth_YYYYMMDD_HHMMSS_print.jpg`. Clashes get `_2`, `_3`, ...; files are created with create-new semantics, never overwritten; nothing saved or printed is ever mirrored.
- Session: Idle, then for each photo Countdown and Captured (1.5 s), then Review, then Idle. Photos per session = number of photo rows in the template (3 for the owner's). Presses are ignored while a session runs and during the first 1 s of the review. Flash fades over 0.4 s after each capture.
- Template: photo spots are large solid-color rectangles, found automatically; spots at the same height form a row and show the same photo. Built-in template: 1200 x 1800 px, spots 431 x 430 px at x = 83 and 683, y = 15, 461 and 907. Photos are center-cropped to the spot's shape and drawn 2 px past its edges.
- Camera format priority: at least 15 fps, then closest resolution, then MJPEG over YUYV over NV12 over raw RGB/BGR, then frame rate closest to 30.
- Trigger: Space, Enter, Page Down, Page Up, Right arrow, Down arrow (key-down without repeat), primary click or tap. Operator keys: C next camera, F11 fullscreen, Esc twice within 2 s quits, R retries. A failed camera retries by itself every 5 s, and a trigger press on the error screen retries at once.
- A save failure (or a failed startup write check) shows a persistent red banner "Photos are NOT being saved: <reason>" until a save succeeds.
- No LICENSE file: the owner has not chosen one.
- Every commit message ends with the two attribution lines from the session (`Co-Authored-By: ...` and `Claude-Session: ...`).

## Review Focus

1. **Camera missing, busy or unplugged mid-party** → full-screen error with the reason and "press R to retry", never a crash or a frozen last frame. Pinned by the worker tests in Task 5 (`failed_open_reports_reason`, `repeated_errors_mark_camera_failed`).
2. **A template the owner designs differently** (JPEG-compressed, solid white background, a single strip, no gray boxes at all) → spots are still found, or the built-in template is used with an on-screen warning. Pinned by the `detect_slots` and `load_layout` tests in Task 7.
3. **Photo folder not writable** (path is a file, USB stick removed) → persistent red banner naming the path, booth keeps working, nothing overwritten. Pinned by `save_into_path_that_is_a_file_fails_with_path_in_message`, `check_writable_*` and `second_save_with_same_name_gets_suffix` in Task 4.
4. **Config typo, wrong type or out-of-range value** → defaults plus a warning naming the key and file. Pinned by `load_bad_file_warns_and_uses_defaults` in Task 2.
5. **Webcam with an unusual format list** (no 1080p, high resolutions only at low fps, YUYV only, gray only, empty) → still opens with the best usable format, or falls back to the camera's own format. Pinned by the `choose_format` tests in Task 6.

---

## File Structure

```
Cargo.toml                 package, dependencies, dev profile tuning
Cargo.lock                 committed (binary crate)
.gitignore                 /target, /photos, /photobooth.toml
photobooth.example.toml    every key, commented, with its default value
README.md                  what, quick start, controls, config, troubleshooting, dev
CLAUDE.md                  guidance for AI-assisted sessions
.github/workflows/ci.yml   fmt + clippy + test on Linux, Windows, macOS
src/main.rs                module wiring, logging, --list-cameras, run the UI
src/cli.rs                 Args (clap derive)
src/config.rs              Config, validation, load()
src/session.rs             Booth state machine
src/storage.rs             base_name, file_name, save_jpeg, check_writable
src/print/mod.rs           module declarations
src/print/layout.rs        Slot, detect_slots, group_rows, builtin_template, Layout, load_layout
src/print/compose.rs       cover_crop, compose_print
src/print/printer.rs       print_command_args, send_to_printer
src/camera/mod.rs          FrameSource, Frame, CameraStatus, CameraHandle, CameraChoice, CameraEntry, opener_for, next_camera
src/camera/test_pattern.rs TestPattern source, render()
src/camera/format.rs       choose_format()
src/camera/webcam.rs       Webcam source (nokhwa), list_cameras(), macOS permission
src/ui.rs                  PhotoboothApp, fit_rect, trigger_allowed, crop_uv, QuitGuard
```

Unit tests live in a `#[cfg(test)] mod tests` at the bottom of each file. Run everything with `cargo test`.

---

### Task 1: Crate skeleton and command line

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `src/main.rs`, `src/cli.rs`
- Generated: `Cargo.lock`

**Interfaces:**
- Produces: `cli::Args { config: Option<PathBuf>, test_pattern: bool, list_cameras: bool, windowed: bool }` deriving `clap::Parser` and `Debug`; flags `--config <FILE>`, `--test-pattern`, `--list-cameras`, `--windowed`; `#[command(name = "photobooth", version, about = "Extra simple photobooth: plug in a webcam, press a button, get a photo.")]`.

- [ ] **Step 1: Write `Cargo.toml`** with the Global Constraints values, dependencies `anyhow = "1"`, `chrono = { version = "0.4", default-features = false, features = ["clock"] }`, `clap = { version = "4.6", features = ["derive"] }`, `env_logger = "0.11"`, `image = { version = "0.25", default-features = false, features = ["jpeg"] }`, `log = "0.4"`, `serde = { version = "1", features = ["derive"] }`, `toml = "1"`, the eframe and nokhwa lines above, `[dev-dependencies] tempfile = "3"`, and:

```toml
# Camera decoding is slow without optimizations; keep `cargo run` smooth.
[profile.dev.package."*"]
opt-level = 2
```

- [ ] **Step 2: Write `.gitignore`** with `/target`, `/photos/`, `/photobooth.toml`.

- [ ] **Step 3: Write the failing tests in `src/cli.rs`**

```rust
#[test]
fn clap_definition_is_valid() { Args::command().debug_assert(); }

#[test]
fn no_flags_means_defaults() {
    let args = Args::try_parse_from(["photobooth"]).unwrap();
    assert_eq!(args.config, None);
    assert!(!args.test_pattern && !args.list_cameras && !args.windowed);
}

#[test]
fn all_flags_parse() {
    let args = Args::try_parse_from([
        "photobooth", "--config", "party.toml", "--test-pattern", "--list-cameras", "--windowed",
    ]).unwrap();
    assert_eq!(args.config, Some(PathBuf::from("party.toml")));
    assert!(args.test_pattern && args.list_cameras && args.windowed);
}
```

`src/main.rs` for now: `mod cli;` and a `main` that parses `cli::Args` and logs it.

- [ ] **Step 4: Run `cargo test cli`** — expected: compile error (Args not defined).
- [ ] **Step 5: Implement `Args`** with doc comments as the help text (`--config`: "Config file to use (default: photobooth.toml in the current folder, if it exists)"; `--test-pattern`: "Use an animated test image instead of a webcam"; `--list-cameras`: "Print the cameras this computer can see, then exit"; `--windowed`: "Run in a window instead of fullscreen").
- [ ] **Step 6: Run `cargo test cli`** — expected: 3 passed. Run `cargo run -- --help` — expected: the four flags listed.
- [ ] **Step 7: Commit** `Cargo.toml Cargo.lock .gitignore src/` — "Set up Rust crate with command-line flags".

---

### Task 2: Configuration

**Files:**
- Create: `src/config.rs`, `photobooth.example.toml`
- Modify: `src/main.rs` (add `mod config;`)

**Interfaces:**
- Produces:
  - `pub const DEFAULT_FILE_NAME: &str = "photobooth.toml";`
  - `#[derive(Debug, Clone, PartialEq, Eq, Deserialize)] #[serde(default, deny_unknown_fields)] pub struct Config { pub camera_index: u32, pub camera_width: u32, pub camera_height: u32, pub countdown_seconds: u64, pub review_seconds: u64, pub output_dir: PathBuf, pub fullscreen: bool, pub mirror_preview: bool, pub print_template: Option<PathBuf>, pub print_command: Vec<String> }` with `Default` giving the Global Constraints defaults.
  - `impl Config { pub fn from_toml_str(text: &str) -> anyhow::Result<Config>; pub fn validate(&self) -> anyhow::Result<()>; pub fn countdown(&self) -> Duration; pub fn review(&self) -> Duration }`
  - `pub struct LoadedConfig { pub config: Config, pub path: Option<PathBuf>, pub warning: Option<String> }` — `path` is the file the config came from (None when defaults are used).
  - `pub fn load(explicit: Option<&Path>) -> LoadedConfig` — with `None`, reads `DEFAULT_FILE_NAME` from the current folder if it exists (missing is not a warning); with `Some(path)`, a missing file is a warning. Any read, parse or validation problem gives defaults plus a warning that names the file and the problem. Implement through a private `fn load_from(path: &Path, must_exist: bool) -> LoadedConfig` so tests never change the process's current folder.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn defaults_match_design() {
    let c = Config::default();
    assert_eq!((c.camera_index, c.camera_width, c.camera_height), (0, 1920, 1080));
    assert_eq!((c.countdown_seconds, c.review_seconds), (3, 5));
    assert_eq!(c.output_dir, PathBuf::from("photos"));
    assert!(c.fullscreen && c.mirror_preview);
    assert_eq!((c.print_template, c.print_command), (None, vec![]));
}

#[test]
fn empty_file_gives_defaults() { assert_eq!(Config::from_toml_str("").unwrap(), Config::default()); }

#[test]
fn partial_file_overrides_only_given_keys() {
    let c = Config::from_toml_str("countdown_seconds = 5\nfullscreen = false\nprint_command = [\"lp\", \"{file}\"]").unwrap();
    let expected = Config { countdown_seconds: 5, fullscreen: false, print_command: vec!["lp".into(), "{file}".into()], ..Config::default() };
    assert_eq!(c, expected);
}

#[test]
fn unknown_key_is_rejected() {
    let err = Config::from_toml_str("countdown = 5").unwrap_err();
    assert!(format!("{err:#}").contains("countdown"));
}

#[test]
fn wrong_type_is_rejected() { assert!(Config::from_toml_str("countdown_seconds = \"3\"").is_err()); }

#[test]
fn out_of_range_values_are_rejected() {
    for (text, key) in [
        ("countdown_seconds = 0", "countdown_seconds"), ("countdown_seconds = 11", "countdown_seconds"),
        ("review_seconds = 0", "review_seconds"), ("review_seconds = 31", "review_seconds"),
        ("camera_width = 0", "camera_width"), ("camera_height = 0", "camera_height"),
        ("print_command = [\"\"]", "print_command"),
    ] {
        let err = Config::from_toml_str(text).unwrap_err();
        assert!(format!("{err:#}").contains(key), "{text}: {err:#}");
    }
}

#[test]
fn example_file_documents_the_defaults() {
    let text = include_str!("../photobooth.example.toml");
    assert_eq!(Config::from_toml_str(text).unwrap(), Config::default());
}

#[test]
fn durations() {
    let c = Config::default();
    assert_eq!((c.countdown(), c.review()), (Duration::from_secs(3), Duration::from_secs(5)));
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
fn load_bad_file_warns_and_uses_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photobooth.toml");
    std::fs::write(&path, "countdown_seconds = 99").unwrap();
    let loaded = load(Some(&path));
    assert_eq!((loaded.config, loaded.path), (Config::default(), None));
    let warning = loaded.warning.unwrap();
    assert!(warning.contains("countdown_seconds") && warning.contains("photobooth.toml"), "{warning}");
}

#[test]
fn load_good_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photobooth.toml");
    std::fs::write(&path, "review_seconds = 7").unwrap();
    let loaded = load(Some(&path));
    assert_eq!(loaded.config.review_seconds, 7);
    assert_eq!((loaded.path, loaded.warning), (Some(path), None));
}
```

- [ ] **Step 2: Run `cargo test config`** — expected: compile errors (Config not defined).
- [ ] **Step 3: Implement `src/config.rs`.** Validation messages name the key, the allowed range and the value, e.g. `countdown_seconds must be between 1 and 10 (got 99)`; for `print_command`: `print_command: the first item must be the program to run`. Warnings read `Problem with config file <path>: <error>. Using default settings.`
- [ ] **Step 4: Write `photobooth.example.toml`**: a header saying "copy to photobooth.toml in the folder you start the app from"; every key at its default with a one-line comment (`camera_index`: "Which camera to use. Press C in the app, or run `photobooth --list-cameras`, to find the number."; resolution: "Preferred camera resolution; the closest one the camera supports is used."; `print_template` commented out: `# print_template = "assets/print-template.png"` with "Your print design. Photo spots are the large solid-color boxes (like gray boxes). Unset: built-in design."; `print_command = []` with examples `["lp", "{file}"]` (macOS, Linux) and `["mspaint", "/pt", "{file}"]` (Windows)).
- [ ] **Step 5: Run `cargo test config`** — expected: 12 passed.
- [ ] **Step 6: Commit** — "Add config file loading with safe defaults".

---

### Task 3: Session state machine

**Files:**
- Create: `src/session.rs`
- Modify: `src/main.rs` (add `mod session;`)

**Interfaces:**
- Produces:
  - `pub const REVIEW_GRACE: Duration = Duration::from_secs(1);`, `pub const FLASH_DURATION: Duration = Duration::from_millis(400);`, `pub const SHOT_PAUSE: Duration = Duration::from_millis(1500);`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Phase { Idle, Countdown { shot: u32, started_at: Instant }, Captured { shot: u32, started_at: Instant }, Review { started_at: Instant } }` — `shot` counts from 1.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Action { TakePhoto { shot: u32 } }`
  - `pub struct Booth` with `pub fn new(shots: u32, countdown: Duration, review: Duration) -> Booth` (0 shots is treated as 1), `pub fn shots(&self) -> u32`, `pub fn phase(&self) -> Phase`, `pub fn press(&mut self, now: Instant)`, `pub fn tick(&mut self, now: Instant) -> Option<Action>`, `pub fn reset(&mut self)`, `pub fn countdown_number(&self, now: Instant) -> Option<u64>`, `pub fn flash_alpha(&self, now: Instant) -> f32`.

Rules: `press` in Idle, or in Review once `REVIEW_GRACE` has passed, starts `Countdown { shot: 1, started_at: now }`; otherwise it does nothing. `tick` makes at most one transition, stamping the new phase with `now`: a finished countdown becomes `Captured` and returns `Some(TakePhoto { shot })`; a finished `SHOT_PAUSE` becomes the next `Countdown`, or `Review` after the last shot; a finished review becomes Idle. `countdown_number` is the remaining whole seconds rounded up (3, 2, 1), `None` outside a countdown or when nothing remains. `flash_alpha` falls linearly from 1.0 at the start of `Captured` to 0.0 at `FLASH_DURATION`, and is 0.0 in every other phase. Use `saturating_duration_since` for all elapsed times.

- [ ] **Step 1: Write the failing tests** (helpers: `fn booth() -> Booth { Booth::new(3, secs(3), secs(5)) }`, `fn ms(n: u64) -> Duration`, `fn secs(n: u64) -> Duration`)

```rust
#[test] fn starts_idle() { assert_eq!(booth().phase(), Phase::Idle); }

#[test]
fn zero_shots_means_one() { assert_eq!(Booth::new(0, secs(3), secs(5)).shots(), 1); }

#[test]
fn press_in_idle_starts_first_countdown() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0);
    assert_eq!(b.phase(), Phase::Countdown { shot: 1, started_at: t0 });
}

#[test]
fn presses_during_a_session_are_ignored() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0); b.press(t0 + ms(500));
    assert_eq!(b.phase(), Phase::Countdown { shot: 1, started_at: t0 });
    b.tick(t0 + secs(3));
    b.press(t0 + secs(4));
    assert_eq!(b.phase(), Phase::Captured { shot: 1, started_at: t0 + secs(3) });
}

#[test]
fn countdown_numbers() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0);
    for (at, n) in [(0, Some(3)), (1, Some(3)), (999, Some(3)), (1000, Some(2)), (2999, Some(1)), (3000, None)] {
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
    assert_eq!(b.phase(), Phase::Countdown { shot: 2, started_at: t0 + ms(4500) });
    assert_eq!(b.tick(t0 + ms(7500)), Some(Action::TakePhoto { shot: 2 }));
    assert_eq!(b.tick(t0 + secs(9)), None);
    assert_eq!(b.tick(t0 + secs(12)), Some(Action::TakePhoto { shot: 3 }));
    assert_eq!(b.tick(t0 + ms(13500)), None);
    assert_eq!(b.phase(), Phase::Review { started_at: t0 + ms(13500) });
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
    assert_eq!(b.phase(), Phase::Review { started_at: t0 + ms(4500) });
}

#[test]
fn late_tick_still_takes_one_photo() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0);
    assert_eq!(b.tick(t0 + secs(10)), Some(Action::TakePhoto { shot: 1 }));
    assert_eq!(b.phase(), Phase::Captured { shot: 1, started_at: t0 + secs(10) });
}

#[test]
fn press_during_review_grace_is_ignored_then_starts_new_session() {
    let mut b = Booth::new(1, secs(3), secs(5));
    let t0 = Instant::now();
    b.press(t0); b.tick(t0 + secs(3)); b.tick(t0 + ms(4500)); // review starts at 4.5 s
    b.press(t0 + ms(5499));
    assert!(matches!(b.phase(), Phase::Review { .. }));
    b.press(t0 + ms(5500));
    assert_eq!(b.phase(), Phase::Countdown { shot: 1, started_at: t0 + ms(5500) });
}

#[test]
fn reset_returns_to_idle() {
    let (mut b, t0) = (booth(), Instant::now());
    b.press(t0); b.reset();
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
```

- [ ] **Step 2: Run `cargo test session`** — expected: compile errors.
- [ ] **Step 3: Implement `src/session.rs`** to the rules above.
- [ ] **Step 4: Run `cargo test session`** — expected: 11 passed.
- [ ] **Step 5: Commit** — "Add photobooth session state machine".

---

### Task 4: Saving photos

**Files:**
- Create: `src/storage.rs`
- Modify: `src/main.rs` (add `mod storage;`)

**Interfaces:**
- Produces:
  - `pub const PHOTO_QUALITY: u8 = 90;`, `pub const PRINT_QUALITY: u8 = 95;`
  - `pub fn base_name(taken_at: chrono::NaiveDateTime) -> String` → `photobooth_YYYYMMDD_HHMMSS`
  - `pub fn file_name(base: &str, attempt: u32) -> String` → attempt 1: `{base}.jpg`; attempt n ≥ 2: `{base}_{n}.jpg`
  - `pub fn save_jpeg(dir: &Path, base: &str, image: &image::RgbImage, quality: u8) -> anyhow::Result<PathBuf>` — `create_dir_all(dir)`; for attempt in 1..=1000 open `dir/file_name(base, attempt)` with `OpenOptions::new().write(true).create_new(true)`; `AlreadyExists` moves to the next attempt; write through a `BufWriter` with `JpegEncoder::new_with_quality(_, quality)`; if encoding or flushing fails, remove the partial file and return the error. Every error's context names the path involved.
  - `pub fn check_writable(dir: &Path) -> anyhow::Result<()>` — `create_dir_all`, create and remove a probe file `.photobooth-write-test`; errors name the folder.

- [ ] **Step 1: Write the failing tests** (helper: `fn sample() -> RgbImage { RgbImage::from_pixel(64, 48, Rgb([200, 30, 30])) }`)

```rust
#[test]
fn base_name_format() {
    let t = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(15, 30, 7).unwrap();
    assert_eq!(base_name(t), "photobooth_20261204_153007");
}

#[test]
fn file_name_first_and_later_attempts() {
    assert_eq!(file_name("b", 1), "b.jpg");
    assert_eq!(file_name("b", 2), "b_2.jpg");
}

#[test]
fn save_creates_folder_and_writes_decodable_jpeg() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("photos").join("prints");
    let path = save_jpeg(&out, "shot", &sample(), PHOTO_QUALITY).unwrap();
    assert_eq!(path, out.join("shot.jpg"));
    let decoded = image::open(&path).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (64, 48));
}

#[test]
fn second_save_with_same_name_gets_suffix() {
    let dir = tempfile::tempdir().unwrap();
    let first = save_jpeg(dir.path(), "shot", &sample(), PHOTO_QUALITY).unwrap();
    let before = std::fs::read(&first).unwrap();
    let second = save_jpeg(dir.path(), "shot", &RgbImage::new(10, 10), PHOTO_QUALITY).unwrap();
    let third = save_jpeg(dir.path(), "shot", &sample(), PRINT_QUALITY).unwrap();
    assert_eq!(second, dir.path().join("shot_2.jpg"));
    assert_eq!(third, dir.path().join("shot_3.jpg"));
    assert_eq!(std::fs::read(&first).unwrap(), before, "first photo must not be overwritten");
}

#[test]
fn save_into_path_that_is_a_file_fails_with_path_in_message() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("photos");
    std::fs::write(&blocker, "not a folder").unwrap();
    let err = save_jpeg(&blocker, "shot", &sample(), PHOTO_QUALITY).unwrap_err();
    assert!(format!("{err:#}").contains("photos"), "{err:#}");
}

#[test]
fn check_writable_creates_folder_and_leaves_no_probe() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("photos");
    check_writable(&out).unwrap();
    assert!(out.is_dir());
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
}

#[test]
fn check_writable_fails_when_path_is_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("photos");
    std::fs::write(&blocker, "not a folder").unwrap();
    assert!(format!("{:#}", check_writable(&blocker).unwrap_err()).contains("photos"));
}
```

- [ ] **Step 2: Run `cargo test storage`** — expected: compile errors.
- [ ] **Step 3: Implement `src/storage.rs`.**
- [ ] **Step 4: Run `cargo test storage`** — expected: 7 passed.
- [ ] **Step 5: Commit** — "Add photo saving with unique file names".

---

### Task 5: Camera worker and test pattern

**Files:**
- Create: `src/camera/mod.rs`, `src/camera/test_pattern.rs`
- Modify: `src/main.rs` (add `mod camera;`)

**Interfaces:**
- Produces in `camera/mod.rs`:
  - `pub trait FrameSource { fn description(&self) -> String; fn next_frame(&mut self) -> Result<image::RgbImage, String>; }` — `next_frame` blocks until a frame is ready.
  - `pub type SourceOpener = Box<dyn FnOnce() -> Result<Box<dyn FrameSource>, String> + Send + 'static>;`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum CameraStatus { Starting, Running { description: String }, Failed { reason: String } }`
  - `#[derive(Debug, Clone)] pub struct Frame { pub seq: u64, pub image: Arc<image::RgbImage> }`
  - `pub const MAX_CONSECUTIVE_ERRORS: u32 = 20;` and `pub const ERROR_BACKOFF: Duration = Duration::from_millis(50);`
  - `pub struct CameraHandle` with `pub fn start(opener: SourceOpener, notify: impl Fn() + Send + 'static) -> CameraHandle`, `pub fn status(&self) -> CameraStatus`, `pub fn latest_frame(&self) -> Option<Frame>`, `pub fn stop_and_wait(self)`. `Drop` only raises the stop flag (never joins).
- Produces in `camera/test_pattern.rs`:
  - `pub const FRAME_INTERVAL: Duration = Duration::from_millis(33);`
  - `pub fn render(width: u32, height: u32, elapsed: Duration) -> image::RgbImage`
  - `pub struct TestPattern` with `pub fn new(width: u32, height: u32) -> TestPattern`; implements `FrameSource` (description `Test pattern {w}x{h}`; `next_frame` sleeps until the next `FRAME_INTERVAL` tick, then renders).

Worker thread: runs the opener inside the thread (camera objects may not be `Send`); on `Err(reason)` publishes `Failed { reason }`, calls `notify`, exits. On success publishes `Running { description }`, then loops until the stop flag: each `Ok` frame resets the error count, increments `seq` (first frame is 1), stores `Frame`, calls `notify`; each `Err` sleeps `ERROR_BACKOFF`, and after `MAX_CONSECUTIVE_ERRORS` in a row publishes `Failed { reason: format!("The camera stopped sending pictures: {last_error}") }`, notifies and exits. State shared through `Arc<Mutex<_>>`; stop flag is `Arc<AtomicBool>`.

Test pattern image: eight equal vertical bars left to right (white, yellow, cyan, green, magenta, red, blue, black); a dark gray `(64, 64, 64)` vertical band `width / 16` wide whose left edge sweeps across the full width every 4 s (`x = (elapsed mod 4 s) / 4 s × width`); a solid red `(255, 0, 0)` square marker, side `height / 8`, with its top-left corner at `(width * 3 / 10, height / 10)` — inside the centered square that the preview shows, and off-center so mirroring is visible. Build one row and copy it into every row, so it stays fast in debug builds.

- [ ] **Step 1: Write the failing tests.** In `camera/mod.rs`, a `FakeSource { frames_left: Option<u32>, error: &'static str }` that sleeps 1 ms per call, returns 2×2 black frames while `frames_left` allows (None means endless), then `Err(error)`; `fn fake(frames: Option<u32>) -> SourceOpener` (description "fake", error "unplugged"); and `fn wait_until(cond: impl Fn() -> bool) -> bool` polling every 5 ms for up to 5 s.

```rust
#[test]
fn failed_open_reports_reason() {
    let cam = CameraHandle::start(Box::new(|| Err("no camera here".to_string())), || {});
    assert!(wait_until(|| matches!(cam.status(), CameraStatus::Failed { .. })));
    assert_eq!(cam.status(), CameraStatus::Failed { reason: "no camera here".into() });
    assert!(cam.latest_frame().is_none());
}

#[test]
fn frames_are_published_with_increasing_seq() {
    let notified = Arc::new(AtomicUsize::new(0));
    let n = notified.clone();
    let cam = CameraHandle::start(fake(None), move || { n.fetch_add(1, Ordering::SeqCst); });
    assert!(wait_until(|| cam.latest_frame().is_some_and(|f| f.seq >= 3)));
    assert_eq!(cam.status(), CameraStatus::Running { description: "fake".into() });
    let a = cam.latest_frame().unwrap().seq;
    assert!(wait_until(|| cam.latest_frame().unwrap().seq > a));
    assert!(notified.load(Ordering::SeqCst) >= 3);
    cam.stop_and_wait();
}

#[test]
fn repeated_errors_mark_camera_failed() {
    let cam = CameraHandle::start(fake(Some(2)), || {});
    assert!(wait_until(|| matches!(cam.status(), CameraStatus::Failed { .. })));
    let CameraStatus::Failed { reason } = cam.status() else { unreachable!() };
    assert!(reason.contains("unplugged"), "{reason}");
}
```

In `camera/test_pattern.rs`:

```rust
#[test]
fn render_has_requested_size() {
    assert_eq!(render(320, 240, Duration::ZERO).dimensions(), (320, 240));
}

#[test]
fn bars_marker_and_sweep() {
    let img = render(320, 240, Duration::from_secs(2)); // sweep band at x = 160..180
    assert_eq!(img.get_pixel(1, 239).0, [255, 255, 255]);   // first bar
    assert_eq!(img.get_pixel(319, 239).0, [0, 0, 0]);       // last bar
    assert_eq!(img.get_pixel(100, 30).0, [255, 0, 0]);      // marker at x 96..126, y 24..54
    assert_eq!(img.get_pixel(165, 239).0, [64, 64, 64]);    // sweep band
}

#[test]
fn frames_change_over_time() {
    assert_ne!(render(320, 240, Duration::ZERO), render(320, 240, Duration::from_secs(1)));
}
```

- [ ] **Step 2: Run `cargo test camera`** — expected: compile errors.
- [ ] **Step 3: Implement `camera/mod.rs` and `camera/test_pattern.rs`.**
- [ ] **Step 4: Run `cargo test camera`** — expected: 6 passed, finishing in a few seconds.
- [ ] **Step 5: Commit** — "Add camera worker thread and test pattern source".

---

### Task 6: Webcam source, format choice and camera switching

**Files:**
- Create: `src/camera/format.rs`, `src/camera/webcam.rs`
- Modify: `src/camera/mod.rs` (modules, `CameraChoice`, `CameraEntry`, `opener_for`, `next_camera`)

**Interfaces:**
- Consumes: `FrameSource`, `SourceOpener`, `TestPattern::new` (Task 5).
- Produces:
  - `format.rs`: `pub const MIN_SMOOTH_FPS: u32 = 15; pub const TARGET_FPS: u32 = 30; pub fn choose_format(available: &[nokhwa::utils::CameraFormat], width: u32, height: u32) -> Option<CameraFormat>` — candidates are formats in `MJPEG, YUYV, NV12, RAWRGB, RAWBGR` (GRAY is skipped); pick the minimum of the key `(fps < MIN_SMOOTH_FPS, squared distance between resolutions, format rank MJPEG 0 / YUYV 1 / NV12 2 / raw 3, |fps − TARGET_FPS|)`.
  - `mod.rs`: `#[derive(Debug, Clone, PartialEq, Eq)] pub enum CameraChoice { Webcam { index: u32, width: u32, height: u32 }, TestPattern { width: u32, height: u32 } }`; `pub fn opener_for(choice: &CameraChoice) -> SourceOpener`; `#[derive(Debug, Clone, PartialEq, Eq)] pub struct CameraEntry { pub index: u32, pub name: String }`; `pub fn next_camera(cameras: &[CameraEntry], current: u32) -> Option<&CameraEntry>` — the entry after `current` in list order, wrapping around; the first entry when `current` is not listed; `None` for an empty list.
  - `webcam.rs`: `pub struct Webcam` implementing `FrameSource`; `pub fn open(index: u32, width: u32, height: u32) -> Result<Webcam, String>`; `pub fn list_cameras() -> Result<Vec<CameraEntry>, String>` (entries whose index is not a number are skipped).

`Webcam::open`: (1) on macOS only, make sure camera permission is granted: if `nokhwa::nokhwa_check()` is false, call `nokhwa::nokhwa_initialize` with a callback that sends the result on a channel, wait up to 60 s, and on denial return "Camera access was denied. Allow it in System Settings > Privacy & Security > Camera."; `list_cameras` does the same first. (2) `Camera::new(CameraIndex::Index(index), RequestedFormat::new::<RgbFormat>(RequestedFormatType::None))`. (3) `choose_format(&camera.compatible_camera_formats().unwrap_or_default(), width, height)`; if it returns a format, request it with `RequestedFormatType::Exact`; if listing or requesting fails, log a warning and keep the camera's own format. Do not use `RequestedFormatType::Closest`: it fails whenever the exact resolution is missing. (4) `open_stream()`. (5) Description: `"{human name}: {camera.camera_format()}"`, also logged at info level. Open errors read `Could not open camera {index}: {error}. Check that it is plugged in and not in use by another app (Zoom, Teams, OBS...).` `next_frame` is `frame()` then `decode_image::<RgbFormat>()`, errors stringified. `Drop` calls `stop_stream()` and ignores the result.

- [ ] **Step 1: Write the failing tests.** In `format.rs` (helper `fn f(w: u32, h: u32, ff: FrameFormat, fps: u32) -> CameraFormat`):

```rust
#[test] fn empty_list_gives_none() { assert_eq!(choose_format(&[], 1920, 1080), None); }

#[test]
fn gray_only_gives_none() { assert_eq!(choose_format(&[f(1920, 1080, FrameFormat::GRAY, 30)], 1920, 1080), None); }

#[test]
fn exact_match_wins() {
    let list = [f(1920, 1080, YUYV, 5), f(1920, 1080, MJPEG, 30), f(1280, 720, MJPEG, 30)];
    assert_eq!(choose_format(&list, 1920, 1080), Some(f(1920, 1080, MJPEG, 30)));
}

#[test]
fn closest_resolution_when_exact_is_missing() {
    let list = [f(640, 480, MJPEG, 30), f(1280, 720, MJPEG, 30)];
    assert_eq!(choose_format(&list, 1920, 1080), Some(f(1280, 720, MJPEG, 30)));
}

#[test]
fn smooth_frame_rate_beats_resolution() {
    let list = [f(1920, 1080, YUYV, 5), f(1280, 720, MJPEG, 30)];
    assert_eq!(choose_format(&list, 1920, 1080), Some(f(1280, 720, MJPEG, 30)));
}

#[test]
fn slow_formats_are_used_when_nothing_is_smooth() {
    let list = [f(640, 480, YUYV, 10), f(1920, 1080, YUYV, 5)];
    assert_eq!(choose_format(&list, 1920, 1080), Some(f(1920, 1080, YUYV, 5)));
}

#[test]
fn prefers_mjpeg_then_fps_near_30() {
    let list = [f(1920, 1080, YUYV, 30), f(1920, 1080, MJPEG, 60), f(1920, 1080, MJPEG, 30), f(1920, 1080, MJPEG, 15)];
    assert_eq!(choose_format(&list, 1920, 1080), Some(f(1920, 1080, MJPEG, 30)));
}
```

In `mod.rs` (helper `fn cams(ix: &[u32]) -> Vec<CameraEntry>` naming each `cam{i}`):

```rust
#[test]
fn next_camera_cycles_and_wraps() {
    let list = cams(&[0, 2, 4]);
    assert_eq!(next_camera(&list, 0).unwrap().index, 2);
    assert_eq!(next_camera(&list, 4).unwrap().index, 0);
    assert_eq!(next_camera(&list, 7).unwrap().index, 0);
    assert_eq!(next_camera(&[], 0), None);
}
```

- [ ] **Step 2: Run `cargo test camera`** — expected: compile errors.
- [ ] **Step 3: Implement `format.rs`, `webcam.rs`, and the `mod.rs` additions.**
- [ ] **Step 4: Run `cargo test`** — expected: all tests pass (8 new). Run `cargo clippy --all-targets -- -D warnings` — expected: clean.
- [ ] **Step 5: Commit** — "Add webcam source with robust format selection".

---

### Task 7: Print template and photo spots

**Files:**
- Create: `src/print/mod.rs` (`pub mod compose; pub mod layout; pub mod printer;` — add `compose` and `printer` in Task 8), `src/print/layout.rs`
- Modify: `src/main.rs` (add `mod print;`)

**Interfaces:**
- Produces in `print/layout.rs`:
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Slot { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }`
  - `pub const BUILTIN_SIZE: (u32, u32) = (1200, 1800);` and `pub const BUILTIN_SLOTS: [Slot; 6]` — 431 × 430 at x 83 and 683, y 15, 461, 907, listed row by row, left then right.
  - `pub fn builtin_template() -> image::RgbImage` — near-white background `(246, 246, 246)`; spots filled with `(160, 163, 166)`; a dotted cut line at x = 599..601 (2 px wide, 6 px dash every 12 px, color `(120, 120, 120)`, deliberately far from the spot gray); per strip two gold `(201, 162, 74)` lines 3 px thick: y = 1372 from strip x 100 to 497 and y = 1565 from strip x 126 to 470 (strip x is relative to the strip's left edge, 0 or 600).
  - `pub fn detect_slots(template: &image::RgbImage) -> Vec<Slot>` — sorted by `(y, x)`.
  - `pub fn group_rows(slots: &[Slot]) -> Vec<Vec<Slot>>` — two spots share a row when their vertical centers differ by less than half the smaller height; rows top to bottom, spots left to right.
  - `#[derive(Debug, Clone)] pub struct Layout { pub template: image::RgbImage, pub rows: Vec<Vec<Slot>> }` with `pub fn from_template(template: RgbImage) -> anyhow::Result<Layout>` (error "no photo spots found" when detection is empty), `pub fn builtin() -> Layout`, `pub fn shots(&self) -> u32` (number of rows), `pub fn slot_aspect(&self) -> f32` (width / height of the first spot).
  - `pub fn load_layout(path: Option<&Path>) -> (Layout, Option<String>)` — `None`: built-in, no warning. `Some(path)`: open with `image::open(..)?.to_rgb8()` (enable the `png` feature of `image` in `Cargo.toml`), then `from_template`; on any error, built-in plus `Problem with print template <path>: <error>. Using the built-in template.`

Detection (the tests do not pin these steps, so follow them): quantize every pixel to 5 bits per channel and count; the candidates are the up to 4 most common buckets holding at least 1% of the pixels, each represented by the mean color of its pixels. For each candidate, mask the pixels within 12 of it on every channel and find 4-connected components with an iterative flood fill (explicit stack, visited bitmap). Keep components whose bounding box covers at least 1% and at most 80% of the image (a page-sized region is background, not a spot) and whose pixel count is at least 90% of the bounding box. The answer is the candidate with the most kept components (ties: larger total area); return their bounding boxes.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn builtin_template_has_the_owners_geometry() {
    let t = builtin_template();
    assert_eq!(t.dimensions(), BUILTIN_SIZE);
    let s = BUILTIN_SLOTS[0];
    assert_eq!(s, Slot { x: 83, y: 15, width: 431, height: 430 });
    assert_eq!(t.get_pixel(s.x + 10, s.y + 10).0, [160, 163, 166]);
}

#[test]
fn detects_builtin_spots_exactly() {
    assert_eq!(detect_slots(&builtin_template()), BUILTIN_SLOTS.to_vec());
}

#[test]
fn detects_spots_after_jpeg_compression() {
    let mut bytes = Vec::new();
    builtin_template().write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 85)).unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap().to_rgb8();
    let found = detect_slots(&decoded);
    assert_eq!(found.len(), 6);
    for (got, want) in found.iter().zip(BUILTIN_SLOTS) {
        for (a, b) in [(got.x, want.x), (got.y, want.y), (got.width, want.width), (got.height, want.height)] {
            assert!(a.abs_diff(b) <= 2, "{got:?} vs {want:?}");
        }
    }
}

#[test]
fn detects_spots_on_a_solid_background() {
    let mut t = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
    for y in 100..300 { for x in 50..250 { t.put_pixel(x, y, Rgb([90, 90, 90])); } }
    for y in 400..600 { for x in 50..250 { t.put_pixel(x, y, Rgb([90, 90, 90])); } }
    assert_eq!(detect_slots(&t), vec![
        Slot { x: 50, y: 100, width: 200, height: 200 },
        Slot { x: 50, y: 400, width: 200, height: 200 },
    ]);
}

#[test]
fn no_spots_on_a_plain_image() {
    assert!(detect_slots(&RgbImage::from_pixel(300, 300, Rgb([255, 255, 255]))).is_empty());
}

#[test]
fn rows_group_spots_at_the_same_height() {
    let rows = group_rows(&BUILTIN_SLOTS);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.len() == 2 && r[0].x < r[1].x));
    assert!(rows[0][0].y < rows[1][0].y && rows[1][0].y < rows[2][0].y);
}

#[test]
fn builtin_layout_takes_three_square_photos() {
    let layout = Layout::builtin();
    assert_eq!(layout.shots(), 3);
    assert!((layout.slot_aspect() - 431.0 / 430.0).abs() < 1e-4);
}

#[test]
fn load_layout_falls_back_with_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.png");
    RgbImage::from_pixel(100, 100, Rgb([255, 255, 255])).save(&plain).unwrap();
    for path in [dir.path().join("missing.png"), plain] {
        let (layout, warning) = load_layout(Some(&path));
        assert_eq!(layout.shots(), 3);
        assert!(warning.unwrap().contains(path.file_name().unwrap().to_str().unwrap()));
    }
    assert!(load_layout(None).1.is_none());
}

#[test]
fn load_layout_reads_a_custom_template() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("one-strip.png");
    let mut t = RgbImage::from_pixel(600, 1800, Rgb([240, 240, 240]));
    for (y0, y1) in [(20, 420), (440, 840)] { for y in y0..y1 { for x in 40..560 { t.put_pixel(x, y, Rgb([128, 128, 128])); } } }
    t.save(&path).unwrap();
    let (layout, warning) = load_layout(Some(&path));
    assert_eq!((layout.shots(), warning), (2, None));
}
```

- [ ] **Step 2: Run `cargo test print`** — expected: compile errors.
- [ ] **Step 3: Implement `print/layout.rs`** (and add `png` to the `image` features).
- [ ] **Step 4: Run `cargo test print`** — expected: 9 passed.
- [ ] **Step 5: Commit** — "Add print template with automatic photo spot detection".

---

### Task 8: Composing and printing

**Files:**
- Create: `src/print/compose.rs`, `src/print/printer.rs`
- Modify: `src/print/mod.rs`

**Interfaces:**
- Consumes: `Slot`, `Layout`, `BUILTIN_SLOTS` (Task 7).
- Produces:
  - `compose.rs`: `pub const SLOT_BLEED: u32 = 2;`; `pub fn cover_crop(src_width: u32, src_height: u32, dst_width: u32, dst_height: u32) -> (u32, u32, u32, u32)` — `(x, y, w, h)` of the largest centered region of the source with the destination's aspect ratio, rounding the computed side to the nearest pixel and never exceeding the source; `pub fn compose_print(layout: &Layout, shots: &[image::RgbImage]) -> image::RgbImage` — copy of the template; row `i` gets `shots[i]` in every spot of the row (rows without a shot keep the template); each spot is grown by `SLOT_BLEED` on every side (clamped to the page), the shot is `cover_crop`ped to that size, resized with `FilterType::CatmullRom` and pasted.
  - `printer.rs`: `pub fn print_command_args(command: &[String], file: &Path) -> Option<(String, Vec<String>)>` — `None` for an empty command; every `{file}` in the arguments is replaced by the path; if no argument contains `{file}`, the path is appended. `pub fn send_to_printer(command: &[String], file: &Path) -> anyhow::Result<()>` — runs the program and waits; a spawn error says `Could not run the print command "<program>"`; a non-zero exit says `The print command "<program>" failed (<status>)`.

- [ ] **Step 1: Write the failing tests.** In `compose.rs`:

```rust
#[test]
fn cover_crop_cases() {
    assert_eq!(cover_crop(1920, 1080, 430, 430), (420, 0, 1080, 1080));
    assert_eq!(cover_crop(1080, 1920, 100, 100), (0, 420, 1080, 1080));
    assert_eq!(cover_crop(1280, 720, 1920, 1080), (0, 0, 1280, 720));
    assert_eq!(cover_crop(1920, 1080, 431, 430), (418, 0, 1083, 1080));
}

#[test]
fn each_row_gets_its_photo_in_both_strips() {
    let layout = Layout::builtin();
    let colors = [[220, 20, 20], [20, 200, 20], [20, 20, 220]];
    let shots: Vec<RgbImage> = colors.iter().map(|c| RgbImage::from_pixel(640, 480, Rgb(*c))).collect();
    let print = compose_print(&layout, &shots);
    assert_eq!(print.dimensions(), (1200, 1800));
    for (row, color) in layout.rows.iter().zip(colors) {
        for s in row {
            let px = print.get_pixel(s.x + s.width / 2, s.y + s.height / 2).0;
            assert!(px.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 3), "{s:?}: {px:?}");
        }
    }
    assert_eq!(print.get_pixel(300, 1700), layout.template.get_pixel(300, 1700));
}

#[test]
fn rows_without_a_photo_keep_the_template() {
    let layout = Layout::builtin();
    let print = compose_print(&layout, &[RgbImage::from_pixel(64, 64, Rgb([0, 0, 0]))]);
    let s = layout.rows[2][0];
    assert_eq!(print.get_pixel(s.x + 5, s.y + 5).0, [160, 163, 166]);
}
```

In `printer.rs` (helper `let file = Path::new("/x/p.jpg");`):

```rust
#[test]
fn empty_command_means_no_printing() { assert_eq!(print_command_args(&[], file), None); }

#[test]
fn placeholder_is_replaced_everywhere() {
    let cmd = ["lp", "-t", "{file}", "--file={file}"].map(String::from);
    assert_eq!(print_command_args(&cmd, file),
        Some(("lp".into(), vec!["-t".into(), "/x/p.jpg".into(), "--file=/x/p.jpg".into()])));
}

#[test]
fn path_is_appended_without_placeholder() {
    assert_eq!(print_command_args(&["lp".to_string()], file), Some(("lp".into(), vec!["/x/p.jpg".into()])));
}

#[test]
fn missing_program_is_reported_by_name() {
    let err = send_to_printer(&["no-such-printer-command-xyz".to_string()], file).unwrap_err();
    assert!(format!("{err:#}").contains("no-such-printer-command-xyz"));
}

#[cfg(unix)]
#[test]
fn exit_status_is_checked() {
    assert!(send_to_printer(&["true".to_string()], file).is_ok());
    assert!(format!("{:#}", send_to_printer(&["false".to_string()], file).unwrap_err()).contains("false"));
}
```

- [ ] **Step 2: Run `cargo test print`** — expected: compile errors.
- [ ] **Step 3: Implement `compose.rs` and `printer.rs`.**
- [ ] **Step 4: Run `cargo test print`** — expected: all print tests pass (8 new).
- [ ] **Step 5: Commit** — "Compose prints from the session photos and send them to a printer".

---

### Task 9: The photobooth screen

**Files:**
- Create: `src/ui.rs`
- Modify: `src/main.rs` (logging, `--list-cameras`, launching the window)

**Interfaces:**
- Consumes: everything above.
- Produces:
  - `pub fn fit_rect(image_size: egui::Vec2, area: egui::Rect) -> egui::Rect` — largest rect with the image's aspect ratio, centered in `area`; returns `area` when the image size has a zero side.
  - `pub fn trigger_allowed(status: &CameraStatus, has_frame: bool) -> bool` — true only for `Running` with a frame.
  - `pub fn crop_uv(crop: (u32, u32, u32, u32), frame_width: u32, frame_height: u32, mirror: bool) -> egui::Rect` — the crop as texture coordinates (0 to 1), with min and max x swapped when mirrored.
  - `pub const TRIGGER_KEYS: [egui::Key; 6] = [Space, Enter, PageDown, PageUp, ArrowRight, ArrowDown];`, `pub const AUTO_RETRY: Duration = Duration::from_secs(5);`
  - `#[derive(Default)] pub struct QuitGuard` with `pub const WINDOW: Duration = Duration::from_secs(2)` and `pub fn press(&mut self, now: Instant) -> bool` — true when a previous press happened less than `WINDOW` ago; otherwise remembers this press and returns false.
  - `pub struct PhotoboothApp` with `pub fn new(cc: &eframe::CreationContext<'_>, config: Config, warnings: Vec<String>, choice: CameraChoice, layout: Layout) -> PhotoboothApp`, implementing `eframe::App` (`fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`; eframe 0.38 has no `update`).

Startup (`new`): start the camera (its `notify` calls `ctx.request_repaint()`); `check_writable` on `output_dir` and `output_dir/prints`, a failure sets the save banner; the `Booth` gets `layout.shots()`.

Each frame, in order:
1. **Input.** Esc: `QuitGuard::press`, close on true, otherwise toast "Press Esc again to quit". F11: toggle fullscreen using `ViewportInfo::fullscreen`. C: in webcam mode, `list_cameras()` then `next_camera`; switch to it (stop_and_wait the old handle, start a new one) and toast `Camera {index}: {name}. To start with it next time, set camera_index = {index} in photobooth.toml.`; with no other camera, toast "No other camera found". R, or a trigger while the camera failed: restart the camera now. Trigger (any `TRIGGER_KEYS` key-down without repeat, or `pointer.primary_pressed()`): `booth.press(now)` when `trigger_allowed`.
2. **Auto-retry.** Camera failed and `AUTO_RETRY` since the last start: restart it.
3. **Background results** (one `mpsc` channel): photo saved clears the save banner; save failed sets it; print ready becomes the review texture and toasts `Print saved: <file name>` (plus `Sent to the printer` when a command ran); print command failed toasts the error in red for 8 s.
4. **`booth.tick(now)`.** On `TakePhoto { shot }`: no latest frame → `booth.reset()`, drop the session, error toast "Could not take the photo: the camera has no picture". Otherwise: shot 1 starts a session named `storage::base_name(Local::now().naive_local())`; keep the frame's `Arc<RgbImage>`; upload it as the captured texture; save it on a new thread as `{base}_{shot}` with `PHOTO_QUALITY`; after the last shot, a print thread runs `compose_print`, saves it in `output_dir/prints` as `{base}_print` with `PRINT_QUALITY`, then `send_to_printer` when `print_command` is set, reporting each result on the channel.
5. **Preview texture:** upload only when the frame `seq` changed (`ColorImage::from_rgb`, `TextureOptions::LINEAR`).
6. **Paint** (black background; white text unless noted; sizes relative to the screen height). The crop for live and captured photos is `cover_crop(frame, slot shape)` from the layout's first spot.
   - Camera starting: "Starting camera..." centered.
   - Camera failed: "The camera is not working" (large), the reason (small), "Is it plugged in? Close other apps that use the camera (Zoom, Teams, OBS...). Press C to try the next camera.", and "Trying again every few seconds. Press the button to try now."
   - Idle: live preview (`fit_rect` of the crop, `crop_uv(.., config.mirror_preview)`), translucent bottom band "Press the button or tap the screen to take 3 photos" (the number comes from the layout) and, smaller, "Photos are saved in: <absolute output folder>".
   - Countdown: live preview, the `countdown_number` huge over a translucent black disc, and "Photo N of M" at the top.
   - Captured: the captured photo, never mirrored, white overlay with `flash_alpha`, "Photo N of M" at the top.
   - Review: the print (from the channel; the last captured photo until it arrives) fitted to the screen; bottom band "Press again for another round".
   - Overlays: warnings (config, template) as yellow banners at the top; the save problem as a red banner "Photos are NOT being saved: <reason>"; the latest toast at the bottom (3 s, errors 8 s).
   - Hide the cursor while fullscreen. Request a repaint every frame outside Idle, and `request_repaint_after(250 ms)` always.

`main.rs`: init `env_logger` with default filter `photobooth=info,warn`; parse `Args`; `--list-cameras` prints one `index  name` line per camera (or "No cameras found"), or the error with exit code 1; otherwise `config::load`, `load_layout(config.print_template.as_deref())`, collect both warnings, log them and where photos go, apply `--windowed`, build `CameraChoice` (`--test-pattern` uses the configured width and height), and `eframe::run_native("PhotoBooth", NativeOptions { renderer: Renderer::Glow, viewport: ViewportBuilder::default().with_title("PhotoBooth").with_inner_size([1280.0, 720.0]).with_fullscreen(config.fullscreen), .. }, ...)`. If the window cannot start, print "Could not open the window: <error>. The graphics driver needs OpenGL 2.0 or newer." and exit with code 1.

- [ ] **Step 1: Write the failing tests in `ui.rs`**

```rust
#[test]
fn fit_rect_letterboxes_wide_image_in_square_area() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
    assert_eq!(fit_rect(vec2(200.0, 100.0), area), Rect::from_min_size(pos2(0.0, 25.0), vec2(100.0, 50.0)));
}

#[test]
fn fit_rect_pillarboxes_tall_image_in_wide_area() {
    let area = Rect::from_min_size(pos2(10.0, 0.0), vec2(200.0, 100.0));
    assert_eq!(fit_rect(vec2(50.0, 100.0), area), Rect::from_min_size(pos2(85.0, 0.0), vec2(50.0, 100.0)));
}

#[test]
fn fit_rect_same_aspect_fills_area() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
    assert_eq!(fit_rect(vec2(1280.0, 720.0), area), area);
}

#[test]
fn fit_rect_ignores_empty_images() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
    assert_eq!(fit_rect(vec2(0.0, 100.0), area), area);
}

#[test]
fn trigger_needs_a_running_camera_with_a_picture() {
    let running = CameraStatus::Running { description: "cam".into() };
    assert!(trigger_allowed(&running, true));
    assert!(!trigger_allowed(&running, false));
    assert!(!trigger_allowed(&CameraStatus::Starting, true));
    assert!(!trigger_allowed(&CameraStatus::Failed { reason: "x".into() }, true));
}

#[test]
fn crop_uv_maps_and_mirrors() {
    let crop = (420, 0, 1080, 1080);
    let uv = crop_uv(crop, 1920, 1080, false);
    assert!((uv.min.x - 0.21875).abs() < 1e-6 && (uv.max.x - 0.78125).abs() < 1e-6);
    assert_eq!((uv.min.y, uv.max.y), (0.0, 1.0));
    let m = crop_uv(crop, 1920, 1080, true);
    assert_eq!((m.min.x, m.max.x), (uv.max.x, uv.min.x));
}

#[test]
fn quit_needs_two_presses_close_together() {
    let (mut g, t0) = (QuitGuard::default(), Instant::now());
    assert!(!g.press(t0));
    assert!(g.press(t0 + Duration::from_millis(1500)));
    let mut g = QuitGuard::default();
    assert!(!g.press(t0));
    assert!(!g.press(t0 + Duration::from_secs(3)));
    assert!(g.press(t0 + Duration::from_secs(4)));
}
```

- [ ] **Step 2: Run `cargo test ui`** — expected: compile errors.
- [ ] **Step 3: Implement `ui.rs` and finish `main.rs`.**
- [ ] **Step 4: Run `cargo test` and `cargo clippy --all-targets -- -D warnings`** — expected: all pass, no warnings.
- [ ] **Step 5: Run it headless and look.** Needs `xvfb-run`, ImageMagick and the `libxkbcommon-x11-0` runtime package. From an empty temp folder, start the debug binary with `--test-pattern --windowed` under `xvfb-run -a -s "-screen 0 1280x720x24"`, send keys with `xdotool` (or a short-lived test-only keyboard driver if `xdotool` is missing), and capture with `import -window root`. Expected: idle shows a square crop of the bars with the red marker right of center (mirrored); after Space, the countdown and "Photo 1 of 3"; after each capture the photo with the marker left of center; after the third, the review shows the print with three rows of photos in both strips. In the temp folder: `photos/photobooth_*_1.jpg` to `_3.jpg` (camera size) and `photos/prints/photobooth_*_print.jpg` (1200 x 1800). Without `--test-pattern` (no camera here): the "camera is not working" screen.
- [ ] **Step 6: Commit** — "Add the photobooth screen and wire up the app".

---

### Task 10: Repository docs and CI

**Files:**
- Create: `README.md`, `CLAUDE.md`, `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: flags (Task 1), config keys (Task 2), template rules (Task 7), printing (Task 8), controls (Task 9).

- [ ] **Step 1: Write `.github/workflows/ci.yml`**: triggers `push` to `main` and `pull_request`; `CARGO_TERM_COLOR: always`; job `fmt` on `ubuntu-latest` (`actions/checkout@v5`, `dtolnay/rust-toolchain@stable` with `components: rustfmt`, `cargo fmt --all --check`); job `test` with matrix `os: [ubuntu-latest, windows-latest, macos-latest]`, `fail-fast: false`, steps checkout, toolchain with `components: clippy`, `Swatinem/rust-cache@v2`, Linux-only `sudo apt-get update && sudo apt-get install -y libclang-dev`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`.
- [ ] **Step 2: Write `README.md`**: one-paragraph pitch from the spec's intent; how a session works (three photos, the 4x6 print with two identical strips, cut down the middle); quick start (install Rust from rustup.rs, `cargo run --release`; no camera: `cargo run -- --test-pattern --windowed`); controls table; configuration (copy `photobooth.example.toml` to `photobooth.toml`, key table with defaults); print templates (photo spots are solid-color boxes, rows share a photo, 300 dpi, where to put a file, built-in fallback); printing (`print_command` examples, hot folder); before an event (hardware check: webcam on the event computer, C to switch, unplug and replug, a full session, a test print); troubleshooting (camera not found or busy, wrong camera, macOS permission prompt, Linux `video` group, black or frozen preview, where photos go, screen sleep settings); building from source per OS (Linux needs `libclang-dev` / `clang`); project layout; development (`cargo test`, `cargo fmt`, `cargo clippy`, CI); roadmap (event text on the print and the other non-goals); license: "not chosen yet".
- [ ] **Step 3: Write `CLAUDE.md`**: purpose and the "extra simple, never troubleshoot" principle; commands; module map; conventions (pure logic with unit tests, thin UI and camera shells, English, no new dependencies without a reason, keep glow); headless check recipe from Task 9 Step 5; gotchas (eframe 0.38 `App::ui`, nokhwa `Closest` bug, `libclang` for Linux builds, `libxkbcommon-x11-0` for Xvfb runs, the owner's template is not in the repo yet).
- [ ] **Step 4: Verify**: `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"` exits 0; `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` all pass; every flag, key and control named in the README exists in the code.
- [ ] **Step 5: Commit** — "Add README, CLAUDE.md and CI workflow".
