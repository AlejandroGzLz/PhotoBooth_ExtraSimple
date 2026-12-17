# CLAUDE.md

Notes for AI-assisted work on this repository.

## Purpose

An extra simple photobooth in Rust: plug in a USB webcam, press a button,
get three photos and a 4x6 print with two identical strips (cut down the
middle). The operator sets up each event on the event screen (template, two
lines of text, their color, the guests' background, the printer); the guests
use the booth screen. A touchscreen alone is enough to run an event. The
guiding principle: the owner should never have to troubleshoot. No required
configuration, plain-language messages on screen, and every failure (no
camera, camera busy or unplugged, folder not writable, bad config, bad
template, printing) is shown and recovered from instead of crashing.

The designs are `docs/superpowers/specs/2026-12-04-photobooth-design.md` (the
booth) and `docs/superpowers/specs/2026-12-04-event-setup-design.md` (the
event screen, the backgrounds, printing, touch), and the implementation plans
are in `docs/superpowers/plans/`. Read the designs before changing behavior.

## Commands

```bash
cargo run -- --test-pattern --windowed   # run without a camera
cargo run --release                      # what an event runs
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy with `-D warnings` and the
tests with `--locked` on Ubuntu, Windows and macOS. On Windows it also builds
the release program, checks that it needs no Visual C++ runtime, and uploads
`photobooth.exe` as the `photobooth-windows` artifact (kept 30 days): that is
how the owner gets the program.

## Module map

- `main.rs`: logging, flags, settings, `--list-cameras`, opening the window
  (through `ui/window.rs`).
- `cli.rs`: command-line flags (clap).
- `config.rs`: `photobooth.toml` with defaults, validation and a warning
  instead of an error.
- `event.rs`: the pure rules of an event: the event day (it changes at
  6 a.m.), the two text lines, the text colors, the backgrounds, the long
  date in Spanish, and `ultimo-evento.toml` (what the event screen
  remembers).
- `session.rs`: `Booth`, the pure state machine (Idle, Countdown, Captured,
  Processing). Time is passed in.
- `storage.rs`: JPEG saving with `create_new` (never overwrites), the write
  check, the day folders (`fotos/<event day>/`, `impresiones/`) and the
  yearly cleanup; also the newest print (for the test print).
- `program.rs`: the program file's integrity: the seal, the check, the
  backup `photobooth-respaldo.exe`, the reinstall and the startup job. Pure
  decisions plus file operations that run in background jobs.
- `repair.rs`: "Reparar Windows" (Windows only): the command line (DISM, then
  SFC), the elevated window through `ShellExecuteExW` and the wait.
- `sound.rs`: the countdown beep and the photo sound, made in memory and
  played with `PlaySoundW` on Windows; silent elsewhere.
- `camera/`: `CameraHandle` runs a `FrameSource` on its own thread and keeps
  the newest frame; `webcam.rs` (nokhwa), `test_pattern.rs`, `format.rs`
  (ranking the camera modes).
- `print/`: `layout.rs` (templates, photo spot detection, text boxes and
  decoration color, the included template), `compose.rs` (cropping and
  placing photos), `text.rs` (the event text on the print: shaped with
  harfrust, fitted, drawn in Crimson Pro with skrifa and vello_cpu),
  `printers.rs` (`impresoras.toml`: the four margins of each printer, 0 to
  5 mm in half millimeters, and its colors; it reads the old single number
  as four equal sides and always writes the table form; a missing file is
  all 0 without a warning, an unreadable or invalid file is all 0 with a
  warning, and a bad value falls back to 0 with a warning), `margins.rs`
  (`Side`, `Margins` and the margin helpers: `MAX_MARGIN_MM`,
  `MARGIN_STEP_MM`, `tidy_margin`, `margin_text`, `margin_buttons`),
  `color.rs` (the seven values, saturation, cyan, magenta, yellow,
  brightness, contrast and shadows, and the adjustment of the image sent to
  a printer), `printer.rs` (where a print goes: `print_command`, a chosen
  printer or nowhere; the placement with four margins, `place_with_margins`;
  also the test print; the error messages, the printer list, the
  maintenance tool and opening folders, for every system), `windows.rs`
  (Windows only: GDI printing, the printer list, the default printer, the
  shell).
- `ui/`: `mod.rs` (`PhotoboothApp`: the camera, the zoom, which screen shows,
  saving and printing in the background, plus small pure helpers that carry
  the tests), `window.rs` (the viewport: fullscreen unless `--windowed`, the
  startup log line "Window: W x H pixels, fullscreen|windowed", the window
  icon), `touch.rs` (which presses count: a finger's, and a mouse press only
  while no finger is down and 0.5 s after the last lift, so Windows' mouse
  echo of a touch never types twice), `event_screen.rs` (the event screen), `booth_screen.rs` (the
  guests' screen: start, countdown, "Procesando…", the camera message, the
  corner hold and its question), `maintenance.rs` (the "Configuración"
  panel, with three pages: "Configuración" (no margin row: "Mantenimiento
  de la impresora", the "Color de la impresión" and "Márgenes de la
  impresión" buttons beside the program's check, backup and repair), the
  color page and the margins page; its state, its messages and its drawing;
  its internal names keep the old word "maintenance"), `print_color.rs` (the
  "Color de la impresión" page: its rows, the test print's texts, and the
  cover after a page switch), `print_margins.rs` (the "Márgenes de la
  impresión" page: the four sides around the preview, its texts), `backdrop.rs` (the red curtain, confetti and
  fireworks), `keyboard.rs` (the on-screen keyboard), `widgets.rs` (the event
  screen's widgets).

The screens follow the mockups in
`docs/superpowers/specs/2026-12-04-backgrounds/` (its README lists them).
Their positions and sizes are for a 1280 × 720 screen and are used as they
are: `ui::ui_scale` zooms egui so that any window measures at least
1280 × 720 points.

## Conventions

- Logic lives in pure functions with unit tests; the UI and camera code are
  thin shells around them. New behavior starts with a failing test.
- On-screen text is in Spanish and speaks to people as "tú"; quote it exactly
  as the designs give it. Everything else (code, comments, logs, repository
  text) is in English.
- No new dependency without a clear reason.
- Keep the OpenGL (`glow`) renderer: eframe's default `wgpu` renderer fails on
  machines without Vulkan, including the dev container.
- Saved photos and prints are never mirrored; on screen the camera's picture
  is, wherever it shows (live view, the frozen frame, "Procesando…"'s photos,
  the event screen's camera view), but the print preview is not
  (`booth_screen::mirrored`).

## The seal

A downloaded `photobooth.exe` is sealed: its last 80 bytes are the version
(32 bytes of ASCII, padded on the right with spaces: the UTC build date
`YYYY-MM-DD`, a space and the first 7 hex digits of the commit), the SHA-256
of every byte before the hash (32 bytes) and the marker `PhotoBooth seal1`
(16 bytes). `program.rs` reads and checks it; only CI writes it (the tests build
sealed byte strings with their own helper). Local builds (`cargo build`,
`cargo run`) are unsealed, so the panel says they cannot be checked.

CI seals a copy of the release program in `dist\` (the "Seal a copy of
photobooth.exe" step, in PowerShell), checks it with the ignored test
`program::tests::ci_sealed_exe_is_intact`, which reads the file named by
`PHOTOBOOTH_SEALED_EXE` and runs the program's own check (the step fails
unless the output says `1 passed; 0 failed`), and uploads `dist\photobooth.exe`
as `photobooth-windows`. To walk the backup and the reinstall locally, seal a
copy of a release build with the same 80 bytes (the file and the version are
the arguments; `ci_sealed_exe_is_intact` accepts the result):

```bash
python3 -I - photobooth-copy "2026-12-05 abcdef0" <<'EOF'
import hashlib, sys
path, version = sys.argv[1], sys.argv[2]
data = open(path, "rb").read() + version.encode("ascii").ljust(32)
open(path, "wb").write(data + hashlib.sha256(data).digest() + b"PhotoBooth seal1")
EOF
```

Seal a copy, not `target/release/photobooth` itself: sealing twice appends a
second seal.

## Checking the screen without a display

Needs `xvfb-run`, ImageMagick (`import`), `xdotool`, and the
`libxkbcommon-x11-0` runtime package. From an empty temporary folder:

```bash
xvfb-run -a -s "-screen 0 1280x720x24" bash -c '
  /path/to/target/release/photobooth --test-pattern --windowed > app.log 2>&1 &
  sleep 5
  xdotool windowfocus --sync "$(xdotool search --name PhotoBooth | tail -1)"
  xdotool type --delay 50 "Valentina"
  import -window root event.png
  xdotool key --delay 200 Tab Tab Tab Tab Tab Tab Tab Tab Tab Return
  sleep 2; import -window root booth.png
  xdotool key space
  sleep 1; import -window root countdown.png
  sleep 26; import -window root processing.png
  sleep 20; import -window root start-again.png
  xdotool mousemove 1220 60 mousedown 1; sleep 5.5; xdotool mouseup 1
  import -window root question.png
  xdotool mousemove 481 397 click 1
  sleep 1; import -window root event-again.png
  xdotool key --delay 300 Escape Escape'
```

Without a window manager, keys only arrive after `xdotool windowfocus`. egui
moves the focus once per frame, so keys that move it need `--delay`. A mouse
click stands for a tap (`xdotool mousemove X Y click 1`) and a hold is
`mousedown 1`, `sleep`, `mouseup 1`; at 1280 × 720 a pixel is a point of the
mockups.

Ten Tabs from the same place reach "Configuración" (the button after
"Comenzar evento"), and Enter opens its panel.

Expect: the event screen opens with the cursor in "Texto 1era línea", and
"Valentina" shows in both strips of the preview; nine Tabs from there reach
"Comenzar evento", and Enter opens the booth screen on the red curtain with a
square crop of color bars, the red marker right of center (mirrored), the
start prompt "Toca la pantalla para tomar 3 fotos" and, for about 5 seconds,
the hint "Mantén presionada esta esquina para regresar al menú" at the top-right
corner (in `booth.png`), and no countdown; the countdown says "Foto 1 de 3"
(7 seconds, 25.5 s from the tap to "Procesando…"); "Procesando…" shows the
three photos with the marker right of center (mirrored, as in the live view)
and the print with it left of center (never mirrored); the start screen comes
back after 20 seconds; the held corner asks "¿Volver al menú?", and "Volver
al menú" opens the event screen again.
`fotos/<event day>/` gets three 1080 × 1080 `photobooth_*_N.jpg` and
`fotos/<event day>/impresiones/` one 1200 × 1800 print (the event day changes
at 6 a.m., not at midnight). Debug builds take a few seconds to compose the
print. Without `--test-pattern` there is no camera in the container: the
event screen shows why in red beside the camera view, and the booth screen
says "La cámara no funciona", with "Probar otra cámara" under it.

## The icon

`assets/icon.svg` is the source; `assets/icon.png` (256 px) and
`assets/icon.ico` (eight sizes) are made from it. To make them again, from
the repository's root:

```bash
node assets/make-icon.js
```

It needs Node with the `playwright` package and its Chromium (this container
has both: `require('playwright')` works from any directory). The window icon
comes from `assets/icon.png` (`ui::window::window_icon`), the program's from
`assets/icon.ico` (`build.rs`).

## Gotchas

- eframe 0.38: `App` has `fn ui(&mut self, ui: &mut egui::Ui, frame)`, not
  `update`; `run_native` takes an `AppCreator` returning `Result`.
- harfrust, skrifa and vello_cpu must stay at the versions egui uses
  (0.15.0, 0.49.0 and 0.4.0 with egui 0.38): egui already builds them, so the
  print text adds no crates to the build. Move them along when egui is
  updated; `cargo tree -i harfrust` (and the others) shows one version each.
- nokhwa 0.10: `RequestedFormatType::Closest` fails whenever the exact
  resolution is missing. `camera/format.rs` ranks the modes from
  `compatible_camera_formats()` and `webcam.rs` requests them with `Exact`,
  one after another.
- nokhwa 0.10 on macOS hands the frame format to AVFoundation as the output
  pixel format, so only YUYV works there (MJPEG asks for compressed output,
  NV12 for a 10-bit one). `format.rs` uses only YUYV on macOS. Not yet
  checked on a real Mac.
- Never join the camera thread without a deadline on the UI thread: some
  drivers block forever when the camera is unplugged. Use
  `CameraHandle::stop(wait)`.
- Windows-only code (`#[cfg(windows)]`) can only be built by CI here:
  `mozjpeg-sys` (through nokhwa) needs MSVC's `lib.exe` to build for Windows.
  To type-check it locally, make a scratch library crate outside the
  repository with copies of `print/color.rs`, `print/margins.rs`,
  `print/printer.rs`, `print/windows.rs`, `repair.rs` and `sound.rs` at its
  `src/` root, and this `src/lib.rs`:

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

  Its `Cargo.toml` (edition 2024) depends on `image = { version = "0.25",
  default-features = false, features = ["jpeg", "png"] }`, `anyhow = "1"`,
  `log = "0.4"` and `windows-sys = "0.61.2"` with the repository's features
  (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Graphics_Printing`,
  `Win32_Storage_Xps`, `Win32_Media_Audio`, `Win32_System_Com`,
  `Win32_System_Registry`, `Win32_System_Threading`, `Win32_UI_Shell`,
  `Win32_UI_WindowsAndMessaging`), with `tempfile = "3"` as a
  dev-dependency (copy the repository's `Cargo.lock` there to get the same
  versions). Run there `cargo check --target x86_64-pc-windows-msvc
  --all-targets` (the target comes from `rustup target add`): no errors and
  no warnings in `windows.rs` or in the code it calls (warnings about items
  the copied modules never use outside the program are expected). Then let
  the "Lint and test (windows-latest)" CI job pass.
- `.cargo/config.toml` links the C runtime into the Windows build
  (`+crt-static`), so the booth needs no Visual C++ Redistributable. CI fails
  when `dumpbin /dependents` lists `VCRUNTIME140.dll` or `MSVCP*.dll` for
  `photobooth.exe`. A new C or C++ dependency must build with the static
  runtime too (the `cc` crate follows the setting).
- Tests never print and never open windows: they cover the pure parts and
  printing nowhere; sending to a printer, opening a folder or the maintenance
  tool is only tried by hand on the booth.
- eframe 0.38 runs only `App::logic`, not `App::ui`, while the window is
  minimized or hidden, so the app handles its background results
  (`handle_reports`, then `try_leftovers`) in `logic`: that is how the
  repair's report restores the window when the repair ends.
- Building on Linux needs libclang (`libclang-dev`): nokhwa's V4L2 bindings
  use bindgen.
- Running under Xvfb needs `libxkbcommon-x11-0`.
- The print template is `assets/print-template.png`, built into the program
  as "Plantilla sin logos (incluida)"; the owner's own templates go in
  `plantillas/`.
- `build.rs` embeds `assets/icon.ico` in `photobooth.exe` with `winresource`
  (Windows hosts only; a failure stops the build). If `winresource` ever
  cannot find the resource compiler, `embed-resource` does the same job.
- Generic image code is compiled at our crate's opt-level, so debug builds
  compose prints slowly even though dependencies are optimized.
