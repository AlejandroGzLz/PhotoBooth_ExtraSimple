# Changes after the first booth test: design

> **Changed on 2026-12-09:** [the print color design](2026-12-09-print-color-design.md) extends decision 6 (a «Color de la impresión» button in the bottom row of «Configuración», and the two texts that say why there is no margin now speak of the color too) and decision 7 (`impresoras.toml` also keeps each printer's colors).
>
> **Changed on 2026-12-17:** [the print tone and margins design](2026-12-17-print-tone-and-margins-design.md) replaces decision 7's single margin with a margin per side, kept as a table per printer (its decisions 4 to 6), and takes the margin row out of decision 6's «Configuración» (its decision 7).

- **Date:** 2026-12-08
- **Status:** approved by the owner on 2026-12-08, with one change
  (decision 14).
- **Builds on:** the [photobooth design](2026-12-04-photobooth-design.md), the
  [event setup design](2026-12-04-event-setup-design.md) and the
  [maintenance design](2026-12-05-maintenance-design.md) (all merged; the
  last in PR #3, merge commit 7fd8bd9). Everything there still holds unless
  this document changes it. Decision 13 lists what it changes in them.
- **Mockups:** the owner's design canvas,
  <https://claude.ai/artifact/BMQYqYmupGC2DYRtjCTnBs>, page "Cambios del 8 de
  diciembre"; copies in [2026-12-04-backgrounds/](2026-12-04-backgrounds/)
  (decision 13).

## Intent and why

The owner tried the program on a real booth: Windows, a 24" ViewSonic TD2423D
multi-touch monitor at 1920 × 1080, landscape, a Canon G1010 printing 4 × 6
photo paper without borders. They came back with these notes (quoted):

1. *"Agregar un icono al programa, sencillo y reconocible."*
2. *"El programa no abre en pantalla completa en automatico, ocupa
   aproximadamente 3/4 de la pantalla."*
3. *"algunas teclas del teclado virtual no funcionan, particularmente en la
   segunda fila, o son dificiles de activar."*
4. *"el feed de la camara se muestra en espejo, y luego al tomar la foto se
   revierte a la orientacion real. lo puedes dejar en espejo para no confundir
   a la gente."*
5. *"agregar un mensaje sobrepuesto al iniciar el evento «Mantener precionada
   esta esquina para regresar al menu» durante unos 5 segundos
   aproximadamente. incluye una flecha que apunte a la esquina."*
6. *"Agregar mas confetti al visual de fondo de confetti, para que este mas
   poblado de color/movimiento."*
7. *"al realizar la impreción en una hoja 4x6 la imagen se sobrepaso de los
   bordes, por lo que no se vio completa la imprecion, recorto aproximadamente
   1 milimetro de todos los lados. puede que esta variacion cambie de
   impresora a impresora. estaria ideal dar la opcion de agregar padding a los
   lados"*

And in the conversation: *"se sintio que la espera es corta, tal vez aumentar
la cuenta regresiva de 5 segundos a 7"*, and for the margin: *"si puedes mejor
agrega un boton que se llame configuracion, y adentro pon el mantenimiento y
el margen de la impresora"*. Approving this design, they added: *"El la
pantalla principal del evento dice click a un boton, pero no hay un boton
marcado. Puedes quitar esto y solo decir click a la pantalla"*.

The principle of the whole program still rules: the owner never has to
troubleshoot, and a touchscreen alone is enough to run an event. Most of
these notes are places where the booth asked too much of the people in front
of it: a window that has to be maximized by hand, keys that need a careful
finger, a picture that flips under the guests, a way back to the menu nobody
knows about, a print that loses its edges.

### What was found

- **The window.** `main.rs` asks for a fullscreen window *and* an inner size
  of 1280 × 720. eframe creates the window fullscreen, then egui-winit applies
  the builder's inner size with `request_inner_size`; on Windows, winit's
  `SetWindowPos` then shrinks the borderless fullscreen window to 1280 × 720
  pixels at 100 % scaling (two thirds of the screen's width) while winit
  still believes it is fullscreen, so F11 or `Fullscreen(true)` cannot fix it.
- **The keyboard.** Three causes, all confirmed in the sources of egui 0.38,
  egui-winit 0.38 and winit 0.30.13; none is specific to the second row:
  1. A key types on egui's *click*: the finger must lift within 0.8 s and
     within 6 points of where it came down (`InputOptions::max_click_dist`
     and `max_click_duration`). That is about 2 mm on the booth's screen. A
     finger that slides a little or stays a little longer types nothing.
     Reproduced under Xvfb with the mouse: an 8-point slide or a 1-second
     hold types nothing.
  2. winit reports every finger (`WM_POINTER*` → `WindowEvent::Touch`), but
     egui-winit turns only the *first* finger into the pointer: while one
     finger is down, a second finger's touch produces no pointer press at
     all, so typing fast with two fingers loses keys.
  3. The 10-point gaps between keys type nothing: about a quarter of the
     keyboard's surface (keys 91 × 56 in cells of 101 × 66).

  The window being two thirds of the screen made every key a third smaller
  too.
- **The mirror.** Only the live view follows `mirror_preview`; the frozen
  frame after each shot (`Phase::Captured`, painted with `false`) and the three
  photos in «Procesando…» (full UV) show the real orientation, so the picture
  flips under the guests.
- **The print.** `place_on_page` fits the print into the printable area the
  driver reports (`HORZRES` × `VERTRES`). For borderless paper the Canon
  driver reports an area slightly larger than the paper (its "amount of
  extension"), so about 1 mm of each side lands off the paper. The amount
  depends on the printer and its driver settings, so it has to be adjustable
  per printer.
- **The icon.** `photobooth.exe` has no icon resource, so Windows shows the
  generic program icon on the file and its shortcut, and eframe gives the
  window egui's own logo (`load_default_egui_icon`) because the program sets
  none.

## Goals

1. **The program opens fullscreen** on the booth's monitor, by itself.
2. **Every touch on a key types that key**, however long the finger stays,
   however it slides, with any number of fingers, and also between keys.
3. **Taps on the other buttons forgive a sloppy finger:** a few millimeters
   of slide and a couple of seconds of hold still count as a tap.
4. **The camera picture never flips on screen:** the live view, the frozen
   frame and the three photos in «Procesando…» are all mirrored (by default).
5. **A longer countdown:** 7 seconds by default.
6. **A «Configuración» button** on the event screen opens a panel with the
   printer (its margin, its maintenance) and the program (today's
   maintenance).
7. **A printer margin**, per printer, from 0 to 5 mm, so that the print fits
   inside the paper.
8. **The way back is named "el menú":** «¿Volver al menú?».
9. **When the event starts,** a hint shows for about 5 seconds where to hold
   to go back to the menu, with an arrow to the corner.
10. **More confetti:** three times as many pieces, more colors, livelier.
11. **A program icon** (design A, "la cámara"): on the file, its shortcut,
    the taskbar, Alt+Tab and the window.
12. **The start screen asks only for a tap:** the booth has no marked
    button.

## Non-goals

- No change to the saved photos, the saved print or the print preview's look.
  The margin changes only where the print lands on the page.
- One margin for all four sides; no per-side margins, no margins for an
  owner's print command (`print_command`), no margin when nothing prints.
- The keyboard keeps its layout, sizes and keys. No key repeat, no long-press
  accents, no swipe typing.
- The event screen keeps its title «Configuración del evento».
- The hint shows only when «Comenzar evento» opens the booth screen, never
  after «Seguir con el evento» and never during a session. No setting turns
  it off.
- The curtain and the fireworks stay as they are.
- The margin and the program's maintenance are only reachable from the event
  screen, as the maintenance is today.

## Anti-goals

- A key that types twice for one touch, or types a key nobody touched (a palm
  resting on the keyboard is the one accepted exception).
- A margin that changes the saved print in `impresiones/` or the preview.
- A hint that swallows a guest's first tap or covers the countdown.
- A fix that asks the owner to change Windows settings (display scaling,
  touch settings) to work.
- A new DLL or runtime dependency in `photobooth.exe`: the `dumpbin` check for
  `VCRUNTIME140.dll`/`MSVCP*.dll` must stay green.

## Constraints

- Rust 2024, eframe/egui 0.38 with the `glow` renderer; harfrust, skrifa and
  vello_cpu stay at egui's versions. `ui::ui_scale` keeps zooming egui so the
  window measures at least 1280 × 720 points; on the booth (1920 × 1080 at
  100 %) one point is 1.5 pixels, about 0.42 mm.
- Positions and sizes come from the mockups, in a 1280 × 720 design box.
- On-screen text in Spanish, speaking as "tú", quoted exactly as below; code,
  comments, logs and docs in English.
- No new runtime dependency. One new *build* dependency for the icon
  (decision 11), the only clear way to put an icon resource in the program.
- CI (fmt, clippy `-D warnings`, tests `--locked` on Ubuntu, Windows and
  macOS; the Windows release build, its `dumpbin` check, the seal and its
  check) stays green. Tests never print and never open windows.
- Windows-only code can only be built by CI here (CLAUDE.md, Gotchas).

## Approaches considered

### The keyboard (the owner chose A)

- **A. Type when the key is touched (chosen).** A finger's touch-down types
  its key at once; every finger counts on its own; the gaps belong to the
  nearest key. Holding and sliding stop mattering. Trade-off: no "slide off
  to cancel" as on a phone; «Borrar» fixes a wrong key.
- **B. Type when the finger lifts, with generous rules.** Track each finger
  from its touch-down and type the key it came down on when it lifts, however
  long or far. Feels like a phone, but a little slower for fast typing, and a
  touch that Windows cancels (it happens) loses its key.
- **C. Only loosen egui's click rules.** The smallest change, but it fixes
  neither the second finger nor the gaps.

### The other buttons (the owner chose to loosen them)

Loosen egui's click rules for the whole program (decision 3), or leave them.
The other buttons are larger and tapped less often, but they fail the same
way; the owner chose to loosen them.

### The icon (one sensible way)

An icon resource inside `photobooth.exe` plus the window's icon. The window's
icon alone would leave the file and its desktop shortcut with Windows'
generic icon, which defeats the point of a recognizable program.

### Where the margins are kept (my call)

- **`impresoras.toml`, a small file of its own (chosen):** a setting of the
  machine, written the moment it changes.
- `ultimo-evento.toml`: it holds the last event and is written when an event
  starts; mixing in a machine setting would lose a margin changed without
  starting an event, or save half-filled event fields early.
- `photobooth.toml`: the owner's file, which the program never writes.

### The «Configuración» panel's layout (owner's look, my adjustment)

The owner approved two columns, «Impresora» and «Programa». In the first
mockup each of the program's buttons had its text *under* it; in the fullest
state (the reinstall offered, the repair's confirmation, the longest real
messages) that column is about 850 points tall and cannot fit a 720-point
screen. So in «Programa» each button keeps its text *beside* it, as in
today's panel, and the canvas mockup was updated to show it (decision 6).

The builder check then measured every text with egui 0.38's own layout and
Crimson Pro (at 1.0 and 1.5 pixels per point). The panel leaves 516 points
for the columns at 720. With the mockup's 340 points, «Impresora» with the
maintenance error is 531 tall. So it becomes **360** wide and «Programa»
**760** (*my call*): the tip drops to 4 rows and the column to 509. The
printer's name stays on one row, and a failed margin save takes the note's
place. In «Programa», the note that the program cannot be checked, with the
backup's version and a long date, takes 5 rows at any text width the panel
can give it (4 rows would need 520 points), so the check's text may take 5
rows. The column is then about 479 tall (decision 6).

### The fullscreen fix (one sensible way)

Stop asking for an inner size when the window opens fullscreen. Asking for
fullscreen again after start does nothing (winit thinks it is fullscreen),
and toggling it off and on flickers.

## Decisions

### 1. The window opens fullscreen

- **Opening fullscreen** (`fullscreen = true`, the default): the viewport
  builder has `with_fullscreen(true)` and **no inner size**. With
  `--windowed` or `fullscreen = false` it keeps `with_inner_size([1280.0,
  720.0])` as today.
- **F11 leaving fullscreen** also asks for the 1280 × 720 inner size, so the
  window does not come back at whatever size Windows picked when it was
  created without one. F11 entering fullscreen is unchanged.
- **The log says what the window is** *(my call)*, so the owner can confirm
  it in the black console window: once, on the first frame that knows it,
  and again whenever fullscreen turns on or off, for example `Window: 1920 x
  1080 pixels, fullscreen`.

### 2. The on-screen keyboard types on touch

- **A key types when a finger touches it**: an `egui::Event::Touch` with
  `TouchPhase::Start` at a position on the key, in the frame it arrives.
  With a mouse, a primary `PointerButton` press on the key types it.
- **Every finger counts.** Touch starts are read from the frame's events, not
  from egui's pointer, so a finger that touches while others are down types
  too. Several keys in one frame type in the order their events came.
- **One touch types once.** A touch brings two mouse presses besides its
  `Touch` event, and neither may type:
  - egui-winit turns the first finger into a pointer press, in the same
    frame, right after the `Touch` event;
  - Windows makes a mouse press of its own from the touch. winit registers
    the window for touch (`RegisterTouchWindow`). It passes `WM_LBUTTONDOWN`
    on without asking Windows whether it came from a touch: winit 0.30.13
    never calls `GetMessageExtraInfo`. That press can come a frame or more
    later, possibly when the finger lifts.

  **The rule** *(my call)*: the keyboard ignores mouse presses while a
  finger is down and for **0.5 s after the last finger lifts**. Mouse
  presses at any other time type, so the mouse, and `xdotool` under Xvfb,
  still work.
- **What lies between keys belongs to the nearest key.** A touch inside the
  keys' area (the smallest rectangle around all key rectangles, grown by half
  a gap, 5 points, on each side) types the key whose rectangle is nearest to
  it (distance 0 inside a key). A touch on the panel outside that area types
  nothing.
- **Holding and sliding do not matter:** the key types at touch-down; the
  lift is ignored.
- **The touched key flashes** *(my call)*: a key that types shows the "On"
  look (`Look::On`) for 150 ms, so a finger sees it was taken. «Listo»
  closes the keyboard at once; «Mayús» and «´» keep showing their state.
- **«Mayús»'s double tap** (500 ms) is measured between touch-downs.
- **Closing** follows the same presses: a touch start or a mouse press outside
  the panel and the fields closes the keyboard, and a key or text from the
  real keyboard does, as today. A finger lifted after «Listo» closed the
  keyboard does nothing to what was under it, and neither does the mouse
  press and release Windows makes from that touch. *(My call)*: after the
  keyboard closes, its panel keeps blocking its area, unseen, until every
  finger is up and 0.5 s have passed.
- **The panel still covers what is under it:** a touch on the panel never
  reaches the event screen.

### 3. Taps forgive a sloppy finger, everywhere

When the app starts, egui's input options become:

| Option | Today | New | On the booth |
|---|---|---|---|
| `max_click_dist` | 6.0 points | **14.0 points** | about 6 mm of slide still taps |
| `max_click_duration` | 0.8 s | **3.0 s** | a 3-second hold still taps |

This covers every egui button and choice: «Comenzar evento», the colors and
backgrounds, the drop-downs, the panel's buttons, the question's buttons.
Side effects, accepted: a drag (scrolling a drop-down by touch, selecting
text) starts after 14 points instead of 6, and egui's "long touch" (a
secondary click; the program has no context menus) comes after 3 s. The
on-screen keyboard does not use clicks anymore (decision 2). The guests' tap
and the corner hold have their own rules and do not change.

### 4. The camera picture stays mirrored on screen

With `mirror_preview = true` (the default):

| What | Today | New |
|---|---|---|
| Live view (start, countdown) | mirrored | mirrored |
| Frozen frame after each shot (1.5 s, with the flash) | real | **mirrored** |
| The three photos in «Procesando…» | real | **mirrored** |
| The print in «Procesando…» | as printed | as printed |
| The event screen's camera view | mirrored | mirrored |
| Saved photos and the saved print | never mirrored | never mirrored |

With `mirror_preview = false` nothing is mirrored, as today. The frozen frame
uses the same crop as the live view, flipped the same way.

### 5. A 7-second countdown

- `countdown_seconds` defaults to **7** (still 1 to 10). The countdown shows
  7…1 with a beep each second, as it does for any value.
- A session now takes 3 × (7 s + 1.5 s) = 25.5 s from the tap to
  «Procesando…», which stays 20 s.
- A `countdown_seconds` written in `photobooth.toml` still wins (an owner who
  wrote 5 keeps 5).
- `photobooth.example.toml` shows `# countdown_seconds = 7`.

### 6. «Configuración» replaces «Mantenimiento»

**The event screen** (`Configuracion.dc.html`, behind the panel):

- The bottom row is «Comenzar evento», **«Configuración»**, «Salir», in that
  order for Tab too. «Configuración» takes «Mantenimiento»'s place and look
  (an outlined button, 22 pt, as wide as its text plus 56).
- The printer row keeps the drop-down and its notice
  («Se usa el comando de impresión de photobooth.toml.» or «No hay impresoras
  instaladas: las impresiones solo se guardarán.»). **«Mantenimiento de la
  impresora», its error message and the quick-cleaning tip move into the
  panel.**
- The program's notes ask for «Configuración»:
  - «El programa está dañado. Toca «Configuración» para revisarlo.»
  - «Estás usando el respaldo del programa. Toca «Configuración» para revisar
    el programa principal.»

**The panel** (`Configuracion.dc.html`): the same look as today's panel and
the question (background `#1D1316`, border 2 px `#C7A34F`, corner radius 14,
the screen behind darkened with `rgba(12, 3, 6, 0.62)`), **1232 wide** and as
tall as it needs, centered. Title «Configuración» (40 pt). Two columns, 40
apart, under the title; «Cerrar» at the bottom right. Column headings
«Impresora» and «Programa» are 28 pt in `#E8CD86`.

- **«Impresora»** (left, **360** wide; the mockup's 340 did not fit, see
  "The «Configuración» panel's layout"), top to bottom, 14 apart:
  - When a printer is chosen on the event screen and no print command is set:
    - its name, 22 pt, on one row (a longer name ends in «…») *(my call)*;
    - the margin row: «Margen» (22 pt), a 64 × 64 button «−», the value
      (26 pt, one decimal: «0.0 mm» … «5.0 mm»), a 64 × 64 button «+». «−» is
      disabled at 0.0 and «+» at 5.0;
    - the note «Si la impresora corta las orillas de la foto, súbelo de medio
      en medio milímetro.» (20 pt, `#CBBDA9`), or, in its place while the
      last save failed, «No se pudo guardar el margen; se usará hasta cerrar
      el programa.» in the problem color (decision 7) *(my call)*.
  - When «No imprimir» is chosen, instead of the name and the margin: «No hay
    una impresora elegida. Elige una en la pantalla del evento para ajustar su
    margen.»
  - When `print_command` is set (it wins over the chosen printer), instead of
    the name and the margin: «Se imprime con el comando de impresión de
    photobooth.toml, así que el margen no aplica.»
  - On Windows, always: the button «Mantenimiento de la impresora» (64 tall,
    the column's width), under it the error when it cannot open (the same
    message as today, 20 pt in the problem color, at most **5 rows** and then
    «…»; it ends with Windows' own text, which has no length limit, and the
    log keeps it whole) *(my call)*, then the quick-cleaning tip
    (unchanged: «Limpieza rápida sin computadora: mantén presionado el botón
    REANUDAR/CANCELAR de la impresora y suéltalo cuando la luz de alarma
    parpadee 1 vez.»).
- **«Programa»** (right, **760** wide): the version line under the heading,
  then today's rows, each a **260-wide button with its text beside it (480
  wide, 20 after the button)**: «Revisar el programa», «Reinstalar el
  programa» when offered,
  «Reparar Windows» (Windows only), and «Empezar la reparación» and
  «Cancelar» while the repair asks. Every text, state and rule stays as the
  maintenance design says (its decisions 1, 5 and 6), including «Cerrar»
  being refused while reinstalling.
- **Rows of text** *(my call)*: the check's text («Revisar el programa»'s
  row) may take **5 rows**, then «…»; the other texts in «Programa» keep
  today's 4.
