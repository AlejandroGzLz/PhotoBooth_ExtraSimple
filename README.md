# PhotoBooth Extra Simple

An extra simple photobooth for people tired of troubleshooting commercial
photobooth apps. Plug in a USB webcam, start one program, and guests press a
button: the booth counts down, takes three photos and lays them out on a
4x6 print. No account, no internet, no activation, and nothing to configure
before the first photo. When something goes wrong (no camera, camera busy,
folder not writable) the screen says so in plain words and the booth keeps
going instead of crashing.

Runs on Windows, macOS and Linux. Raspberry Pi is best-effort.

## How a session works

1. The screen shows the live camera, cropped to exactly what will be printed.
2. A guest presses the button (or taps the screen).
3. The booth counts down 3, 2, 1 and takes a photo, three times.
4. The finished print appears on screen for a few seconds, then the booth is
   ready for the next group.

The print is a 4x6 inch portrait page (1200 x 1800 pixels at 300 dpi) with
two identical vertical strips of three photos. Cut it down the middle and two
guests each take home a strip.

Every photo is saved at the camera's full resolution in `photos/`, and every
print in `photos/prints/`. Nothing is ever overwritten.

## Quick start

1. Install Rust from [rustup.rs](https://rustup.rs). On Linux, also install
   libclang first (see [Building from source](#building-from-source)).
2. Plug in a USB webcam.
3. From this folder, run:

   ```bash
   cargo run --release
   ```

The first build takes a few minutes. The booth opens fullscreen; press Esc
twice to quit.

No camera at hand? Try it with an animated test image, in a window:

```bash
cargo run -- --test-pattern --windowed
```

Command-line flags (`cargo run --release -- --help`):

| Flag | What it does |
|---|---|
| `--config FILE` | Use this settings file instead of `photobooth.toml` in the current folder |
| `--test-pattern` | Use an animated test image instead of a webcam |
| `--list-cameras` | Print the cameras this computer can see (number and name), then exit |
| `--windowed` | Run in a window instead of fullscreen |

## Controls

| Who | Input | What happens |
|---|---|---|
| Guests | Space, Enter, Page Down, Page Up, Right arrow, Down arrow | Start a session (USB "big buttons" and presenter clickers send these keys) |
| Guests | Mouse click or screen tap | Start a session |
| Operator | C | Switch to the next camera; the screen shows its number to put in `camera_index` |
| Operator | R | Restart the camera now |
| Operator | F11 | Toggle fullscreen |
| Operator | Esc twice within 2 seconds | Quit (one press only shows a hint, so guests cannot close the booth) |

Holding a key down does not start extra sessions, and presses during the
countdown are ignored. When the camera has failed, pressing the button (or
tapping) tries again at once.

## Configuration

Everything works without a settings file. To change something, copy
`photobooth.example.toml` to `photobooth.toml` in the folder you start the
booth from, and edit what you need. Every key is optional.

| Key | Default | Meaning |
|---|---|---|
| `camera_index` | `0` | Which camera to use (see `--list-cameras`, or press C) |
| `camera_width` | `1920` | Preferred camera width; the closest mode the camera supports is used |
| `camera_height` | `1080` | Preferred camera height |
| `countdown_seconds` | `3` | Countdown before each photo, 1 to 10 |
| `review_seconds` | `5` | How long the finished print stays on screen, 1 to 30 |
| `output_dir` | `"photos"` | Where photos are saved; prints go to its `prints` subfolder |
| `fullscreen` | `true` | Start fullscreen (`--windowed` overrides it) |
| `mirror_preview` | `true` | Show the live preview like a mirror; saved photos are never mirrored |
| `print_template` | not set | Your print design (see below); not set means the built-in design |
| `print_command` | `[]` | Program that prints each print (see below); empty means do not print |

If the file has a typo, an unknown key or a value out of range, the booth
still starts with the default settings and shows a yellow banner naming the
problem.

## Print templates

A template is a PNG or JPEG image of the whole page. The booth finds the
photo spots by itself: they are the large boxes filled with one solid color,
like gray placeholder boxes (each at least 1% of the page and clearly
rectangular). Boxes at the same height form a row, and every box in a row
gets the same photo, top row first. So:

- two strips of three boxes side by side = three photos per session, each
  printed twice;
- a single strip of four boxes = four photos per session.

Photos are cropped from the center to the shape of the spots, and the live
preview shows that same crop. Design the page at 300 dpi (1200 x 1800 pixels
for 4x6), save it in this repository as `assets/print-template.png`, and set:

```toml
print_template = "assets/print-template.png"
```

If the file is missing or has no recognizable spots, the booth uses the
built-in template and shows a yellow banner. The built-in template copies the
geometry of the owner's design: two strips with three 431 x 430 photo spots,
a dotted cut line down the middle, and two gold lines per strip framing the
space for event text.

## Printing

Prints are always saved in `photos/prints/`. To also send each one to a
printer, set `print_command` to the program and its arguments; `{file}` is
replaced by the print's path (or the path is added at the end when no
argument has `{file}`). No shell is involved, so paths with spaces just work.

```toml
# macOS and Linux (CUPS), default printer:
print_command = ["lp", "{file}"]

# Windows, default printer:
print_command = ["mspaint", "/pt", "{file}"]
```

Prints are saved marked 300 dpi, the resolution templates are designed at,
so programs that honor it print a 1200 x 1800 print at exactly 4x6 inches.

If the command fails, a red message says so on screen and the booth goes on.
Many photo printers' own software can also watch a "hot folder": point it at
`photos/prints/` and leave `print_command` empty.

## Before an event

Do a dress rehearsal on the computer and webcam you will use:

- [ ] Start the booth. If the wrong camera shows, press C until the right
      one appears, then put its number in `camera_index`.
- [ ] Unplug the webcam: the screen explains the problem. Plug it back in:
      the preview returns by itself within a few seconds.
- [ ] Run a full session and check the three photos in `photos/` and the
      print in `photos/prints/`.
- [ ] Print one page, cut it down the middle, and check the strips.
- [ ] Turn off screen savers and sleep (see Troubleshooting).
- [ ] Test the button or clicker guests will press.

## Troubleshooting

**"The camera is not working".** Check the cable and that no other app (Zoom,
Teams, OBS, the browser) is using the camera, then press the button or R. The
booth also retries every few seconds by itself.

**Wrong camera.** Press C to cycle through cameras, or run
`cargo run --release -- --list-cameras` and set `camera_index`.

**macOS asks for camera access.** Allow it. The permission belongs to the app
you started the booth from (for example Terminal). If you denied it by
mistake, turn it on in System Settings > Privacy & Security > Camera and
restart the booth.

**Linux: camera permission denied.** Add yourself to the `video` group
(`sudo usermod -aG video $USER`), then log out and back in.

**Black or frozen preview.** Check the lens cover or privacy shutter, close
other camera apps and press R. If a camera stops sending pictures for five
seconds, the booth treats it as failed and restarts it.

**Where are my photos?** The idle screen shows the full path ("Photos are
saved in: ..."). A relative `output_dir` is relative to the folder you
started the booth from. If photos cannot be saved there (missing USB stick,
no permission), a red banner says "Photos are NOT being saved" until saving
works again.

**The screen goes dark during the event.** Turn off the screen saver and
display sleep in the operating system's power settings.

**"Could not open the window".** The graphics driver needs OpenGL 2.0 or
newer. Update the graphics driver.

## Building from source

You need Rust 1.95 or newer (`rustup update`).

- **Windows and macOS:** nothing else; `cargo build --release`.
- **Linux:** install libclang first (the camera bindings are generated with
  it):
  - Debian, Ubuntu, Raspberry Pi OS: `sudo apt install libclang-dev`
  - Fedora: `sudo dnf install clang-devel`

  On a minimal Linux install without a desktop, the window also needs the
  `libxkbcommon-x11-0` package (X11).

The program ends up in `target/release/photobooth` (`photobooth.exe` on
Windows). Use `--release` for events: debug builds work but compose prints
noticeably slower.

## Project layout

```
src/
  main.rs               start-up: flags, settings, the window
  cli.rs                command-line flags
  config.rs             photobooth.toml: defaults and validation
  session.rs            the booth's state machine (countdown, photos, review)
  storage.rs            saving JPEGs without ever overwriting
  ui.rs                 the screen (egui)
  camera/mod.rs         camera thread and frame sources
  camera/webcam.rs      USB webcams (nokhwa)
  camera/format.rs      ranking the camera modes
  camera/test_pattern.rs  the --test-pattern image
  print/layout.rs       templates and photo spot detection
  print/compose.rs      filling the spots with photos
  print/printer.rs      running the print command
docs/superpowers/       design and implementation plan
photobooth.example.toml every setting, with its default
```

## Development

```bash
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
```

Continuous integration runs the formatting check, clippy and the tests on
Ubuntu, Windows and macOS for every pull request. `CLAUDE.md` has notes for
AI-assisted sessions, including how to check the screen without a display.

## Roadmap

Not built yet, and natural next steps:

- event text on the print, in the space under the photos;
- other layouts, such as a 2x2 grid of four different photos;
- overlays and frames, GIF / boomerang / video;
- sharing (QR code, email, cloud);
- DSLR cameras (gphoto2, Canon EDSDK);
- an in-app settings screen, installers and release builds.

## License

Not chosen yet.
