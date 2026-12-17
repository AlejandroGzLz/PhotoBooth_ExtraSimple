# Print color adjustment: design

- **Date:** 2026-12-09
- **Status:** approved by the owner on 2026-12-09, with the controls in a
  panel of their own ("Where the controls go").
- **Builds on:** the [booth feedback design](2026-12-08-booth-feedback-design.md)
  (merged in [PR #4](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/pull/4),
  merge commit 4c20e26) and the designs it builds on. Everything there still
  holds unless this document changes it. Decision 8 lists what it changes.
- **Mockups:** the owner's design canvas,
  <https://claude.ai/artifact/BMQYqYmupGC2DYRtjCTnBs>, page "Color de la
  impresión"; copies in [2026-12-04-backgrounds/](2026-12-04-backgrounds/)
  (decision 8).
- **Extended by:** the
  [print tone and margins design](2026-12-17-print-tone-and-margins-design.md)
  (2026-12-17), in its decisions 1 and 2 (three more values), 4 (the margins'
  new form), 5 («Configuración»'s bottom row and the two texts), 6 (the
  panel's layout) and 7 (the shared test print and its "Sent" text).

## Intent and why

Testing main 4c20e26 on the booth, the owner wrote (quoted):

- *"el color de las fotos en la pantalla se ve bien, pero al imprimir los
  colores se ven apagados. Podria ser una cualidad de las tintas/impresora,
  si no se puede resolver otra opcion seria ajustar la saturación/brillo de
  las imágenes"*
- *"La configuración de la impresora ya estaba en papel fotográfico glossy y
  calidad alta. Hice una prueba de los colores y el amarillo esta un poco
  apagado. La tira del color amarillo sale constante, asi que no creo que sea
  un problema de los inyectores, podria ser que la tinta utiluzada no es el
  mismo tono que la original de cannon. Aparte de saturación estaria bien
  poder ajustar la intensidad de cada color de forma independiente."*

Offered two ways (Canon's own color adjustment, or one inside the program),
they chose the program's: *"La opción B me parece bien, adelante"*.

The why: a print that looks like the screen. The booth's ink prints a weaker
yellow than Canon's, so the owner needs to push the yellow, and the colors
overall, for that printer. They should not have to dig through Windows'
dialogs to do it, and the saved photos and prints must not change: they are
the event's record and they already look right on screens.

The principle of the whole program still rules: the owner never has to
troubleshoot, and a touchscreen alone is enough to run an event. The
adjustment lives in «Configuración», works by touch, and a test print shows
its effect without taking photos.

### What was found

- **The printer's settings were right:** glossy photo paper and «Calidad de
  impresión» «Alta» (the owner checked).
- **The print head is fine:** the nozzle check's yellow strip is even.
- **So the likely cause is the ink:** a yellow weaker than Canon's own.
- **How the program prints:** through GDI, with the printer's own default
  settings (its «Preferencias de impresión»), as a 24-bit RGB bitmap
  (`StretchDIBits` with `HALFTONE`) and without color management (no ICM).
  The print's RGB values reach the driver as they are, and the driver turns
  them into ink. Darker blue in the image means more yellow ink, darker red
  more cyan, darker green more magenta.
- **Canon's driver has an adjustment of its own:** «Color/Intensidad»
  «Manual» → «Establecer...» → «Ajuste de color», with «Cian», «Magenta» and
  «Amarillo» from −50 to 50, «Intensidad», «Contraste» and «Brillo», but no
  saturation. The program already prints with those preferences, so it
  would follow them.
- **The other observation,** the flicker before «Procesando…», happens only
  when printing. It is followed separately (the owner is trying the Canon
  status monitor's setting) and is not part of this design.

## Goals

1. **Four adjustments per printer,** in «Configuración», by touch:
   «Saturación», «Cian», «Magenta» and «Amarillo», each from −50 to +50 in
   steps of 5.
2. **Only what is sent to that printer changes.** The saved photos, the saved
   print and everything on screen stay exactly as they are.
3. **«Imprimir prueba»** prints the last print again with the current values,
   to compare on paper without taking photos.
4. **Kept across restarts,** in `impresoras.toml`, beside the margins.
5. **At 0, the default, printing is exactly as today.**

## Non-goals

- No preview of the adjusted colors on screen: the screen cannot show what
  the ink will do, so the paper is the reference.
- No «Brillo», «Contraste», black ink or color profiles (ICC). Brightness was
  offered and not asked for; it can be added later the same way.
- One set of values per printer, as for the margin; not per event.
- No colors for a `print_command` (it prints the saved file) or with «No
  imprimir».
- No built-in test chart: the test print is the last print.
- No button that puts everything back to 0: a few taps do it.
- The program never changes Canon's own settings.
- The flicker before «Procesando…» (followed separately).

## Anti-goals

- A saved photo or print, or anything on screen, that changes with the
  values.
- Any difference in what is sent while all four values are 0: today's image,
  byte for byte.
- Saving the colors loses the margins, or saving a margin loses the colors.
- A «Configuración» panel that no longer fits 1280 × 720.
- An adjustment that moves black or white: black stays black and white stays
  the paper's white, whatever the values.
- A test print that blocks the screen, or two test prints at once.

## Constraints

- Rust 2024, eframe/egui 0.38 with the `glow` renderer. No new dependency:
  `image` already reads the saved JPEG and `toml` writes the file.
- Positions and sizes in the 1280 × 720 design box, from the mockups;
  `ui::ui_scale` keeps zooming egui as today.
- On-screen text in Spanish, speaking as "tú", quoted exactly as below; code,
  comments, logs and docs in English.
- CI (fmt, clippy `-D warnings`, tests `--locked` on Ubuntu, Windows and
  macOS; the Windows release build and its checks) stays green. Tests never
  print and never open windows.
- Windows-only code can only be built by CI here (CLAUDE.md, Gotchas).

## Approaches considered

### Where the colors are adjusted (the owner chose B)

- **A. Canon's own «Ajuste de color»** in the driver's preferences. Works
  today, without a new version. But it has no saturation, it is hidden in
  Windows' dialogs, it changes everything that computer prints, it is lost
  when the driver is reinstalled, and other brands have other dialogs.
- **B. Inside the program (chosen):** in «Configuración», per printer, with
  saturation and a test print, applied to the image sent to the printer.
- **C. Changing the saved prints** (dropped before offering): the files
  would stop looking like the screen, and photos shared from them would look
  overdone.

### Where the controls go (my call; not what the owner's sketch showed)

The sketch the owner approved put the four rows and «Imprimir prueba» in
«Configuración», under «Impresora», beside the margin. Measured, that column
has no room: in its fullest state (decision 6 of the booth feedback design)
it is 509 points tall of the 516 the panel leaves for the columns at 720, and
the rows and the button need about 390 more. A third column does not fit
either (36 + 360 + 40 + 760 + 36 = 1232, the whole panel).

- **A panel of its own, «Color de la impresión» (chosen),** opened by a
  button at the bottom left of «Configuración», in «Cerrar»'s row, which
  adds no height. Its «Regresar» goes back to «Configuración».
- Making room in «Impresora» by cutting rows from the maintenance error and
  the tip: they would no longer show whole.

### How the colors change (my call)

- **A curve per ink (chosen):** "more yellow" darkens the blue channel with
  a power curve, strongest in the middle tones, so the printer lays more
  yellow ink. Black and white never move, nothing clips, and the curve for
  −v is the inverse of the one for +v.
- Scaling the ink amount: clips the shadows (dark tones all become full
  ink).
- Adding a constant: moves black and white (white turns tinted).

Saturation mixes each pixel with its own gray, the usual way.

## Decisions

### 1. Four values per printer

| Label | «+» gives | Channel it changes |
|---|---|---|
| «Saturación» | more vivid colors («−»: grayer) | all three |
| «Cian» | more cyan ink | red |
| «Magenta» | more magenta ink | green |
| «Amarillo» | more yellow ink | blue |

- **Values:** whole numbers from −50 to +50 in steps of 5; a printer never
  adjusted has 0 in all four. Each tap on «−» or «+» moves its value by 5
  and saves at once. «−» is disabled at −50 and «+» at +50.
- **Shown as** «+15», «0», «−15»: the sign is always written except for 0,
  and the minus is U+2212, as on the «−» buttons.
- **Which printer:** the one chosen in the event screen's drop-down, as for
  the margin (decision 7 of the booth feedback design). Prints use the
  values of the event's printer; they cannot change during an event.
- **Logged** at each change, as the margin is: for example `Printer "Canon
  G1010 series": colors saturation +10, cyan 0, magenta 0, yellow +15, saved
  in impresoras.toml` (or `not saved: <reason>`). The log writes its signs
  in plain ASCII (`+10`, `-15`) *(my call)*.

### 2. What the values do to the image

On the 8-bit RGB values as stored (no conversion to linear light). With s,
c, m and y the four values:

1. **Saturation,** when s ≠ 0: k = 1 + s / 100 (0.5 to 1.5). For each pixel,
   Y = 0.299 R + 0.587 G + 0.114 B, and each of R, G and B becomes
   Y + (value − Y) × k, rounded to the nearest whole number (halves away
   from zero) and clamped to 0…255.
2. **Then the inks,** each when its value v ≠ 0: its channel (R for c, G for
   m, B for y) becomes round(255 × (x / 255)^γ) with **γ = 2^(v / 50)**: 2 at
   +50, about 1.149 at +10, 1 at 0, about 0.871 at −10, 0.5 at −50. In
   practice a table of 256 values per channel.

- **All four at 0:** the image is sent as it is, untouched (no copy).
- Black (0, 0, 0) and white (255, 255, 255) never change; a gray stays gray
  under any saturation.
- Each step of 5 moves a middle tone by about 6 levels of 255 (2 %), enough to
  see on paper and small enough to fine-tune.
- **Examples** (good tests):

  | Values | Pixel | Becomes |
  |---|---|---|
  | Amarillo +50 | (128, 128, 128) | (128, 128, 64) |
  | Amarillo +10 | (128, 128, 128) | (128, 128, 116) |
  | Amarillo −50 | (128, 128, 128) | (128, 128, 181) |
  | Saturación +50 | (200, 100, 100) | (235, 85, 85) |
  | Saturación −50 | (200, 100, 100) | (165, 115, 115) |
  | Saturación +10, then Amarillo +15 | (240, 210, 60) | (244, 211, 31) |
  | Cian +50 | (128, 128, 128) | (64, 128, 128) |
  | Magenta +50 | (128, 128, 128) | (128, 64, 128) |

### 3. Which prints get them

- **Every print sent to a chosen printer** (`PrintTarget::Printer`) with
  that printer's values: the event's prints and the test print (decision 7).
  The image is adjusted just before it is sent, in the print job; the margin
  applies as today.
- **Never:** the saved photos, the saved print in `impresiones/`, the print
  in «Procesando…», the event screen's preview, a `print_command`, «No
  imprimir».
- The values are read when the print job starts, at the last photo, as the
  margin is.
- **The log line of each print** names them, for example `Printer "Canon
  G1010 series": colors saturation +10, cyan 0, magenta 0, yellow +15`.

### 4. Where they are kept

In `impresoras.toml`, beside the margins:

```toml
[margins_mm]
"Canon G1010 series" = 1.0

[colors."Canon G1010 series"]
saturation = 10
cyan = 0
magenta = 0
yellow = 15
```

- **One type owns the file:** every save writes the margins and the colors,
  through a temporary file renamed over the old one, as today. The order of
  the tables in the file does not matter (the `toml` crate sorts them, so
  `[colors…]` may come first) *(my call)*.
- **Reading:**
  - a file without `[colors]` (today's) gives 0 everywhere;
  - a value is clamped to −50…50, then rounded to the nearest multiple of 5
    (halves away from zero: 12 → 10, 12.5 → 15, −12.5 → −15); whole numbers
    and decimals both read; values are written as whole numbers;
  - a missing key is 0;
  - a value that is not a number (or is NaN), a key other than the four, a
    `colors` that is not a table and a printer entry that is not a table
    are skipped with a warning in the log.
- **Printers' names** are kept exactly as Windows lists them, as for the
  margins. Every adjusted printer is written, also when its four values are
  back at 0 (as margins at 0 are). Printers that are gone stay in the file.
- **A missing, unreadable or invalid file:** as today (decision 7 of the
  booth feedback design): everything at 0 (with a warning when it is
  unreadable or invalid), and the next change replaces the file.
- **If saving fails,** the new value still applies until the program closes,
  and the color panel says, in the problem color, in its note's place:
  «No se pudieron guardar los colores; se usarán hasta cerrar el programa.»
  It stays until a later save succeeds. The colors and the margin keep
  separate messages: a failed color save does not show the margin's message,
  nor the other way round. Any save that succeeds writes both, so it clears
  both messages.
- **An older version of the program** (for example a backup
  `photobooth-respaldo.exe` from before this change) reads the margins and
  ignores the colors; if it saves a margin, the colors are dropped. Accepted:
  the owner sets them again.

### 5. «Configuración» gets a «Color de la impresión» button

`Configuracion-Color.dc.html`.

- **An outlined button «Color de la impresión»** (22 pt, as «Mantenimiento
  de la impresora»), **360 × 64**, at the panel's bottom left (x = 36, the
  left padding) in «Cerrar»'s row. The panel's height does not change, so
  its fullest state still fits.
- **It shows only when the margin shows:** a printer is chosen and no
  `print_command` is set. It is disabled while the program is reinstalling,
  when «Cerrar» is refused.
- **Tab:** «Impresora»'s buttons («−», «+», «Mantenimiento de la
  impresora», «Color de la impresión»), then «Programa»'s, then «Cerrar».
- **The two texts that say why there is no margin** now say the color too
  (still 3 rows at 360 wide):
  - «No hay una impresora elegida. Elige una en la pantalla del evento para
    ajustar su margen y su color.»
  - «Se imprime con el comando de impresión de photobooth.toml, así que el
    margen y el color no aplican.»
- **A tap on it** replaces «Configuración» with «Color de la impresión».

### 6. The «Color de la impresión» panel

`Color-Impresion.dc.html`. The same look as «Configuración» (background
`#1D1316`, border 2 px `#C7A34F`, corner radius 14, its shadow, the screen
behind darkened with `rgba(12, 3, 6, 0.62)`), **1232 wide**, as tall as it
needs, centered: 540 with the tallest texts, so at 1280 × 720 it spans y 90
to 630. In points from the panel's top-left corner:

- **Title** «Color de la impresión», 40 pt, ivory, at (36, 28).
- **Left column,** x 36, 360 wide, from y 92:
  - the chosen printer's name, 22 pt, ivory, on one row (a longer name ends
    in «…», as in «Configuración»);
  - 14 under it, four rows 64 tall and 14 apart, in this order:
    «Saturación», «Cian», «Magenta», «Amarillo». Each row, left to right, 10
    apart: the label (22 pt, ivory, 110 wide), «−» (64 × 64, 34 pt), the
    value (26 pt, ivory, centered in 80), «+» (64 × 64, 34 pt): 348 in all.
    The rows sit at y 130, 208, 286 and 364; the column ends at 428.
- **Right column,** x 436, 760 wide, from y 92:
  - the note, 20 pt in the note color: «Solo cambia lo que se manda a esta
    impresora: las fotos guardadas y la pantalla quedan igual. Si un color
    sale apagado en el papel, súbelo de 5 en 5. La saturación hace todos
    los colores más vivos o más apagados.» (3 rows). While the last save of
    the colors failed, decision 4's message takes its place, in the problem
    color (1 row);
  - 14 under it, the test row, as «Programa»'s rows are: the outlined button
    «Imprimir prueba» (260 × 64) and, 20 to its right, its text (20 pt, 480
    wide, at most 4 rows and then «…»), both centered on the row. With the
    note at 3 rows the row starts at y 172 and is at most 88 tall.
- **«Regresar»** (outlined, 120 × 64, 22 pt) at the bottom right, 20 under
  the taller column (y 448); 28 of padding under it.
- **«Regresar», Esc or a tap outside the panel** go back to «Configuración».
  «Configuración»'s own jobs (the check, the reinstall, the repair) keep
  reporting into it while this panel is open, and their results show when it
  comes back *(my call)*.
- **Tab:** «Saturación»'s «−» and «+», then «Cian»'s, «Magenta»'s and
  «Amarillo»'s, then «Imprimir prueba», then «Regresar».
- **It must fit:** at 1280 × 720 and 1280 × 960, with the 3-row note, the
  test's text at 4 rows and the longest printer name, nothing overlaps and
  everything is inside the panel.

### 7. «Imprimir prueba»

- **What it prints:** the newest saved print, read from disk: among the day
  folders of the output folder (`output_dir`, named `AAAA-MM-DD` with a real
  date, as the yearly cleanup reads them), the newest whose `impresiones`
  folder holds a print (a file whose name starts with `photobooth_` and ends
  with `.jpg`), and in it the greatest name, which is the newest
  (`photobooth_20261209_153000_print_2.jpg` comes after
  `photobooth_20261209_153000_print.jpg`). It is adjusted with the current
  values (decision 2) and sent to the chosen printer with its margin, as an
  event print is. Nothing is saved.
- **In the background, one at a time:** the button is disabled while a test
  is on its way, and enabled otherwise. Whether there is a print to test is
  found out after the press, in the background: «Mandando la prueba a la
  impresora…» shows until the job says how it went *(my call)*.
- **The text beside the button:**

  | When | Text | Tone |
  |---|---|---|
  | Ready | «Imprime otra vez la última impresión con estos colores, para compararla con la anterior.» | note |
  | On its way | «Mandando la prueba a la impresora…» | note |
  | Sent | «Se mandó la prueba a la impresora. Si un color sigue apagado, súbelo otros 5 y prueba de nuevo.» | good |
  | No print yet | «Todavía no hay impresiones para probar: toma primero una sesión.» | note |
  | Cannot read it | «No se pudo leer la última impresión (*file name*): *reason*.» | problem |
  | Cannot print it | «No se pudo imprimir la prueba en «*printer*»: *reason*.» | problem |

  The file name is the print's own (for example
  `photobooth_20261209_153000_print.jpg`); a reason is the error's text,
  as in today's print errors. With a printer name of usual length (the
  tests use «Canon G1010 series»), only the reasons may end in «…»; the log
  keeps them whole.