- **It must fit.** The fullest state fits the 1280 × 720 design box with
  nothing overlapping, as `the_fullest_panel_fits_and_nothing_overlaps`
  checks today; buttons are at least 64 tall and texts at least 20 pt. The
  fullest state is:
  - «Impresora»: a printer chosen, the margin's save failure, the
    maintenance error at its 5 rows and the tip;
  - «Programa»: the version line, the check's text at its 5 rows, the
    reinstall offered and the repair's confirmation, their texts at 4 rows.
- **No real message is cut.** Every result «Revisar el programa» can give,
  with the longest date («del 30 de septiembre de 2026»), shows whole. The
  one that needs the most rows is the note that the program cannot be
  checked plus the backup's version: 5 rows at 480 points. The longest by
  characters is the backup being another version, 217 characters in 4 rows.
  Only Windows' own text in an error may end in «…».
- If a fit test needs it, the builder may move up to 20 more points from
  «Programa»'s text to «Impresora» (380 and 460).
- Everything else about the panel stays: Esc closes it, it takes the
  keyboard from the form, the program's jobs report into it.

### 7. The printer margin

- **Values:** 0.0 to 5.0 mm in steps of 0.5 mm; a printer never adjusted has
  0.0. Each tap on «−» or «+» changes it by 0.5 and saves it at once.
