# PhotoBooth ExtraSimple: design

> **Changed on 2026-12-08:** [the booth-feedback design](2026-12-08-booth-feedback-design.md) replaces the mirror rule (its decision on the preview): with `mirror_preview` the camera's picture is mirrored wherever the screen shows it, and the print, its preview and the saved files never are.

- **Date:** 2026-12-04
- **Status:** proposed. Written autonomously from the owner's requests (the
  repository setup, then the print template); every "decision" below is the
  builder's call and is open for the owner to change.

## Intent and why

The repository description says it all: *"extra simple GUI app for photobooth.
For people tired of troubleshooting commercial photobooth apps."* The owner
asked for the repository to be set up for that app, built mainly in Rust.

Commercial photobooth apps fail people in the same ways: activation and
licensing, dozens of settings before the first photo, cameras that are not
detected, and cryptic errors in the middle of a party. This app wins by doing
less, reliably.

## Goals

- Plug in a USB webcam, start one binary, take photos. No account, no
  internet, no activation, no required configuration.
- One action for guests: press a button (keyboard key, USB "big button" that
  emulates a key, mouse click or touchscreen tap). The booth then takes three
  photos, each after a countdown, and lays them out on a print.
- Prints follow the owner's template: a 4x6 inch portrait page (1200 x 1800
  px at 300 dpi) split into two identical vertical strips with three photos
  each. The page is cut down the middle after printing, so two guests each
  get a strip.
- Fullscreen, kiosk-style screen that a guest understands without help.
- When something goes wrong (no camera, camera busy, folder not writable), say
  so in plain words on screen and offer a way to recover, instead of crashing.
- Runs on Windows, macOS and Linux. Raspberry Pi is best-effort.
- The repository is ready to keep building on: tests, CI, docs, and a
  `CLAUDE.md` for AI-assisted ("vibecoded") sessions.

## Non-goals for this first setup

Event text on the print (the owner wants it later, in the space under the
photos), printer drivers or a print dialog of our own, layouts other than
"rows of photos" (for example a 2x2 grid of four different photos), overlays,
GIF / boomerang / video, sharing (QR, email, cloud), DSLR cameras (gphoto2,
Canon EDSDK), an in-app settings screen, installers and release automation.
They are natural next steps and the architecture leaves room for them (a
camera-source trait, an isolated print module), but none is built now.

## Anti-goals

- Needing to edit a config file before the first photo.
- Crashing, or showing only a terminal error, when the camera is missing,
  busy or unplugged.
- Requiring users to install extra system libraries just to *run* the app.
- A second UI language and toolchain (HTML/JS, Node) for the core app.

## Constraints

