# Event setup, Spanish screens and direct printing: design

> **Changed on 2026-12-08:** [the booth-feedback design](2026-12-08-booth-feedback-design.md) replaces the countdown default (5 to 7 seconds), «Procesando…»'s photos not mirrored (now mirrored), «Mantenimiento de la impresora» and the tip on the printer row (now in «Configuración»), the keyboard typing on click (decision 16; it now types on touch-down), the question's text («¿Volver al menú?»), the start prompt and the camera message's last line (decision 14).

- **Date:** 2026-12-04
- **Status:** approved by the owner on 2026-12-04. Decision 15 (the three
  backgrounds) was added the same day, from the mockups the owner chose.
  Decision 16 (a booth with only a touchscreen) was added on 2026-12-05 at
  the owner's request.
- **Builds on:** [the first design](2026-12-04-photobooth-design.md), the MVP
  merged in PR #1. Everything there still holds unless this document changes
  it.

## Intent and why

The owner runs photobooth cabins at parties (quinceañeras, weddings). Their
previous system worked like this:

- Before the party, an operator typed the event's names, set in the Windows
  font Vani.
- During the party, every guest's 4x6 print came out automatically, with no
  dialog, on a Canon PIXMA G1110 connected by USB.

After the first version was built, the owner asked for the same workflow in
this app, made simpler for the staff. (The owner has not run the first version
on a booth yet.)

- The staff configure the event on one screen when the app opens. Then the
  guests use the booth screen.
- Guests get a calm, clear sequence:
  - 5 seconds to pose, with a beep each second;
  - then a 20-second "Procesando…" pause that shows their three photos, so
    each print is sent before the next group starts.
- The operator types at most two lines of text, and the app sizes them by
  itself.
- Each event's photos are easy to find later, and old ones are cleaned up
  automatically.

The owner considered moving the cabins to Linux Mint but chose to stay on
Windows: the printer's deep cleaning and ink flush exist only in Canon's
Windows software. This work targets Windows only.

## Goals

These are the owner's requests, with the decisions the conversation settled:

1. All on-screen text is in Spanish.
2. The countdown is 5 seconds instead of 3. A beep sounds each second, and a
   different sound plays when the photo is taken.
3. After the last photo, "Procesando…" shows for 20 seconds, with previews of
   the three photos. The button does nothing during that time. The owner
   first asked for 10 seconds, then raised it to 20 and asked for the
   previews.
4. Photos are saved in one folder per day, so one event's photos are easy to
   find. Folders older than one year are deleted automatically.
5. The camera picture is cropped to a square, and the saved originals are
   square.
6. The print images are saved too. The owner first asked to keep only the
   originals, then reverted that "para facilitar el flujo del sistema".
7. When the app opens it shows the event configuration. After confirming, it
   shows the production screen the guests use.
8. Event text has up to two lines, labeled "Texto 1era línea:" and "Texto 2da
   línea:".
   - A line that is empty or only spaces is dropped, and the other line fills
     the whole space.
   - Each line's size adjusts by itself so the text never leaves the template,
     taking the space between the lines into account.
   - The text is centered.
9. One font: Crimson Pro. The owner picked it from a comparison of free fonts
   similar to Vani. Three colors: D57C2F, C7A34F and 3B3B3B.
10. Templates are kept in a local folder and chosen before the event. All the
    owner's templates share one layout. Only the logo at the bottom and the
    decoration color change (for example, orange instead of gold).
11. Prints go to the Canon PIXMA G1110 automatically, with no window.
12. The app has a shortcut to the printer's maintenance functions. The owner
    also asked whether the app could start them directly; decision 11
    explains why it cannot.

## Non-goals

- Linux and macOS as booth systems. The app still builds and runs on them for
  development and CI, but without native printing or sounds.
- An installer, or starting the app automatically with Windows.
- A template editor, or templates with a different structure. The text
  position is fixed (decision 3).
- Choosing the font or the text size by hand.
- Starting deep cleaning or ink flush from the app. Canon documents no way to
  start them other than clicking in its own tool.
- Several copies per print, or choosing the paper size in the app. The
  printer's own settings decide the paper.

## Anti-goals

- A print that comes out wrong without anyone noticing, for example:
  - text outside its box;
  - the previous event's names;
  - a cropped photo;
  - a "Save as" dialog taking over the screen.
- Deleting photos that should have been kept, for example because the
  computer's clock is wrong.
- Anything on the guest screen that needs reading or a decision.
- A screen that freezes while printing, saving, deleting or loading a
  template.

## Constraints

- **Booth hardware:**
  - Windows 10 or 11.
  - Canon's own G1110 driver installed.
  - 4x6 photo paper.
  - A keyboard for the operator, unplugged while guests use the booth. The
    booth may also have no keyboard at all, only a touchscreen
    (decision 16).
- **Conventions from the first design:**
  - Pure functions carry the tests; the screen and hardware code stay thin.
  - Failures are shown in plain language and recovered from.
  - Nothing is ever overwritten.
- **Language:** code, comments, logs, docs and commit messages stay in
  English. On-screen text is in Spanish, which changes the convention in
  CLAUDE.md.
- **Dependencies:** new ones need a clear reason. Each one is named below.
- **CI:** it keeps building, linting and testing on Ubuntu, Windows and
  macOS.
- **Font license:** Crimson Pro is under the SIL Open Font License 1.1. It can
  be bundled in the app, and its license file ships with it.

## Approaches considered

### Booth system