- **Which printer:** the one chosen in the event screen's drop-down at that
  moment (before «Comenzar evento» too). Prints use the margin of the event's
  printer; it cannot change during an event (the panel is on the event screen
  only).
- **What it does:** the print is placed in the printable area **minus the
  margin on every side**, fitted without distortion and centered, as today;
  0.0 gives exactly today's placement. Only the page placement changes: the
  saved print and the preview stay as they are.
- **In pixels (Windows):** `round(mm × LOGPIXELSX / 25.4)` on the left and
  right, `round(mm × LOGPIXELSY / 25.4)` on the top and bottom, read with
  `GetDeviceCaps` in `print_page`. If those margins would leave less than half
  the printable width or height (never with 5 mm on photo paper), the margin
  is ignored and a warning is logged. The log line for each print names the
  margin used.
- **Only for a chosen printer** (`PrintTarget::Printer`): a print command and
  «No imprimir» ignore it.
- **Where it is kept:** `impresoras.toml` in the program's folder, next to
  `ultimo-evento.toml` (both are opened relative to the working folder):

  ```toml
  [margins_mm]
  "Canon G1010 series" = 1.0
  ```

  - Written at each change through a temporary file renamed over the old one,
    as `ultimo-evento.toml` is.
  - Read when the program starts. Missing: every margin is 0.0. Unreadable or
    not valid TOML: every margin is 0.0, a warning is logged, and the next
    change replaces the file.
  - A value outside 0–5 is clamped; a value between steps is rounded to the
    nearest half millimeter; a value that is not a number is skipped with a
    warning.
  - Entries of printers that are gone stay in the file (harmless). Printer
    names are kept exactly as Windows lists them.
  - **If saving fails,** the new margin still applies until the program
    closes, and the panel says, in the problem color: «No se pudo guardar el
    margen; se usará hasta cerrar el programa.» It shows in the note's place
    *(my call)*, also after closing and opening the panel, until a later
    change saves. Each save writes every margin, so that save keeps the
    unsaved one too.