- **When the panel opens,** a finished result goes back to "Ready"; a test
  still on its way keeps "On its way" and shows its result when it ends. A
  result that comes while the panel is closed is only in the log.
- **The log** names the file, the printer, the colors and the margin, and how
  it ended.
- **A folder that cannot be listed** counts as holding no prints, with a
  warning in the log.

### 8. Documentation and mockups

- **README:** in «Configuración», the new button, the panel, what each value
  does, the test print and a note: *if Canon's own «Color/Intensidad» was
  set to «Manual», put it back on «Auto», so the two adjustments do not add
  up*; `impresoras.toml` now keeps the colors too; the booth checks.
- **CLAUDE.md:** the module map (the color math, the panel, the file's
  module if it is renamed).
- **Mockups:** `Configuracion-Color.dc.html` («Configuración» with the new
  button) and `Color-Impresion.dc.html` (the new panel) in
  [2026-12-04-backgrounds/](2026-12-04-backgrounds/) and its README, marked
  2026-12-09, and on the canvas page "Color de la impresión".
- **The booth feedback design** gets a line under its header: its decision
  6 (the bottom row of «Configuración» and the two texts that say why there
  is no margin) and decision 7 (`impresoras.toml`) are extended by this
  document.

## Architecture

| Where | What changes |
|---|---|
| `src/print/color.rs` (new) | The four values, their steps and their text; the adjustment of an image. Pure, tested |
| `src/print/margins.rs` | One type owns `impresoras.toml`, margins and colors (it may be renamed, for example `print/printers.rs`) |
| `src/print/printer.rs` | The test print's messages; the adjustment for `PrintTarget::Printer` only |
| `src/storage.rs` | Finding the newest print, from a listing (pure, tested) and on disk |
| `src/ui/booth_screen.rs` | The print job adjusts the image it sends |
| `src/ui/maintenance.rs` | The «Color de la impresión» button in «Configuración»; the two texts |
| A new module, for example `src/ui/print_color.rs` | The color panel: what it shows, its layout and its drawing |
| `src/ui/event_screen.rs`, `src/ui/mod.rs` | Which panel shows, the steps and their saving, the test print's job and result |