- Rust stable, edition 2024, minimum Rust 1.95 (required by egui/eframe 0.38).
- Building on Linux needs `libclang` (nokhwa's V4L2 bindings use bindgen).
  Windows and macOS need nothing extra.
- Dev containers and CI have no camera, so the app must run without one.
- GPU support varies wildly on photobooth laptops and mini PCs. Verified in
  this container: eframe's default `wgpu` renderer fails to create a surface
  without Vulkan, while the OpenGL (`glow`) renderer works on a software
  rasterizer.

## Approaches considered

| Approach | Upside | Trade-off |
|---|---|---|
| **A. egui/eframe (OpenGL) + nokhwa** (chosen) | All Rust, one binary, immediate-mode UI fits a timer-driven state machine and live video, cross-platform | Default look is utilitarian, so the big countdown and overlays are custom-painted (easy in egui) |
| B. Slint + nokhwa | Declarative markup, polished widgets, strong on embedded / Raspberry Pi | A second language (`.slint`), license terms to review (GPLv3 / royalty-free / commercial), more ceremony to stream video frames |
| C. Tauri (Rust core + web UI) | Camera through browser APIs, fastest route to a pretty UI | UI is not Rust and needs Node; webview camera permissions differ per OS, a classic source of exactly the troubleshooting this project wants to avoid |

iced was also considered and dropped: it would work, but its message-passing
model adds boilerplate for animation timers with no benefit here over egui.

## Decisions

1. **Stack.** `eframe`/`egui` 0.38 with `default-features = false` and the
   `glow` renderer (plus `default_fonts`, `x11`, `wayland`). No `wgpu`: smaller
   binary, faster builds, works on more hardware.
2. **Camera.** `nokhwa` 0.10 with `input-native` (V4L2 / Media Foundation /
   AVFoundation). Frames are grabbed and decoded to RGB on a background
   thread. On macOS the app requests camera permission through
   `nokhwa_initialize` before opening the camera.
3. **Our own format selection.** nokhwa's `RequestedFormatType::Closest` only
   succeeds when the exact requested resolution exists (it filters frame rates
   by the requested resolution instead of the chosen one). The app instead
   reads the camera's format list and ranks the best mode of each frame
   format, in order of priority: at least 15 fps, closest resolution to the
   configured one, MJPEG over YUYV over other decodable formats, frame rate
   closest to 30. It requests them exactly, one after another, until one
   opens, then the camera's own format. When a stream opens but never shows
   a picture, the next start begins one format further down. On macOS only
   YUYV is used: nokhwa 0.10 hands the frame format to AVFoundation as its
   output pixel format, and MJPEG there asks for compressed output. The
   ranking is a pure, unit-tested function.
4. **Test pattern.** `--test-pattern` replaces the webcam with an animated
   synthetic image, so the app can be developed, demoed and checked in CI
   without a camera.
5. **Sessions of three photos.** A press starts a session:
   `Countdown(1) → Captured(1) → Countdown(2) → Captured(2) → Countdown(3) →
   Captured(3) → Review → Idle`. Each capture shows the photo just taken, with
   a white flash, for 1.5 s. Review shows the finished print. The button
   always means "start a session" except while one is running; presses during
   the first second of the review are ignored, so button-mashing does not
   start an accidental second session. The number of photos per session is
   the number of photo rows in the print template (three for the owner's
   template). The state machine takes the current time as an argument, so it
   is tested without sleeping.
6. **Saving.** Each photo is saved full frame as JPEG quality 90 in `photos/`,
   named `photobooth_YYYYMMDD_HHMMSS_N.jpg` (session start time, photo
   number). The print is saved as JPEG quality 95 in `photos/prints/`, named
   `photobooth_YYYYMMDD_HHMMSS_print.jpg`. A clash adds `_2`, `_3`, and so on.
   Files are created with "create new" semantics so nothing is ever
   overwritten. Encoding happens on background threads so the UI never
   stutters. Saved photos and prints are never mirrored, even when the preview
   is.
7. **Print template and layout.** The template is an image whose photo spots
   are large solid-color rectangles, like the gray boxes in the owner's
   design. The app finds those rectangles itself, so swapping the design for
   an event needs no coordinates: it tries the few most common colors in the
   image and keeps the one that forms the most solid rectangles (each
   covering between 1% and 80% of the page, and at least 90% filled). Rectangles at the same
   height form a row; row 1 gets photo 1, row 2 photo 2, and so on, so the
   left and right strips come out identical. Each photo is center-cropped to
   the spot's shape, scaled, and drawn 2 px past the spot's edges to hide
   anti-aliased borders. The print has the template's size. The owner's
   template file is not in the repository yet (it arrived as a chat image,
   not a file), so the app ships a built-in template generated in code with
   the same geometry: photo spots of 431 x 430 px at x = 83 and 683, y = 15,
   461 and 907 on a 1200 x 1800 page, a dotted cut line at x = 600, and two
   thin gold lines per strip marking the future event-text area. If a
   configured template cannot be read or has no photo spots, the app warns on
   screen and uses the built-in one.
8. **Printing (optional).** If `print_command` is set, it runs after each
   print is saved; `{file}` in it is replaced by the print's path (or the
   path is appended when no argument has `{file}`). No shell is involved, so
   there is no quoting trouble. Examples: `["lp", "{file}"]` on macOS and
   Linux, `["mspaint", "/pt", "{file}"]` on Windows. Empty means "do not
   print"; `photos/prints/` also works as a hot folder for printers that
   support one.
9. **Live preview matches the print.** The preview shows only the part of the
   camera image that will appear in a photo spot (center crop to the spot's
   shape), so nobody standing at the edge is surprised by the print.
10. **Configuration.** Optional `photobooth.toml` in the working directory, or
   the path given with `--config`. Every key is optional. Unknown keys are
   rejected so typos are caught. If the file has any problem, the app logs it,
   runs with the defaults, and shows a warning banner on screen with the
   problem, so a typo never stops a party. A commented
   `photobooth.example.toml` is committed; the real `photobooth.toml` is
   git-ignored.

   | Key | Default | Allowed |
   |---|---|---|
   | `camera_index` | `0` | any |
   | `camera_width` / `camera_height` | `1920` / `1080` | 1 or more |
   | `countdown_seconds` | `3` | 1 to 10 |
   | `review_seconds` | `5` | 1 to 30 |
   | `output_dir` | `"photos"` | any path |
   | `fullscreen` | `true` | bool |
   | `mirror_preview` | `true` | bool |
   | `print_template` | none (built-in) | path to a PNG or JPEG |
   | `print_command` | `[]` (no printing) | list of strings |

11. **Command line** (clap): `--config <FILE>`, `--test-pattern`,
   `--list-cameras` (prints index and name of each camera, then exits),
   `--windowed` (overrides `fullscreen`).
12. **Screen.** Black background; the live preview is fitted to the screen
   with letterboxing and cropped as in decision 9; it is mirrored by default.
   Idle shows a short "press to take photos" hint and, in small print, the
   folder where photos go. The countdown is a huge number over a dark disc,
   with "Photo N of 3" above it. Each capture shows the photo with a white
   flash that fades in about 0.4 s. Review shows the print. Errors get a
   full-screen message with concrete hints (close other apps using the
   camera, press C to try the next camera, run `--list-cameras`). The mouse
   cursor is hidden in fullscreen.