### 8. «¿Volver al menú?»

- The question after holding the corner (`Volver.dc.html`): **«¿Volver al
  menú?»**, with the buttons **«Volver al menú»** and «Seguir con el evento».
  Same layout and rules.
- The booth screen's Esc notice: **«Presiona Esc otra vez para volver al
  menú»**.
- The log line becomes `Volver al menú was pressed`.

### 9. The hint when the event starts

`Aviso-Esquina.dc.html`.

- **When:** «Comenzar evento» opens the booth screen. It fades in over 0.4 s,
  stays until 5.0 s, and fades out by 5.6 s; then it is gone until the next
  «Comenzar evento».
- **It ends at once** when a session starts (the countdown begins), when a
  press lands in the corner spot (the hold begins), when the question opens,
  or when the booth screen is left.
- **It takes no input.** Taps reach the booth screen as if it were not there,
  and the 1-second guard after «Comenzar evento» is unchanged.
- **Where:** relative to the screen's top-right corner, like the corner spot,
  so it follows the real corner on screens of other proportions. With `TR`
  the screen's top-right corner and `s` the design scale (`design_scale`),
  in design points:
  - **Static ring:** centered at `TR + (−60, 60)`, outer radius 38, stroke 4
    `#C7A34F`, filled with `#C7A34F` at 18 %.
  - **Pulsing ring:** the same center; its radius grows from 0.85 × 48 to
    1.3 × 48 in 1.4 s and starts again, its 4-point `#E8CD86` stroke fading
    from 90 % to 0 %.
  - **Arrow:** a cubic curve from `TR + (−220, 196)` through
    `TR + (−200, 140)` and `TR + (−152, 108)` to `TR + (−96, 96)`, and the
    head, two lines `TR + (−117, 89)` → `TR + (−96, 96)` → `TR + (−112,
    111)`; stroke 5 `#E8CD86`, round ends.
  - **Label:** «Mantén presionada esta esquina para regresar al menú»,
    Crimson Pro 30 pt, ivory `#F7EEDC`, centered, wrapping, in a box 360
    wide whose right edge is 27 from the screen's right edge and whose top
    is 200 from the top; padding 16 top, 22 sides, 18 bottom; filled
    `#1D1316` at 94 %, border 2 `#C7A34F`, corner radius 14, shadow 0 12 34
    in black at 60 %.
  - The whole hint fades as one.