The pure parts carry the tests, as everywhere in the program: the color math,
the file, the newest print, the panels' views and layouts, the test print's
states.

## Error handling

- **`impresoras.toml`** missing, unreadable, invalid or not writable:
  decision 4. The program never stops over it.
- **No print to test, a print that cannot be read, a test that cannot
  print:** decision 7, on screen and in the log.
- **The adjustment itself** cannot fail.

## Testing

Unit tests (new behavior starts with a failing test):

- **The math:** all four at 0 sends the same bytes; black, white and grays are
  kept under every value; the examples of decision 2; each ink changes only
  its channel; saturation before the inks.
- **The values:** steps of 5 stop at −50 and +50; the text «+15», «0»,
  «−15»; «−» and «+» disabled at the ends.
- **The file:** today's file reads with colors at 0; margins and colors
  round-trip together, with odd printer names; clamping and rounding (52 →
  50, 12 → 10, 13 → 15, 12.5 → 15, −12.5 → −15); a non-number, NaN, an
  unknown key and entries that are not tables are skipped with warnings;
  saving the colors keeps the margins and saving a margin keeps the colors; a
  failed save keeps the value and shows only its own message; a later save
  that succeeds clears both.
- **The newest print:** the newest day with a print, the greatest name in it
  (`_print_2.jpg` after `_print.jpg`), days without prints and folders that
  are not dates skipped, other files ignored, none at all.
