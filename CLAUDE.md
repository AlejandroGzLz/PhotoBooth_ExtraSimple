# CLAUDE.md

Notes for AI-assisted work on this repository.

## Purpose

An extra simple photobooth in Rust: plug in a USB webcam, press a button,
get three photos and a 4x6 print with two identical strips (cut down the
middle). The guiding principle: the owner should never have to troubleshoot.
No required configuration, plain-language messages on screen, and every
failure (no camera, camera busy or unplugged, folder not writable, bad
config, bad template) is shown and recovered from instead of crashing.

The design is in `docs/superpowers/specs/2026-12-04-photobooth-design.md`
and the implementation plan in `docs/superpowers/plans/`. Read the design
before changing behavior.

## Commands

```bash
cargo run -- --test-pattern --windowed   # run without a camera
cargo run --release                      # what an event runs
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy with `-D warnings` and the
tests with `--locked` on Ubuntu, Windows and macOS.

## Module map

- `main.rs`: logging, flags, settings and template loading, `--list-cameras`,
  opening the window.
- `cli.rs`: command-line flags (clap).
- `config.rs`: `photobooth.toml` with defaults, validation and a warning
  instead of an error.
- `session.rs`: `Booth`, the pure state machine (Idle, Countdown, Captured,
  Review). Time is passed in.
- `storage.rs`: JPEG saving with `create_new` (never overwrites), write check.
- `camera/`: `CameraHandle` runs a `FrameSource` on its own thread and keeps
  the newest frame; `webcam.rs` (nokhwa), `test_pattern.rs`, `format.rs`
  (ranking the camera modes).
- `print/`: `layout.rs` (templates, photo spot detection, built-in
  template), `compose.rs` (cropping and placing photos), `printer.rs`
  (running `print_command`).
- `ui.rs`: the egui screen (`PhotoboothApp`) plus small pure helpers that
  carry the tests.

## Conventions

- Logic lives in pure functions with unit tests; the UI and camera code are
  thin shells around them. New behavior starts with a failing test.
- Repository text, code and on-screen messages are in English.
- No new dependency without a clear reason.
- Keep the OpenGL (`glow`) renderer: eframe's default `wgpu` renderer fails on
  machines without Vulkan, including the dev container.
- Saved photos and prints are never mirrored; only the live preview is.

## Checking the screen without a display

Needs `xvfb-run`, ImageMagick (`import`), `xdotool`, and the
`libxkbcommon-x11-0` runtime package. From an empty temporary folder:

```bash
xvfb-run -a -s "-screen 0 1280x720x24" bash -c '
  /path/to/target/debug/photobooth --test-pattern --windowed > app.log 2>&1 &
  sleep 5
  import -window root idle.png
  xdotool windowfocus --sync "$(xdotool search --name PhotoBooth | tail -1)"
  xdotool key space
  sleep 1; import -window root countdown.png
  sleep 13; import -window root review.png
  xdotool key Escape Escape'
```

Without a window manager, keys only arrive after `xdotool windowfocus`.
Expect: idle shows a square crop of color bars with the red marker right of
center (mirrored); the countdown says "Photo 1 of 3"; captured photos show
the marker left of center; `photos/` gets three `photobooth_*_N.jpg` at camera
size and `photos/prints/` one 1200 x 1800 print. Debug builds take a few
seconds to compose the print, so check the review screen with a release
build. Without `--test-pattern` there is no camera in the container, so the
"camera is not working" screen shows.

## Gotchas

- eframe 0.38: `App` has `fn ui(&mut self, ui: &mut egui::Ui, frame)`, not
  `update`; `run_native` takes an `AppCreator` returning `Result`.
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
- Building on Linux needs libclang (`libclang-dev`): nokhwa's V4L2 bindings
  use bindgen.
- Running under Xvfb needs `libxkbcommon-x11-0`.
- The owner's real print template is not in the repository yet (it was shared
  as a chat image). The built-in template copies its geometry; the real file
  belongs at `assets/print-template.png`.
- Generic image code is compiled at our crate's opt-level, so debug builds
  compose prints slowly even though dependencies are optimized.