- **Layers:** above the booth screen's picture, texts and toasts; below the
  corner's hold ring and the question.
- The screen keeps repainting while the hint shows.

### 10. More confetti

The app's confetti follows **`FondoConfetiMas.dc.html` at its defaults**
(`piezas` 210, `colores` «Más colores», `rapidez` 1.4) instead of
`FondoConfeti.dc.html`:

- **Falling pieces:** `round(210 × w × h / 921 600)` for a screen of
  `w` × `h` points: 210 on 1280 × 720 (today 70).
- **Colors:** today's five (`#D57C2F`, `#C7A34F`, `#F3E9D2`, `#E46F84`,
  `#E8CD86`) plus `#EF5A5A`, `#F4D03F`, `#B39DF0` and `#8FD3F5`, picked
  evenly.
- **1.4 times livelier:** the sway's clock runs 1.4 times as fast; a falling
  piece's fall and sway are 1.4 times as fast; every piece's spin and flip
  are 1.4 times as fast. The cannon pieces' flight (gravity, drag, launch
  speed) is unchanged, and a cannon piece starts falling when its downward
  speed passes its unscaled fall speed, as the script's `step()` does.
- **The cannons** in «Procesando…»: 90 pieces from each cannon per burst
  (today 45), at the same times (the first after 0.4 s, then every 3.8 s).