- **«Configuración»:** the fullest state still fits with the button; the
  button only with a chosen printer and no print command; the two new texts.
- **«Color de la impresión»:** fits at 1280 × 720 and 1280 × 960 with the
  tallest texts, nothing overlapping; a long printer name stays on one row;
  the texts of decision 7 show whole (the reasons aside); the save failure
  takes the note's place.
- **The test print:** each state's text and tone; opening the panel resets a
  finished one but not one on its way; only one at a time.
- **What is sent:** for `PrintTarget::Printer` the adjusted image, for the
  others the print as it is; the saved print and the preview are never
  adjusted.

The walk under Xvfb (CLAUDE.md) cannot reach the new button or the panel:
Linux lists no printers, so none can be chosen. Their layout tests and the
checks on the real booth cover them, as for the margin.

## To check on the real booth

1. With all four at 0 a print looks exactly as before.
2. In Canon's «Preferencias de impresión», «Color/Intensidad» is on «Auto».
3. «Amarillo» +15 (for example) and «Imprimir prueba»: the yellow is
   stronger on paper; the saved print in `impresiones` and the screen do not
   change.
4. «Saturación» +10 and another test: the colors are livelier, and white
   and black are unchanged.
5. The values and the margin are still there after closing and opening the
   program.
6. «−», «+», «Imprimir prueba» and «Regresar» by touch; Esc goes back to
   «Configuración».

## Left to the builder

- Names and module placement, including whether `margins.rs` is renamed.
- How the two panels share their look and their rows.
- Whether the saturation and the curves run in one pass over the image.
- Where the newest-print search lives, as long as its rule is decision 7's.