13. **Controls.** Booth hardware varies, so the trigger accepts what common
    devices send: Space, Enter, Page Down, Page Up, Right and Down arrows
    (USB big buttons and presenter clickers), a mouse click or a screen tap.
    Key-repeat is ignored. Operator keys: C switches to the next camera the
    computer sees and shows its number and name, with a hint to put that
    number in `camera_index`; F11 toggles fullscreen; Esc quits only when
    pressed twice within 2 s, so a guest cannot close the booth by accident.
14. **Recovering without a keyboard.** When the camera fails, the app retries
    by itself every 5 s, so unplugging and replugging a webcam is enough. A
    trigger press or tap on the error screen (or R) retries at once.
15. **Saving must not fail silently.** At startup the app creates the photo
    folder and checks it can write there. If that check or any later save
    fails, a red banner "Photos are NOT being saved: <reason>" stays on screen
    until a save succeeds; the booth keeps running.
16. **Repository setup.** `.gitignore`, README, example config, GitHub Actions
    CI (`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` on
    Ubuntu, Windows and macOS), `CLAUDE.md`, and a dev profile that optimizes
    dependencies so the live preview is smooth in debug builds. Repository
    text is in English, matching the repository description.
17. **License: not chosen.** That is the owner's call. The README says so.

## Architecture

```
src/
  main.rs               CLI, logging, config, then --list-cameras or the UI
  cli.rs                command-line flags (clap derive)
  config.rs             Config, defaults, TOML loading, validation
  session.rs            Booth state machine (pure, time passed in)
  storage.rs            save_jpeg: folder, unique name, JPEG
  print/
    layout.rs           find photo spots, group rows, built-in template
    compose.rs          center crop and compose the print
    printer.rs          build and run the print command
  ui.rs                 eframe App: input -> Booth, painting, textures, toasts
  camera/
    mod.rs              FrameSource trait, CameraHandle (worker thread)
    format.rs           rank_formats (pure)
    webcam.rs           nokhwa source, list_cameras
    test_pattern.rs     synthetic animated frames
```

Data flow:

```
camera worker thread --(latest frame + status, behind a mutex)--> UI thread
UI thread --(on capture: clone of latest frame)--> save thread
UI thread --(after the last capture: the session's photos)--> print thread
save / print threads --(results over a channel)--> UI thread (toast, review)
```

The camera worker owns the camera for its whole life: it opens the source
inside the thread (some backends' camera objects cannot move between
threads), loops grabbing frames, publishes the newest one with a sequence
number, and wakes the UI through a callback. The UI uploads a frame to the
GPU only when the sequence number changes. Retry stops the worker, waits for
it to release the device, and starts a new one. On exit the worker is only
signalled to stop, never waited on, so a stuck camera driver cannot freeze
the quit.

## Error handling

- **Camera fails to open, or stops delivering frames:** the worker publishes
  a failed status with the reason; the UI shows the error screen and retries
  every 5 s; a press, a tap or R retries at once; C tries the next camera.
- **Photo cannot be saved:** the persistent red banner from decision 15, with
  the path and the reason; the booth keeps working.
- **Config problem:** defaults plus a warning banner, as described above.
- **Template problem** (unreadable, no photo spots): built-in template plus a
  warning banner.
- **Print command fails** (not found, non-zero exit): an on-screen error
  toast; the print stays saved in `photos/prints/`.
- **No camera at startup:** the error screen, not a crash.

## Testing

- Unit tests for every pure part: config defaults, parsing, validation and
  unknown keys; state machine transitions and their time boundaries; the
  countdown number; the flash fade; format selection; test-pattern frames;
  storage naming, clash suffixes and that the JPEG decodes back to the same
  size; photo-spot detection on the built-in template (exact positions), on a
  JPEG-compressed copy (within 2 px) and on a template with a solid
  background; row grouping; center-crop math; print composition; print
  command building; CLI flag parsing.
- The webcam source compiles in CI but cannot be exercised there (no camera),
  and neither can printing. The owner runs a short hardware check before an
  event: real webcam on the event computer, C to switch cameras, unplug and
  replug, a full session, and the print command. The README lists it.
- The UI is checked by running it with `--test-pattern` under a virtual
  display and taking screenshots of each phase.

## Left to the builder

Exact colors, font sizes and wording; internal names; the worker's error
threshold (how long without frames counts as failure) and repaint strategy.

## Open for the owner

- Which computer and webcam run the booth at events. The design assumes a
  Windows, macOS or Linux laptop or mini PC with a USB webcam; Raspberry Pi
  is best-effort.
- The real template file. Add it to the repository as
  `assets/print-template.png` (or point `print_template` at it); the built-in
  template copies its geometry until then.
- Event text under the photos, later.
- A license for the repository.