- The curtain and the fireworks do not change.

### 11. The program icon

Design A of `Icono.dc.html` (symbol `ico-a`): a 256 × 256 square with
rounded corners (radius 54, inset 8) filled with a vertical gradient from
`#B3203A` to `#6A0B1A`; a pale gold `#E8CD86` camera body; the lens as two
circles (`#6A0B1A`, then `#1D1316`), an ivory `#F7EEDC` highlight and a
`#6A0B1A` flash window. The paths are the mockup's, unchanged.

- **Files:** `assets/icon.svg` (the drawing), `assets/icon.ico` (16, 20, 24,
  32, 40, 48, 64 and 256 pixels; PNG-compressed entries are fine) and
  `assets/icon.png` (256 × 256), the last two made from the SVG. CLAUDE.md
  says how to make them again.
- **In `photobooth.exe`:** a build script (`build.rs`) embeds `assets/icon.ico`
  as the program's icon resource when the target is Windows, with the
  **`winresource`** build dependency (default features off). For other
  targets it does nothing. It uses the Windows SDK's resource compiler, which
  the `windows-latest` runner has; the resource adds no DLL, so the `dumpbin`
  check stays green, and CI's seal (appended after the build) is unaffected.
- **On the window:** `ViewportBuilder::with_icon` with `assets/icon.png`
  (built in with `include_bytes!`, read with `eframe::icon_data::from_png_bytes`),
  replacing egui's logo. If it cannot be read, a warning is logged and the
  window gets no icon (`IconData::default()`), never egui's.

### 12. What stays as it is

The guests' tap (on press, anywhere), the keys that work like the photo
button (`TRIGGER_KEYS`), the corner spot and its timings (1 s, 5 s, 15 s), the
camera button, the processing time (20 s), the backgrounds' choice, the
templates, the text on the print, the saving and the folders.