- **Options:** Windows only, or Windows and Linux.
- **Chosen:** Windows only (the owner's decision).
- **Why:** Linux has no official Canon driver for the G1110, and deep
  cleaning and ink flush exist only in Canon's Windows tool.

### Printing

- **Options:**
  - **Print from the app** with Windows' own printing (GDI).
  - Let a separate program print the saved file: Paint's `/pt`, a PowerShell
    script, or a "hot folder" watcher.
- **Chosen:** print from the app.
- **Why:**
  - No extra program and no dialogs.
  - The app controls how the image fills the page, and it knows when the job
    was handed to Windows.
  - Paint uses its own page setup and margins.
  - Scripts and watchers are more pieces that can fail.

### Beeps

- **Options:**
  - **Windows' sound API, playing tones the app generates.**
  - A cross-platform audio library (rodio).
- **Chosen:** Windows' sound API.
- **Why:** it is one call, with no audio library to build. rodio was only
  worth it while Linux was an option.

### Event text

- **Options:**
  - **The app draws the text into the print with a bundled font.**
  - Use Vani from the booth's Windows.
- **Chosen:** draw it with the bundled Crimson Pro.
- **Why:**
  - The prints come out identical on every computer.
  - Vani is an optional Windows font: it is not always installed, and it
    cannot be shipped with the app.

### Text sizing

- **Options:**
  - **Each line gets the largest size that fits its own box** (using the
    font's line height and the line's width).
  - Both lines share the same size.
- **Chosen:** each line on its own.
- **Why:** the owner asked for each line to adjust, and the owner has seen a
  mock of this rule.

### Maintenance

- **Options:**
  - **A button that opens Canon's maintenance tool.**
  - Sending maintenance commands to the printer directly.
- **Chosen:** open Canon's tool.
- **Why:**
  - Canon publishes no commands for deep cleaning or ink flush.
  - The only known command is normal head cleaning (from Gutenprint), and
    the printer's own button already does that.

## Decisions

### 1. Two screens

The app has two screens in the same fullscreen window:

- **Configuración del evento** (the event screen) is for the operator. It
  shows when the app starts.
- **The booth screen** is for the guests. It is the existing screen, now in
  Spanish.

Moving between them:

- "Comenzar evento" on the event screen switches to the booth screen.
- On the booth screen, pressing Esc twice within two seconds goes back to the
  event screen.
  - The first press shows "Presiona Esc otra vez para volver a la
    configuración".
  - A session in progress is abandoned. Photos already taken stay saved.
  - Holding the screen's top-right corner for 5 seconds also goes back, after
    a question (decision 16).
- On the event screen, the "Salir" button closes the app. Pressing Esc twice
  there also closes it.
- The app also goes back to the event screen by itself when a new event day
  has started and the booth has been idle for 2 hours (decision 8).

The keyboard (the owner's answer):

- The booth has a keyboard, but only the operator uses it, to configure the
  event. It is unplugged when the guests start.
- So the booth screen needs no keyboard: the guest button and screen taps
  are enough.
- To get back to the event screen during an event, the operator plugs the
  keyboard back in and presses Esc twice.
- Changed on 2026-12-05 (decision 16): the booth may have no keyboard at
  all. Holding the top-right corner for 5 seconds, then answering a question,
  also leads back, and an on-screen keyboard types the event text.

Other behavior:

- The mouse pointer is visible on the event screen. On the booth screen it is
  hidden when fullscreen.
- The camera starts with the app and keeps running on both screens, so it is
  ready when the event starts.
- The guest button and screen taps start sessions only on the booth screen.
  The guest button types Space or Enter. Trimming the text fields (decision 3)
  removes any stray spaces it adds at the ends.

### 2. The event screen

From top to bottom (the builder decides the exact look; it should read
clearly from a meter away). Every control works with a mouse or a touchscreen
and also with the keyboard alone *(my call)*:

- Tab moves between controls.
- Enter or Space presses the focused one.
- The arrow keys change the focused list or color.

Accents and ñ come from the Windows keyboard layout, or from the on-screen
keyboard (decision 16).

- **Plantilla:** a drop-down list.
  - The first entry is "Plantilla sin logos (incluida)".
  - Then come every `.png`, `.jpg` and `.jpeg` file in the templates folder,
    sorted by name and shown without the extension.
  - The list is re-read each time it opens, so a template copied in while the
    app runs shows up.
  - Next to the list, **"Abrir carpeta de plantillas"** creates the folder if
    needed and opens it in File Explorer.
- **Texto 1era línea:** and **Texto 2da línea:** single-line text fields, at
  most 40 characters each.
- **Color del texto:** three swatches:
  - "Naranja" (D57C2F)
  - "Dorado" (C7A34F)
  - "Gris oscuro" (3B3B3B)
- **Fondo:** the background of the guests' screen, also as three round
  buttons: "Telón rojo" (the default), "Confeti" and "Fuegos artificiales"
  (decision 15).
- **Impresora:** a drop-down list of the printers installed in Windows, plus
  "No imprimir".
  - Next to it is **"Mantenimiento de la impresora"** (decision 11).
  - On other systems the list holds only "No imprimir".
  - When `print_command` is set, this row says the print command from
    `photobooth.toml` is used.
- **The preview:**
  - The print as it will come out: the template's photo spots empty, and the
    event text drawn.
  - It updates within about a quarter of a second of any change.
  - Next to it is a small live view of the camera with its state: "Cámara
    lista", "Iniciando la cámara…", or the failure reason.
- **A date and folder line:** today's date written out ("Hoy es viernes 4 de
  diciembre de 2026") and where the photos will go ("Las fotos se guardan
  en: C:\…\fotos\2026-12-04"). Showing the date lets the operator notice a
  wrong clock, which matters for folders and deletion.
- **"Comenzar evento"**, large. It is disabled while the chosen template is
  loading or cannot be used, and the screen says why.
- **Messages:**
  - the banners the app already shows (bad settings file, folder not
    writable);
  - the results of the yearly cleanup (decision 9).

**What the screen remembers.** Pressing "Comenzar evento" writes the choices
to `ultimo-evento.toml` in the folder the app starts in, next to
`photobooth.toml`. It holds the template, both lines, the color, the
background, the printer and the event day. When the app opens:

- **Template, color and printer** come from that file when they are still
  available. Otherwise the app uses:
  - the included template;
  - the color the template suggests (decision 4);
  - Windows' default printer.

  A remembered "No imprimir" stays "No imprimir".
- **The background** always comes from that file (all three are built in);
  without the file it is "Telón rojo".
- **The two lines** come from that file only when the remembered event day is
  today's event day (decision 8). A restart in the middle of a party keeps the
  names. The next event starts with empty lines, so the previous family's
  names are never printed by mistake.
  - Restored lines are marked under the fields: "Texto recuperado del evento
    de hoy. Cámbialo si es otro evento." This covers a second event on the
    same day *(my call)*.

If the file is missing or unreadable, the app ignores it silently and uses
the defaults.

**Warnings under the text fields:**

- Characters the font cannot draw (an emoji, for example) are listed: "Estos
  caracteres no se pueden imprimir: 😀". They are left out of the print.
- When a line has to be drawn smaller than 32 pixels (about 2.7 mm) to fit:
  "La línea es muy larga; se imprimirá pequeña."

### 3. Event text on the print

**The text boxes.** In the owner's 1200 x 1800 templates, the text goes
between the two gold lines under the photos. In the left strip, the lines
were measured at:

- y = 1370–1374 (x 99–497);
- y = 1564–1568 (x 124–472).

In the right strip they are 600 pixels further right. Each strip's text box
is:

| | x | y | width | height |
|---|---|---|---|---|
| Left strip | 108 | 1385 | 380 | 168 |
| Right strip | 708 | 1385 | 380 | 168 |

For a template of another size, x values and widths scale with its width
divided by 1200; y values and heights scale with its height divided by 1800.
Both strips get the same text.

**Which lines.** Each field is trimmed. Lines that are empty after trimming
are dropped, and the rest keep their order. With no lines, there is no text.

**Fitting:**

- With one line, its box is the whole text box.
- With two lines, each gets the top or the bottom half, minus a 10-pixel gap
  between them: (168 − 10) / 2 = 79 pixels each.
- Each line's size is the largest at which:
  - its shaped width, with the font's kerning, fits the box width; and
  - the font's line height (ascender plus descender) fits the box height.
- Each line is centered horizontally and vertically in its box.
- Drawing is clipped to the box, so nothing ever lands outside it.

This is the rule behind the mock the owner saw.

**Drawing.** Glyph outlines are filled with anti-aliasing and blended over
the template in the chosen color. Each pixel moves from the template's color
toward the text color by the glyph's coverage.

**The font.** The app embeds Crimson Pro's variable font file from Google
Fonts (`CrimsonPro[wght].ttf`, about 250 KB) as
`assets/fonts/CrimsonPro.ttf`, with its `OFL.txt` next to it. The file's
default outlines are the Regular weight, the one in the owner's comparison,
so no font-variation support is needed.

**The libraries.** egui 0.38 already compiles a text shaper (harfrust 0.15),
a font reader (skrifa 0.49) and a 2D rasterizer (vello_cpu 0.4). The app
uses these three directly, at the same versions, so no new crate is built:

- harfrust shapes the line. Kerning matters at these sizes, for example "Va"
  in "Valentina".
- skrifa provides the glyph outlines.
- vello_cpu fills them.

Use the way epaint 0.38 rasterizes its own glyphs as the reference. If
vello_cpu's interface turns out to be unsuitable for drawing into an image,
fall back to ab_glyph_rasterizer (small, no dependencies) and note the
reason.

### 4. Text color

When a template is chosen, the app suggests the text color that matches its
decoration:

- It averages a small patch of the top gold line, centered at x 298, y 1372
  in a 1200 x 1800 template.
- It picks the closest of the three colors if that color is within an RGB
  distance of 60. Otherwise it keeps the current color.

The owner's template is exactly C7A34F, so it suggests "Dorado". An orange
template suggests "Naranja". The operator can always pick another color. When
the app opens with the same template as last time, the remembered color wins
over the suggestion.

### 5. Templates

- **Folder:** templates live in `plantillas`, relative to the folder the app
  starts in, like `fotos` (setting `templates_dir`).
- **The included template:** "Plantilla sin logos (incluida)" is the owner's
  `Plantilla_sin_logos.png`. It moves from the repository root to
  `assets/print-template.png` and is embedded in the app. It replaces the
  drawn built-in template, so the app looks right with no templates folder at
  all.
- **Loading:** choosing a template loads it in the background: decode it,
  find the photo spots, suggest the color. The preview shows that it is
  loading meanwhile.
- **A template that cannot be used** shows why under the list ("No se
  encontraron los espacios para las fotos"), and "Comenzar evento" stays
  disabled.
- **Photo spots** are found as today: large solid-color boxes, where a row of
  spots shares one photo. The text boxes are fixed (decision 3).
- **The `print_template` setting goes away:** the template is chosen on the
  event screen.

### 6. Countdown and sounds

- **Countdown:** the default becomes 5 seconds (`countdown_seconds`, still 1
  to 10).
- **The sounds:**
  - A short beep sounds when each number appears: 5, 4, 3, 2, 1.
  - A different, longer sound plays when the photo is taken.
  - Starting values: 880 Hz for 150 ms, and 1320 Hz for 300 ms. Each has a
    few milliseconds of fade in and out, so it doesn't click. The builder may
    tune them.
- **Timing rules:**
  - Each number beeps once.
  - If the screen stalls past a number, that beep is skipped rather than
    played late.
  - The photo's sound always plays with the photo.
  - The session state machine announces "number N appeared" and "photo taken"
    as actions, so these rules are tested without a clock or a speaker.
- **Playback on Windows:**
  - The app generates the tones as WAV data once and plays them with
    `PlaySoundW` (`SND_MEMORY | SND_ASYNC | SND_NODEFAULT`).
  - The buffers live for the whole run (in a `static`), because asynchronous
    playback reads them after the call returns.
  - A computer without sound simply stays silent.
  - On other systems there is no sound.
- **New setting:** `sound` (default `true`) turns the sounds off.

### 7. "Procesando…"

The review phase becomes "Procesando…":

- **After the last photo's 1.5-second pause,** the screen shows:
  - "Procesando…" at the top;
  - the session's three photos, large and side by side, in the order they
    were taken. They are the square pictures that were saved, not mirrored,
    so guests see what goes on the print. They appear at once, because the
    photos are already in memory;
  - the finished print to the right of the photos, upright, as soon as it is
    composed. Until then its place says "Preparando tu impresión…";
  - under the photos, a bar showing the time left;
  - under the bar, the print's state: "Enviando a la impresora…", then
    "¡Listo! Recoge tu foto en la impresora." once the job is handed to
    Windows, or an error in red. With "No imprimir" it says "Tu foto quedó
    guardada."
- **The mock** the owner saw (photos on the left, print on the right, bar
  and state under the photos) is the reference arrangement.
- **Timing:** it lasts 20 seconds (new setting `processing_seconds`, 1 to 60,
  default 20, replacing `review_seconds`). Button presses are ignored the
  whole time. Then the booth returns to the start.
- **The start screen:**
  - It no longer shows the photo folder; that moves to the event screen.
  - Its prompt becomes "Presiona el botón o toca la pantalla para tomar 3
    fotos".

### 8. Saving: folders per day, square originals

- **Photos folder:** the default becomes `fotos` (setting `output_dir`).
- **Where a session goes:** its photos go to `fotos/AAAA-MM-DD/`, and its
  print goes to `fotos/AAAA-MM-DD/impresiones/`.
- **The event day** is the date of a moment minus 6 hours, so the day
  changes at 6 a.m., not at midnight.
  - It is fixed when "Comenzar evento" is pressed and kept while the booth
    screen is open *(my call)*. A party from 8 p.m. to 3 a.m. stays in one
    folder, and so does one that runs past 6 a.m.
  - A restart at 1 a.m. gets the same day again.
- **A new day while the app is open** *(my call)*. Example: a laptop closed
  after a party and opened at the next one, with the app still on the booth
  screen.
  - The app goes back to the event screen by itself when both hold:
    - no session has started for 2 hours (counted from "Comenzar evento" when
      there was none);
    - today's event day is no longer the event's day.
  - There the two lines are empty, and the screen says "Empezó un nuevo día:
    escribe el texto del nuevo evento." Template, color and printer stay.
  - The 2 hours are measured with the wall clock, because the monotonic clock
    may stop while the computer sleeps.
  - A party running past 6 a.m. is not interrupted while guests keep using
    the booth.
- **The saved original** is the camera picture cropped to the shape of the
  template's photo spots.
  - That is square in the owner's templates: for example, 1080 x 1080 from a
    1920 x 1080 camera.
  - It matches what the preview showed and what the print uses.
  - It is still never mirrored.
- **Unchanged:**
  - file names (`photobooth_AAAAMMDD_HHMMSS_N.jpg` and `…_print.jpg`);
  - never overwriting a file.
- **Write check:** "Comenzar evento" checks that today's folders can be
  written. When they cannot, it shows the existing red banner.

### 9. Deleting folders older than a year

When "Comenzar evento" is pressed, a background job looks at the folders
directly inside `fotos`:

- **Only folders named exactly as a date** (`AAAA-MM-DD`, and a real date)
  are considered. Nothing else is ever deleted: not other folders, not files,
  not today's folder.
- **A folder is old** when its date is more than 12 calendar months before
  today's event day. On 2026-12-04, folders up to 2025-12-03 are old.
- **Safety checks.** If either check fails, nothing is deleted and the event
  screen says why:
  1. A folder dated after today's event day means the clock is wrong: "No se
     borraron fotos antiguas: hay carpetas con fecha posterior a hoy. Revisa
     la fecha de la computadora."
  2. If every dated folder except today's is old, the clock may be wrong: "No
     se borraron fotos antiguas porque todas tienen más de un año. Revisa la
     fecha de la computadora." After a genuine year without events, this
     blocks the cleanup once; it runs at the next event.
- **Deleting:**
  - Old folders are deleted permanently, not sent to the Recycle Bin (which
    would not free the space).
  - The result is logged and shown on the event screen: "Se borraron 3
    carpetas de fotos de hace más de un año."
  - If quitting cuts the cleanup short, it finishes at the next event.
- **Testing:** the decision (which folders, or why none) is a pure function
  of the folder names and today's event day. Only the deletion itself touches
  the disk.

### 10. Printing on Windows

**The printer** is the one chosen on the event screen:

- the remembered one, if it is still installed;
- otherwise Windows' default printer (`GetDefaultPrinterW`).

The list comes from `EnumPrintersW`. Choosing by name protects against
Windows quietly changing its default printer. "No imprimir" saves prints
without printing.

**Sending a print** happens in the existing print job, after the print is
saved:

1. Call `CreateDCW` with the printer's name and its default settings. Paper,
   paper type and borderless come from the printer's own preferences, which
   the staff set once: 10x15 cm (4x6") photo paper, borderless.
2. Call `StartDocW` (document name "PhotoBooth" plus the file name), then
   `StartPage`.
3. Read the page geometry with `GetDeviceCaps`: printable area, physical
   size, offsets and resolution. Write it to the log with every print, to
   help when a print does not fill the paper.
4. Place the image with a pure function:
   - rotate it 90° if the printable area is landscape;
   - scale it to fit the printable area, keeping its shape, and center it.

   With borderless settings the printable area covers the whole paper, so the
   print fills it. With margins nothing is cut off; the print just shrinks a
   little.
5. Draw it with `StretchDIBits` from a 24-bit top-down bitmap of the print,
   with rows padded to 4 bytes. Set `SetStretchBltMode(HALFTONE)` and
   `SetBrushOrgEx` first.
6. Call `EndPage` and `EndDoc`.

Every call is checked. On failure, the document is aborted (`AbortDoc`) and
the DC is deleted.

**When it counts as printed:** when `EndDoc` succeeds, the job is in
Windows' print queue.

- A printer that is off or out of paper keeps the job queued and prints it
  later.
- Canon's status monitor may show its own messages. That is Canon's behavior.

**Errors** are shown in Spanish and name the saved file, so the staff can
print it by hand. The booth keeps working. For example: "No se pudo imprimir
en «Canon G1010 series»: <motivo>. La impresión quedó guardada en
impresiones\photobooth_…_print.jpg."

**`print_command`** stays as an override for unusual setups. When it is set,
it runs instead of native printing, on any system. On Linux and macOS without
it, nothing is printed.

**Dependency:** `windows-sys` 0.61, Windows-only. It is already in the build
through eframe and egui-winit. It needs the features for GDI, printing, the
Xps print-job functions, audio and the shell.

### 11. Printer maintenance shortcut

Canon's driver installs **Canon IJ Printer Assistant Tool**. It offers
Cleaning, Deep Cleaning, Ink Flush, Nozzle Check and Print Head Alignment,
among others.

- Canon's guide opens it in two ways:
  - from the Start menu: Canon Utilities → IJ Printer Assistant Tool;
  - from the "Maintenance" tab of the printer driver.
- The guide documents no command line for starting a cleaning.

The **"Mantenimiento de la impresora"** button on the event screen tries, in
order:

1. Find a shortcut whose name contains "IJ Printer Assistant Tool" in the
   Start menu folders (all users' and the current user's), and open it.
2. If there is none, open the chosen printer's printing preferences with
   `rundll32 printui.dll,PrintUIEntry /e /n "<printer>"`. Canon's Maintenance
   tab is there.
3. If that fails too, say so: "No se pudo abrir el mantenimiento de la
   impresora: <motivo>."

A line under the button reminds the staff of what needs no computer:
"Limpieza rápida sin computadora: mantén presionado el botón REANUDAR/CANCELAR
de la impresora y suéltalo cuando la luz de alarma parpadee 1 vez."

The button and that line appear only on Windows. Finding the shortcut is a
pure function over a list of paths.

### 12. Spanish on screen

Every text the guests or the operator can see is in Spanish:

- the screens, toasts and banners;
- the messages built from errors (saving, the settings file, templates, the
  camera, printing).

Logs stay in English, except for those error messages, which are logged as
shown.

Some current texts and their Spanish versions:

| Now | Spanish |
|---|---|
| Press the button or tap the screen to take 3 photos | Presiona el botón o toca la pantalla para tomar 3 fotos |
| Photo 1 of 3 | Foto 1 de 3 |
| The camera is not working | La cámara no funciona |
| Starting camera... | Iniciando la cámara… |
| Photos are NOT being saved: … | Las fotos NO se están guardando: … |
| Press Esc again to quit | Presiona Esc otra vez para volver a la configuración |
| No other camera found | No se encontró otra cámara |

The builder translates the rest in the same plain, friendly register, using
"tú".

### 13. Settings file

`photobooth.toml` works as before: it is optional, every key has a default,
and problems become a warning. Changes:

| Key | Before | After |
|---|---|---|
| `countdown_seconds` | default 3 | default **5** |
| `review_seconds` | 1–30, default 5 | **removed**, replaced by `processing_seconds` (1–60, default **20**) |
| `output_dir` | default `photos` | default **`fotos`** |
| `print_template` | template path | **removed**, replaced by `templates_dir` (default **`plantillas`**) |
| `sound` | – | **new**, default `true` |
| `print_command` | empty: no printing | empty: Windows prints to the event screen's printer; other systems don't print |

Loading becomes more forgiving *(my call)*. The first version threw away the
whole file when any setting had a problem, so one typo silently reset every
other setting, the camera choice included. No booth has a settings file yet
(the owner's answer), so nothing needs migrating.

- **A setting with a problem** (wrong type, out of range) uses its default.
  The other settings still apply, and the warning names the setting.
- **Settings that no longer exist** (`review_seconds`, `print_template`) and
  unknown names (a typo) are ignored. The warning names them.
- **`photobooth.example.toml`** has every setting commented out, so a copy
  changes nothing until a line is uncommented. Its test uncomments the
  setting lines before checking that they match the defaults.
- **The first version's README** suggested printing on Windows with
  `print_command = ["mspaint", "/pt", "{file}"]`. That advice is removed.

`photobooth.example.toml`, its test, the README and CLAUDE.md are updated to
match.

### 14. Getting the program onto the booth

The owner has never run the app, and building it on Windows needs Rust and
Microsoft's build tools. So CI hands out the program ready to run *(my
call)*:

- **The Windows CI job** also builds the release version and uploads
  `photobooth.exe` as a download named `photobooth-windows`, kept 30 days.
- **It is self-contained:** the template and the font are embedded, and the
  folders (`fotos`, `plantillas`) are created next to wherever the app
  starts.
- **The README** says where to download it and to keep it in a fixed folder
  (for example `C:\PhotoBooth`), not in Downloads.
- **Not an installer:** no Start-menu entry, and no start with Windows (still
  non-goals).

### 15. The look: three backgrounds

Added after the owner approved this design. The owner looked at mockups of
the screens on three backgrounds and wants all three as options, chosen for
each event on the event screen. The mockups are in
[2026-12-04-backgrounds/](2026-12-04-backgrounds/). Their markup holds the
exact sizes and colors, and their scripts hold the drawing of each
background. They are the reference for the look; this decision says what
they mean.

**The backgrounds** fill the guests' screen behind everything else:

- **Telón rojo** (the default) is a red velvet stage curtain. It is our own
  drawing, not the artwork of the owner's previous app.
  - The parts: a back curtain with soft folds and a spotlight in the middle,
    two drapes tied back at the sides, and a valance with five swags along
    the top.
  - Gold trim: a line along the top, braid and fringe on the swags, and rope
    tiebacks with tassels.
  - It does not move. During "Procesando…" the drapes stand wider apart, to
    make room for the photos and the print.
- **Confeti:** a deep teal ground. Confetti in the event's colors (orange,
  gold, cream, pink and pale gold) falls slowly, all the time. During
  "Procesando…" two cannons in the bottom corners fire a burst every few
  seconds.
- **Fuegos artificiales:** a night sky with twinkling stars. A firework goes
  up every one or two seconds and bursts into gold, orange, cream or pink
  sparks. During "Procesando…" they go up two to three times as often.

**The guests' screen:**

- **The start:** the live camera view as a square (the photo's shape) in a
  thin gold frame, in the middle of the stage. The prompt sits under it in
  ivory.
- **The countdown:** the number appears over the camera view, inside a dark
  translucent circle. A gold ring around it empties during each second *(my
  call: the mockup shows the ring still)*. "Foto 1 de 3" sits under the
  frame.
- **"Procesando…":** decision 7's arrangement, with thin gold frames around
  the photos and a gold bar.
- **Legibility:** text over the background has a dark shadow.
- **One arrangement:** all three backgrounds use the curtain mockups'
  positions, which leave room for the valance *(my call: the confetti and
  fireworks mockups sit a little higher)*.

**The event screen** keeps a plain look of its own, because it is the
operator's form:

- a dark plum ground and ivory text;
- the fields and lists in a lighter plum with a thin bronze border;
- the colors and the backgrounds as round buttons, each with a dot of its
  color, the chosen one outlined in ivory;
- "Comenzar evento" in gold;
- the print preview and the small camera view on the right.

**On both screens:**

- **Type:** every text is in Crimson Pro, the font of the print.
- **Size:** the screens are designed for 1280 × 720. They are scaled to fill
  the monitor, keeping their proportions, so they look alike on any screen
  *(my call)*.
- **Motion:** the curtain is still. Confetti and fireworks move all the time
  on the guests' screen. There is no setting to stop the motion: an operator
  who wants a still screen chooses the curtain *(my call)*.

### 16. A booth with only a touchscreen

Added on 2026-12-05 at the owner's request. A booth may have a touchscreen
and no keyboard at all, so everything the operator does must also work by
touch. Until now, two steps needed a keyboard: typing the event text, and
going back from the guests' screen to the event screen (Esc twice). A third
was a keyboard shortcut: C, to try the next camera. The mockups are
`Teclado.dc.html` and `Volver.dc.html` in
[2026-12-04-backgrounds/](2026-12-04-backgrounds/).

**Approaches considered:**

- For typing:
  - **Windows' own touch keyboard.** It costs nothing to build. But with the
    app fullscreen it does not always appear by itself, it depends on how
    Windows is set up, and it can cover the screen. Making it work would be
    troubleshooting, which the owner should never have to do.
  - **Our own keyboard, drawn by the app** (chosen). It looks like the rest of
    the screen and behaves the same on every computer.
- For going back (the owner chose the first):
  - **Hold the top-right corner for 5 seconds, then answer a question**
    (chosen).
  - **The same, then a 4-digit code.** It is safer with curious children,
    but if the code is forgotten nobody can go back without closing the app.

**The on-screen keyboard** (event screen):

- **Opening:** it opens when the operator taps or clicks "Texto 1era línea"
  or "Texto 2da línea". It does not open by itself when the screen opens with
  the cursor already in the first line.
- **Closing:** it closes:
  - with "Listo";
  - with a tap outside the keyboard and the two text fields, which still does
    what it lands on;
  - as soon as a real keyboard types. The real keyboard's keys work as before.
    This keeps it out of the way of an operator who has a keyboard *(my
    call)*.
- **Place and size**, as in `Teclado.dc.html`:
  - a panel across the bottom of the screen, 290 points tall;
  - keys 56 points tall and 10 apart, in a block 1000 points wide;
  - letters in Crimson Pro.

  The text fields and the text on the print preview stay visible above it,
  so the operator sees the text on the print while typing.
- **The letters page:** `q w e r t y u i o p`, `a s d f g h j k l ñ`,
  `Mayús z x c v b n m Borrar`, `123 ´ espacio Listo`.
- **"123"** switches to a page of numbers and signs. On that page the same key
  reads "abc" and switches back. The page has the digits, at least
  `. , : ; - / & @ # ' " ( ) ¡ ! ¿ ?`, and `ü`.
- **"´"** turns the vowel keys into á é í ó ú for the next letter, and the
  keys show it. Tapping "´" again cancels it, and so does any key that is not
  a vowel.
- **"Mayús":**
  - one tap makes the next letter uppercase;
  - two quick taps keep uppercase on until it is tapped again;
  - an empty line starts with an uppercase letter, as on a phone *(my call)*.
- **Typing:**
  - Keys type at the text field's cursor and replace any selected text.
  - "Borrar" deletes the selection, or else the character before the cursor.
  - A full line (40 characters) takes no more.
  - The field keeps the cursor while keys are tapped. The preview and the
    warnings update as they do when typing on a real keyboard.

**Going back to the event screen** (the guests' screen):

- **The spot** is the top-right corner of the guests' screen, 120 × 120
  points, scaled like the rest of the screen (decision 15).
- **Holding:** the operator holds a finger, or the mouse button, down in the
  spot.
  - After 1 second a gold ring appears there and fills.
  - At 5 seconds the question appears.
  - Lifting the finger or leaving the spot earlier cancels the hold, and
    nothing else happens.
- **A short tap** in the spot (lifted within 1 second) works like a tap
  anywhere else: it starts the photos. In the spot, the photos start when the
  finger lifts instead of when it touches.
- **The question**, as in `Volver.dc.html`: the screen dims, and a panel asks
  "¿Volver a la configuración?" with two large buttons, "Volver a la
  configuración" and "Seguir con el evento" (gold).
- **"Volver a la configuración"** does what Esc twice does: it goes back to the
  event screen, a session in progress is abandoned, and photos already taken
  stay saved.
- **The question closes and the event goes on** with any of these:
  "Seguir con el evento", a tap outside the panel, the guest button, or 15
  seconds without an answer. That tap or press does not start photos. A guest
  who finds the corner by chance gets back to the booth *(my call)*.
- **While the question is open,** no photos start. A session already running
  goes on behind it.
- **It works in every state** of the guests' screen: the start, the countdown,
  "Procesando…" and the camera message. Esc twice still works.

**Trying another camera by touch:**

- **The button:** a button "Probar otra cámara" does what C does: on the
  booth screen with the message that the camera is not working, and on the
  event screen under the camera status. On the event screen it is always
  there, because a camera that works can still be the wrong one, such as a
  laptop's own *(my call)*. It tries the next camera, and the usual message
  says which camera it found, or "No se encontró otra cámara".
- **The message:** the booth screen's message drops "Presiona C para probar
  la siguiente cámara.", because the button replaces it. C still works.
- **Its look** is outlined like "Salir" on the event screen, with ivory text:
  - on the booth screen, 56 points tall, centered under the message;
  - on the event screen, 44 points tall, under the camera status.

  Tapping it never starts photos.
- **Two keys stay keyboard-only:** R, which retries the camera now, and F11,
  which toggles fullscreen. The camera already retries by itself every few
  seconds, and the app opens fullscreen.

## Architecture

| File | Change |
|---|---|
| `src/event.rs` (new) | Event settings and `ultimo-evento.toml`; the event day (6 a.m. rule); the trimming rule for lines; the three colors and the suggestion from a template; the three backgrounds; the long date in Spanish |
| `src/print/text.rs` (new) | The embedded font; shaping and measuring a line; fitting lines into boxes; drawing them into the print |
| `src/print/layout.rs` | The embedded template as the built-in one; the text boxes for a template size; sampling the decoration color |
| `src/print/compose.rs` | `compose_print` also draws the event text |
| `src/print/printer.rs` | Choosing how to print (command, Windows printer, none); the pure page placement and bitmap rows; a Windows-only module that lists printers, prints and opens maintenance |
| `src/sound.rs` (new) | Generating the tone WAVs (pure) and playing them (Windows only) |
| `src/storage.rs` | Day folders; the cleanup decision (pure) and the deletion |
| `src/session.rs` | Countdown announcements; "Procesando…" replaces the review |
| `src/ui/` (was `ui.rs`) | Split because `ui.rs` already has 1,200 lines: `mod.rs` (the app and switching screens), `event_screen.rs`, `booth_screen.rs`, `backdrop.rs` (the three backgrounds: the curtain image and its trim, the confetti and the fireworks), and `keyboard.rs` (the on-screen keyboard, decision 16) |
| `src/config.rs`, `src/main.rs`, `src/cli.rs` | New and removed settings; the template is no longer loaded at startup |
| `assets/` | `print-template.png`, `fonts/CrimsonPro.ttf`, `fonts/OFL.txt` |
| `.github/workflows/ci.yml` | The Windows job builds the release version and uploads `photobooth.exe` |

**Dependencies added:**

- `harfrust`, `skrifa` and `vello_cpu`, which egui already compiles;
- `windows-sys` on Windows, which winit already compiles.

No new crate is built.

## Error handling

Everything new follows the first design: show the problem, explain it in
plain Spanish, keep going.

| Situation | What the staff see |
|---|---|
| The template file can't be read or has no photo spots | The reason under the list. "Comenzar evento" stays disabled until another template is chosen |
| The remembered template or printer is gone | The defaults are chosen, with a note on the event screen |
| No printers are installed | "No hay impresoras instaladas: las impresiones solo se guardarán." |
| Printing fails | A red toast naming the printer, the reason and the saved file. The booth keeps going |
| Maintenance can't be opened | A message on the event screen |
| Today's folder can't be written | The existing red banner, on both screens |
| The cleanup is skipped, or a folder can't be deleted | A message on the event screen. Deletion goes on with the other folders |
| A sound can't play | Nothing (it is logged) |
| `ultimo-evento.toml` is unreadable | It is ignored and the defaults apply |

## Testing

Pure, unit-tested on every system, each starting with a failing test as
before:

- **Lines:** trimming; an empty or space-only line is dropped; the order is
  kept.
- **Fitting:**
  - A single short line is limited by the box height; a long one by its
    width.
  - Two lines each stay within their half, with the gap.
  - Longer text never gets a larger size.
  - Drawn onto a plain image, no pixel outside the boxes changes.
  - The ink is centered in its box, within 2 pixels.
  - Characters the font lacks are reported.
- **Color suggestion:**
  - the owner's template gives Dorado;
  - an orange patch gives Naranja;
  - a far color gives no suggestion.
- **Event day and remembering:**
  - the event day at 05:59 and at 06:00;
  - the same-day rule for remembering lines;
  - the remembered file round-trips;
  - a broken file gives the defaults.
- **Cleanup decision:**
  - only real dates count;
  - the one-year boundary: exactly 12 months is kept;
  - a future folder blocks everything;
  - "all old" blocks everything;
  - today's folder never counts;
  - a leap day.
- **Page placement:**
  - portrait into portrait;
  - a landscape page rotates the image;
  - different aspect ratios are centered without cropping;
  - bitmap rows are BGR and padded to 4 bytes.
- **Tone WAV:** a valid RIFF header, the expected length, and it starts and
  ends near silence.
- **Session:**
  - each number is announced once, in order;
  - a stall skips numbers without playing them late;
  - the photo is announced once;
  - presses during "Procesando…" are ignored;
  - the booth returns to the start after `processing_seconds`.
- **"Procesando…" layout:** on 16:9 and 4:3 screens, the three photos and the
  print fit on screen, keep their shapes and don't overlap.
- **Maintenance shortcut:** found among Start menu paths regardless of case;
  none found.
- **Spanish long date:** "viernes 4 de diciembre de 2026".
- **New day while open:** returns after 2 idle hours on a new event day; not
  on the same event day; not before 2 hours; a sleep across days counts as
  idle time.
- **Settings:**
  - the new defaults;
  - removed and unknown keys are ignored, and the warning names them;
  - a bad value falls back to its default while the other settings apply;
  - the example file, uncommented, matches the defaults.
- **Square originals:** a 1920 x 1080 frame is saved as 1080 x 1080, not
  mirrored.
- **Backgrounds:**
  - the curtain matches the mockup's drawing at sample points, closed and
    open;
  - the same seed gives the same confetti and fireworks;
  - the amount of confetti and stars follows the screen size;
  - bursts and fireworks come more often during "Procesando…".
- **Layouts:** the start, countdown and "Procesando…" screens match the
  mockups at 1280 x 720, scale on 16:9 and 4:3 screens, and stay on screen.
- **On-screen keyboard:**
  - keys type at the cursor and replace a selection;
  - a full line takes no more;
  - "´" then a vowel gives the accented vowel, and "´" then a consonant
    cancels it;
  - "Mayús" once and twice;
  - an empty line starts uppercase;
  - "Borrar" at the start of a line does nothing.
- **The corner:**
  - the ring after 1 second and the question at 5;
  - lifting or leaving the spot cancels;
  - a short tap in the spot starts photos when it lifts;
  - the question closes after 15 seconds, and the guest button closes it
    without starting photos.

The Windows-only code (printing, sounds, opening maintenance) is compiled and
linted by the Windows CI job, but CI cannot print. The event screen and the
guest flow are checked under Xvfb as before, with `--test-pattern`. That
check also walks the event screen with the keyboard alone, from typing the
lines to "Comenzar evento". It also uses the mouse alone, as a finger would:
it types the lines on the on-screen keyboard, holds the top-right corner for
5 seconds, and answers the question both ways.

## To check on the real booth

These depend on the owner's hardware and can only be verified there:

1. A print fills the 4x6 paper edge to edge when the printer is set to
   borderless photo paper. If not, the log has the page geometry Windows
   reported.
2. The beeps are audible. Sound goes to Windows' default output device, and a
   monitor without speakers may be the default.
3. Canon's maintenance tool opens in front of the fullscreen app.
4. Printing works with the printer chosen by name and shows no dialog.
5. Everything from the first version, which has never run on a booth: the
   webcam opens at its best mode, and the guest button starts a session.
6. ñ and accented letters typed on the booth's keyboard reach the text
   fields.
7. Confetti and fireworks move smoothly on the booth's computer, and the
   curtain appears within a few seconds of opening the app.
8. On a touchscreen, tapping a text field opens the app's keyboard,
   Windows' own touch keyboard does not pop up over it, and several keys
   tapped quickly with a finger each reach the field.
9. On a touchscreen, holding the top-right corner with a finger for 5 seconds
   shows the question, and quick taps there still start photos.

## Left to the builder

- Details of the look that the mockups (decision 15) leave open, such as
  the messages and warnings they don't show.
- The exact tones and the style of the progress bar.
- Internal names, and how the session state machine reports its
  announcements.
- How the preview is throttled while the operator types.
- The arrangement of the on-screen keyboard's numbers-and-signs page, in the
  letters page's grid (decision 16).