### 13. Documentation and mockups

- **README:** the start prompt and "taps the screen" in the guests' steps
  (decision 14); the countdown (7 s, 25.5 s to «Procesando…»); «Configuración»
  and what is in it (the margin, where «Mantenimiento de la impresora» went);
  «¿Volver al menú?» and the Esc notice; the hint; the icon; the mirrored
  frozen frame and photos; `impresoras.toml` among the files the program
  keeps; the settings table's `countdown_seconds` default.
- **CLAUDE.md:** the module map; the mirror convention ("Saved photos and
  prints are never mirrored; on screen the camera's picture is, wherever it
  shows, but the print preview is not"); the walk under Xvfb (the countdown
  timings, «Configuración» in the Tab walk, «¿Volver al menú?», the hint in
  `booth.png`); how to make the icon files again; `build.rs` and
  `winresource` under Gotchas.
- **`photobooth.example.toml`:** `# countdown_seconds = 7`.
- **Mockups:** already done with this design. `Icono.dc.html`,
  `Aviso-Esquina.dc.html`, `Confeti-Mas.dc.html`, `FondoConfetiMas.dc.html`,
  `Configuracion.dc.html` and the updated `Volver.dc.html` are in
  [2026-12-04-backgrounds/](2026-12-04-backgrounds/) and its README. The
  start screens there carry decision 14's text.
- **Older specs:** a line under the header of each says which of its parts
  this document replaces:
  - photobooth design: the mirror rule (its decision on the preview);
  - event setup design: the countdown default (5 → 7), «Procesando…»'s photos
    not mirrored, «Mantenimiento de la impresora» and the tip on the printer
    row, the keyboard typing on click (decision 16), the question's text, the
    start prompt and the camera message's last line (decision 14);
  - maintenance design: the «Mantenimiento» button and panel (now
    «Configuración»), the notes' text.

### 14. The start screen asks for a tap only

The owner, approving this design: the start screen asks guests to press a
button, but the booth has no marked button; it should only ask for a tap.

- **The start prompt** (`idle_prompt`): **«Toca la pantalla para tomar 3
  fotos»**, and **«Toca la pantalla para tomar una foto»** with one shot.
  Same place, size and shadow, on one row as today.
- **The camera message's last line** *(my call, for the same reason)*: **«Se
  vuelve a intentar cada pocos segundos. Toca la pantalla para intentarlo
  ahora.»**
- **The keys keep working:** `TRIGGER_KEYS` (Space, Enter, PageDown, PageUp
  and the arrows) still take the photos, for an arcade button or a clicker
  plugged in later and for the walk under Xvfb. Only the screen stops naming
  a button.

## Architecture

| Where | What changes |
|---|---|
| `src/main.rs` | The viewport: fullscreen without an inner size; the icon |
| `build.rs` (new), `Cargo.toml` | The icon resource on Windows; `winresource` as a build dependency |
| `assets/icon.svg`, `assets/icon.ico`, `assets/icon.png` (new) | The icon |
| `src/config.rs` | `countdown_seconds` default 7 |
| `src/ui/keyboard.rs` | Typing on touch-down, every finger, the nearest key, the flash |
| `src/ui/mod.rs` | The input options at start; F11's windowed size; the window log; the Esc notice; the margins in the app's state and in print jobs |
| `src/ui/booth_screen.rs` | The mirror in `Captured` and «Procesando…»; the question's texts; the hint; the start prompt and the camera line (decision 14) |
| `src/ui/event_screen.rs` | «Configuración» in the bottom row; the printer row without the maintenance button and tip |
| `src/ui/maintenance.rs` | The panel becomes «Configuración» with its two columns (it may move to a module with a better name; the module map says where) |
| `src/print/` | The margins file (load, save, clamp) and the placement with a margin, both pure and tested; `windows.rs` applies the margin |
| `src/program.rs` | The notes' text |
| `src/ui/backdrop.rs` | The confetti's amount, colors, speed and cannons |

The pure parts carry the tests, as everywhere in the program: the placement
with a margin, the margins file, the key under a touch, which presses type
(touch starts, mouse presses, the two duplicates), the hint's fade, the mirrored
UV, the confetti's numbers, the panel's layout.

## Error handling

- **`impresoras.toml`** missing, unreadable, invalid or not writable:
  decision 7. The program never stops over it.
- **The icon PNG** that cannot be read: a warning, no window icon.
- **A margin too large for the page:** ignored, with a warning.
- **«Mantenimiento de la impresora»** that cannot open: today's message, now
  in the panel's «Impresora» column, at most 5 rows on screen and whole in
  the log, as today.
- **Windows' mouse press made from a touch:** never types and never presses
  what the keyboard uncovered when it closed (decision 2).
- **The window** that does not come up fullscreen: the log line of decision 1
  shows its size, to tell on the booth.

## Testing

Unit tests (new behavior starts with a failing test):

- **Fullscreen:** the window options for fullscreen have no inner size; the
  windowed ones have 1280 × 720; leaving fullscreen asks for 1280 × 720.
- **Keyboard:**
  - a touch start on a key types it once, with egui-winit's pointer press in
    the same frame;
  - a mouse press while a finger is down, or 0.3 s after it lifted, in a
    later frame, types nothing; a mouse press 0.6 s after the last lift, or
    with no touch at all, types;
  - after «Listo» closes the keyboard at a touch start, a mouse press and
    release at the same place 0.1 s after the lift reach nothing under the
    panel;
  - a press held 2 s, or slid 20 points, types once, at the press;
  - two touch starts with different ids in one frame type two keys in order;
  - a second finger's touch start while the first is down (no pointer press)
    types;
  - a touch in the gap between two keys types the nearer one; one on the
    panel outside the keys' area types nothing;
  - «Listo» on press closes; a touch start outside the panel and the fields
    closes;
  - «Mayús» double tap measured between presses;
  - the existing tests move from clicks to presses.
- **Taps:** the options the app sets are 14 points and 3 s; an egui button
  clicked with a 10-point slide and a 2-second hold.
- **Mirror:** the frozen frame and «Procesando…»'s photos use flipped UV with
  `mirror_preview`, not without; the print never.
- **Countdown:** the default is (7, 20). The test that reads a non-default
  `countdown_seconds` from a file uses a value other than 7.
- **Configuración:** the fullest panel (decision 6) fits at 1280 × 720 and
  1280 × 960 with nothing overlapping; every result of «Revisar el programa»
  with the longest date shows whole (the note that the program cannot be
  checked, with the backup's version, in 5 rows); the maintenance error
  stops at 5 rows; a long printer name stays on one row; the save failure
  takes the note's place; the three «Impresora» states (a printer, «No
  imprimir», a print command); «−» and «+» disabled at the ends; the notes'
  new text.
- **Margin:** the placement with 0 equals today's; 1 mm at 300 and 600 dpi
  shrinks and centers; a margin that leaves less than half is ignored; the
  file round-trips; missing, invalid, out-of-range, between-steps and
  non-number values; a save that fails keeps the value.
- **Start screen:** `idle_prompt(3)` and `idle_prompt(1)` give decision 14's
  texts.
- **Question:** the texts «¿Volver al menú?» and «Volver al menú»; the Esc
  notice.
- **Hint:** the fade at 0, 0.2, 0.4, 5.0, 5.3 and 5.6 s; it ends when a
  session starts or the corner is pressed; it does not end the 1-second
  guard; its pieces sit relative to the top-right corner at 1280 × 720 and
  at another proportion.
- **Confetti:** 210 falling on 1280 × 720 and 473 on 1920 × 1080; 180 flying
  after a burst; the nine colors; the speed factor in `step()`.
- **Icon:** `assets/icon.ico` holds the eight sizes; `assets/icon.png` reads
  as 256 × 256.

The walk under Xvfb (CLAUDE.md) is run once with its new timings and texts.
The Windows CI jobs build the icon resource.

## To check on the real booth

1. The program opens fullscreen on the 1920 × 1080 monitor, and the console
   says `Window: 1920 x 1080 pixels, fullscreen`. F11 twice comes back
   fullscreen.
2. The keyboard by touch: fast with two fingers, slow, sliding, holding,
   between keys, on every row. The flash shows on each key. No letter comes
   out twice, and «Listo» never presses what was under it.
3. The other buttons with sloppy taps: the colors, «Comenzar evento», the
   panel's «−» and «+», the question.
4. The margin: a print with 0.0 mm and one with 1.0 mm on the Canon G1010;
   with the right margin the whole print shows. The margin is still there
   after closing and opening the program.
5. The icon on the desktop (the file and its shortcut), the taskbar, Alt+Tab
   and the title bar.
6. The hint for about 5 seconds after «Comenzar evento»; a tap during it
   starts the photos.
7. The confetti stays smooth on the booth's PC, also with the cannons in
   «Procesando…».
8. The frozen frame and the three photos stay mirrored; the print does not.
9. The countdown: 7 to 1 with a beep each.
10. The start screen says «Toca la pantalla para tomar 3 fotos».

## Left to the builder

- How the keyboard tells egui-winit's press and Windows' press apart from a
  real mouse, within the rule of decision 2 (fingers down, then 0.5 s), and
  how its panel keeps blocking after it closes.
- Names and module placement (where the margins and the panel live).
- If `winresource` cannot find the resource compiler on CI, `embed-resource`
  does the same job; say which in CLAUDE.md.
- Moving up to 20 more points from «Programa»'s text to «Impresora» if a fit
  test needs it (decision 6).
- How the icon's PNGs are made from the SVG (for example Chromium through
  Playwright, which the container has), as long as CLAUDE.md says how.
