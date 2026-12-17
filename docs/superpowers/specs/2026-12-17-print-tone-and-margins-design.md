# Print tone and margins per side: design

- **Date:** 2026-12-17
- **Status:** approved by the owner on 2026-12-17.
- **Builds on:** the [print color design](2026-12-09-print-color-design.md)
  (built on this branch, in the draft
  [PR #5](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/pull/5))
  and the designs it builds on. Everything there still holds unless this
  document changes it. Decision 9 lists what it changes.
- **Mockups:** copies in [2026-12-04-backgrounds/](2026-12-04-backgrounds/)
  marked 2026-12-17, and the owner's design canvas,
  <https://claude.ai/artifact/BMQYqYmupGC2DYRtjCTnBs> (decision 9).

## Intent and why

Testing build 2a4c0e7 on the booth with the staff, the owner wrote (quoted):

- *"en la configuracion de colores agregar mas efectos/ajustes fotograficos.
  me comentan que los negros salen muy grises, podria estar la opcion de
  aumentar el contraste o sombras."*
- *"al imprimir la plantilla con +2mm de ajuste me di cuenta que la impresion
  a sale descuadrada. es decir mientras en la parte inferior todavia le
  falta 1mm más en la parte superior sale una linea blanca, y pasa lo mismo
  con el lado izquierdo y derecho. se podrian realizar ajustes independientes
  en el padding por lado."*

Offered two readings of "more adjustments" (more printer adjustments, or
effects for the guests such as black and white), they chose the printer's:
*"Ajustes para impresora"*. Offered two ways to fix the shifted print (a
margin per side, or today's margin plus «Mover»), they chose a margin per
side: *"Márgenes por lado A"*. Both were described to them as this document
describes them, including the sketches of the two pages.

The why: prints whose blacks look black, and whose four edges are neither
cut nor bordered by a white line. Both are fixed once per printer, in
«Configuración», by touch, and checked with a test print, without taking
photos. The saved photos and prints never change.

The principle of the whole program still rules: the owner never has to
troubleshoot, and a touchscreen alone is enough to run an event.

### What was found

- **The margin today** is one value for all four sides. The print is fitted
  whole, keeping its shape, into Windows' printable area less that margin
  on every side, and centered there (`place_with_margin`,
  `src/print/printer.rs`). If the printer feeds the paper a little off, or
  Windows' printable area is not centered on the paper, the print comes out
  shifted: one side cut, the opposite side with a white line, which is what
  the owner saw on both axes. A margin that is the same on every side cannot
  undo a shift; four can, whatever its cause.
- **The single margin is not exactly the margin on every side:** because the
  print keeps its shape, two opposite edges end up further in than the
  margin says. On a page shaped like the print (2 : 3), a margin of m leaves
  m at the left and right but 1.5 m at the top and bottom.
- **Each print logs the page geometry** Windows reports (the line that starts
  with `Printer "…": printable area`). The owner was asked for it but it is
  not needed to decide: four margins fix the shift wherever it comes from.
- **The gray blacks have two likely causes** (not verified on the booth):
  - On photo paper, Canon's driver most likely makes black by mixing the
    color inks (the pigment black is meant for plain paper), and that black
    is lighter than the pigment's. The program cannot change which inks the
    driver uses; pure black already gets the most ink the driver gives.
  - A webcam's dark parts are rarely black: they are dark grays (often 20 to
    40 of 255) that a screen shows as black and paper shows as gray. The
    program can darken those grays before printing, which is what
    «Sombras» and «Contraste» do.

## Goals

1. **Three more values per printer** in «Color de la impresión»: «Brillo»,
   «Contraste» and «Sombras», each from −50 to +50 in steps of 5, only on
   paper, like the four colors.
2. **Four margins per printer:** «Arriba», «Abajo», «Izquierda» and
   «Derecha», each from 0 to 5 mm in half millimeters, each moving only its
   own edge of the print, on a page of their own with «Imprimir prueba».
3. **Nothing changes by itself:** with the new values at 0 the image sent is
   today's, byte for byte; with all four margins at 0 the print is placed as
   today; the existing single margin is copied to the four sides.
4. **Kept across restarts** in `impresoras.toml`, per printer.
5. **By touch,** fitting 1280 × 720 as every panel does.

## Non-goals

- No effects for the guests (black and white, sepia): not asked for now.
- No preview of the adjusted tones on screen: the paper is the reference, as
  for the colors.
- No drawing of the margins on screen: the picture on the margins page only
  shows which edge is which.
- No margins or tones for a `print_command` or with «No imprimir».
- No button that puts everything back to 0, and no automatic calibration or
  test chart: the test print is the last print, as before.
- The program never changes Canon's own settings (its «Sin bordes» extension
  included).

## Anti-goals

- A saved photo or print, or anything on screen, that changes with the
  values or the margins.
- Any difference in what is sent while the three new values are 0, or in
  where the print goes while the four margins are 0.
- A margin that moves any edge but its own.
- A tone value that moves black or white, or that swaps two tones (a darker
  tone that comes out lighter than a lighter one).
- Losing the owner's current margin with the update.
- Saving the margins loses the colors, or saving the colors loses the
  margins.
- A button that moves under the operator's finger: on the two pages the
  buttons keep their places whatever the texts say.
- A panel that no longer fits 1280 × 720.

## Constraints

- Rust 2024, eframe/egui 0.38 with the `glow` renderer. No new dependency.
- Positions and sizes in the 1280 × 720 design box, from the mockups;
  `ui::ui_scale` keeps zooming egui as today.
- On-screen text in Spanish, speaking as "tú", quoted exactly as below; code,
  comments, logs and docs in English.
- CI (fmt, clippy `-D warnings`, tests `--locked` on Ubuntu, Windows and
  macOS; the Windows release build and its checks) stays green. Tests never
  print and never open windows.
- Windows-only code can only be built by CI here (CLAUDE.md, Gotchas).

## Approaches considered

### What "more adjustments" means (the owner chose A)

- **A. Printer adjustments (chosen):** «Brillo», «Contraste» and «Sombras»
  beside the four colors; they change only what is sent to the printer.
  This is what fixes the gray blacks.
- **B. Effects for the guests** (black and white, sepia), chosen per event,
  shown on screen and kept in the saved photo: a different and bigger
  feature.

### How the margins work (the owner chose A)

- **A. One margin per side (chosen):** each value moves only its own edge;
  when opposite sides differ, the print stretches a little to honor all
  four.
- **B. Today's margin plus «Mover»** (up and down, left and right): the print
  never stretches, but the operator has to think in moves instead of edges,
  and when the printer cuts more on one axis than the other a thin white
  line stays on two sides.

### What a margin is measured from (my call)

- **From the print's own place with no margins (chosen):** the place it gets
  today with a margin of 0. Each margin moves its edge of that place inward
  and the print is stretched to fill what is left. At 0 nothing changes, and
  since the margins are small next to the print, the stretch stays small on
  any paper.
- **From the edges of Windows' printable area, then stretched to fill:** on
  a page not shaped like the print (a letter sheet, for example) the print
  would be stretched to the sheet's shape, badly distorted.
- **From the edges of the printable area, keeping the print's shape:** it
  cannot honor four edges; a margin would also move the opposite edge or the
  sides, which is what the owner chose to avoid.

### How the tones change (my call)

- **Curves that keep black and white (chosen):** «Brillo» bends the middle
  tones, «Contraste» is an S-curve around the middle, «Sombras» darkens the
  dark tones and fades out toward the light ones. No tone is clipped and no
  two tones swap. They work like the inks: a table per channel.
- **Adding or multiplying,** as a simple brightness or contrast does: moves
  black or white and clips the ends.
- **«Sombras» as in photo editors,** where «+» lightens the shadows: the owner
  was told that «+» darkens them, which is what the staff asked for and
  matches the inks («+» puts more ink). The page's note says what it does.

### Where the margins go (my call)

- **A page of their own, «Márgenes de la impresión» (chosen),** with the four
  values around a picture of the print: where each one sits says which edge
  it moves. Opened by a button beside «Color de la impresión».
- **Four rows in «Impresora»:** no room (the column is nearly full), and a
  list of four rows does not show which edge is which.

## Decisions

### 1. Three more values: «Brillo», «Contraste», «Sombras»

| Label | «+» gives | «−» gives |
|---|---|---|
| «Brillo» | a lighter print, mostly in the middle tones | a darker print |
| «Contraste» | darker darks and lighter lights | a flatter print |
| «Sombras» | darker dark tones and a deeper black; the light tones barely change | lighter dark tones |

- **Like the four colors** (decision 1 of the print color design): whole
  numbers from −50 to +50 in steps of 5, 0 for a printer never adjusted, one
  tap moves 5 and saves at once, «−» disabled at −50 and «+» at +50, shown as
  «+15», «0», «−15».
- **All three change R, G and B alike,** so a gray stays gray.
- **The order everywhere** (the page, the log, the tests): saturation, cyan,
  magenta, yellow, brightness, contrast, shadows.
- **Logged** at each change, as the colors are: `Printer "Canon G1010
  series": colors saturation +10, cyan 0, magenta 0, yellow +15, brightness
  0, contrast +10, shadows +20, saved in impresoras.toml` (or `not saved:
  <reason>`). The log line of each print and of the test print name all
  seven the same way.

### 2. What the values do to the image

On the 8-bit values as stored, as before. With b, c and s the three new
values:

1. **Saturation,** as today (decision 2 of the print color design).
2. **Then, for each of R, G and B,** with x the value over 255, each step only
   when its own value is not 0:
   1. **Brillo:** x becomes x^(2^(−b / 50)): the power is 0.5 at +50, 1 at
      0 and 2 at −50.
   2. **Contraste:** with a = 2^(c / 50), x becomes
      x^a / (x^a + (1 − x)^a). 0, the middle and 1 stay where they are; the
      slope in the middle is a.
   3. **Sombras:** x becomes x − (s / 50) · x · (1 − x)³. The change is
      largest at a quarter of the way from black and fades to nothing at
      white.
   4. **The inks,** as today, each on its own channel: x^(2^(v / 50)).
3. **Rounded once:** the result times 255, rounded to the nearest whole
   number (halves away from zero) and clamped to 0…255. In practice one
   table of 256 values per channel, computed in floating point through all
   the steps; the saturation step still rounds the pixel first, as today.

- **All seven at 0:** the image is sent as it is (no copy). **The three new
  ones at 0:** the tables are today's ink tables, so the image sent is
  today's, byte for byte.
- **Black (0) and white (255) never change,** and every table keeps the
  order of the tones (each curve rises from 0 to 1; «Sombras» stays rising
  because its strength is at most 1).
- **Step sizes:** one step of «Brillo» moves a middle tone by about 6 levels
  of 255, one step of «Contraste» moves the darks and the lights by about 4,
  one step of «Sombras» moves the darks by 2 or 3.
- **Examples** (good tests; computed with the rounding above):

  | Values | Pixel | Becomes |
  |---|---|---|
  | Brillo +50 | (128, 128, 128) | (181, 181, 181) |
  | Brillo +10 | (128, 128, 128) | (140, 140, 140) |
  | Brillo −50 | (128, 128, 128) | (64, 64, 64) |
  | Contraste +50 | (64, 128, 191) | (26, 128, 229) |
  | Contraste +20 | (64, 128, 191) | (49, 128, 206) |
  | Contraste −50 | (64, 128, 191) | (93, 128, 162) |
  | Sombras +50 | (25, 64, 128) | (7, 37, 112) |
  | Sombras +20 | (25, 64, 128) | (18, 53, 122) |
  | Sombras −50 | (25, 64, 128) | (43, 91, 144) |
  | Sombras +50 | (191, 230, 250) | (188, 230, 250) |
  | Brillo +10, Contraste +20, Sombras +20 | (40, 128, 200) | (26, 139, 222) |
  | Sombras +20, Amarillo +15 | (40, 40, 40) | (30, 30, 19) |
  | Saturación +10, Contraste +20, Amarillo +15 | (240, 210, 60) | (251, 226, 19) |
  | Saturación +10, Amarillo +15 (as before) | (240, 210, 60) | (244, 211, 31) |

### 3. «Color de la impresión» with seven values

`Color-Impresion.dc.html` (2026-12-17). The same panel as before (look,
1232 wide, centered, «Regresar», Esc and a tap outside go back), now in two
columns of rows. In points from the panel's top-left corner:

- **Title** «Color de la impresión», 40 pt, at (36, 28), as before.
- **The printer's name** at x 36, y 92, 360 wide, one row, as before.
- **The note** at x 436, y 92, 760 wide, 20 pt in the note color, at most 3
  rows:
  «Solo cambia lo que se manda a esta impresora: las fotos guardadas y la
  pantalla quedan igual. Si un color sale apagado, súbelo de 5 en 5. Si los
  negros salen grises, sube «Sombras»; si toda la foto se ve plana, sube
  «Contraste».»
  While the last save of the colors failed, «No se pudieron guardar los
  colores; se usarán hasta cerrar el programa.» takes its place, in the
  problem color, as before.
- **The rows start at y 172** (3 rows of note and 14), whatever the note's
  height, so nothing moves when the save message replaces it. Each row is as
  before: label (22 pt, 110 wide), «−» (64 × 64), value (26 pt, centered in
  80), «+» (64 × 64), 10 apart, 64 tall, the rows 14 apart.
  - **Left column, x 36:** «Saturación», «Cian», «Magenta», «Amarillo», at
    y 172, 250, 328 and 406.
  - **Right column, x 436:** «Brillo», «Contraste», «Sombras», at y 172, 250
    and 328.
- **«Imprimir prueba»** (260 × 64) at x 436, y 406, level with «Amarillo»;
  its text 20 to its right (x 716, 480 wide, at most 4 rows and then «…»),
  centered on the button, or starting at the button's top when it is taller
  than the button (at most 88, down to y 494).
- **«Regresar»** at the bottom right, at y 514 (20 under the room kept for
  the test's text); the panel is 606 tall whatever the texts say, so at
  1280 × 720 it spans y 57 to 663.
- **Tab:** «Saturación»'s «−» and «+», then «Cian»'s, «Magenta»'s,
  «Amarillo»'s, «Brillo»'s, «Contraste»'s and «Sombras»'s, then «Imprimir
  prueba», then «Regresar».
- **The test's texts** are as before, but for "Sent": «Se mandó la prueba a
  la impresora. Si todavía falta, sube o baja otros 5 y prueba de nuevo.»
  (good). "Ready" stays «Imprime otra vez la última impresión con estos
  colores, para compararla con la anterior.»
- **It must fit:** at 1280 × 720 and 1280 × 960, with the note at 3 rows,
  the test's text at 4 rows and the longest printer name, nothing overlaps
  and everything is inside the panel.

### 4. Four margins per printer

| Label | Moves |
|---|---|
| «Arriba» | the print's top edge down |
| «Abajo» | its bottom edge up |
| «Izquierda» | its left edge to the right |
| «Derecha» | its right edge to the left |

- **The top is the print's top** as people hold it, the top of the
  template, where the first photo of each strip goes, as in the event
  screen's preview, whichever way the page goes through the printer.
- **Values:** from 0 to 5 mm in steps of 0.5 mm, 0 on all four for a printer
  never adjusted. One tap on «−» or «+» moves its value by 0.5 mm and saves
  at once; «−» is disabled at 0 and «+» at 5.0. Shown as today's margin:
  «1.5 mm».
- **Which printer:** the one chosen in the event screen, as before.
- **Which prints:** every print sent to a chosen printer (the event's prints
  and the test prints of both pages), never a `print_command` or «No
  imprimir», never the saved files or the screen; read when the print job
  starts, as today.
- **Logged** at each change: `Printer "Canon G1010 series": margins top 1.5,
  bottom 3.0, left 1.5, right 3.0 mm, saved in impresoras.toml` (or `not
  saved: <reason>`). The test print's log line names the four margins the
  same way.

### 5. Where the margins put the print

1. **The print's place with no margins** is today's with a margin of 0: the
   print fitted whole into Windows' printable area (`HORZRES` × `VERTRES`),
   keeping its shape, turned when the page is landscape, centered
   (`place_on_page`).
2. **Each margin moves its own edge of that place inward** by its
   millimeters converted at the page's resolution: across with `LOGPIXELSX`,
   down with `LOGPIXELSY`, each rounded to the nearest pixel. The opposite
   edge does not move.
3. **The print is stretched to fill what is left,** exactly (`StretchDIBits`
   takes any width and height). Its shape changes by about the difference
   between the share of its width and the share of its height the margins
   take: on 4 × 6 (101.6 × 152.4 mm) 1.3 % with 2 mm on all four sides,
   1.5 % with top 1.5, bottom 3.0, left 1.5 and right 3.0, and at most 10 %
   (5 mm left and right, 0 top and bottom).
4. **When the print is turned** onto a landscape page (clockwise, as today),
   its margins turn with it: the print's top margin goes on the page's right,
   its right margin at the page's bottom, its bottom margin on the page's
   left and its left margin at the page's top. «Arriba» is always the
   print's top. Each margin is converted where it lands on the page, so on
   a turned print the top and bottom margins go across with `LOGPIXELSX`
   and the left and right ones down with `LOGPIXELSY`.
5. **Too little left:** when the margins leave less than half of the print's
   width or height (only on very small pages), the print goes without
   margins, as today, with a warning in the log naming the four margins.
   The print's log line (point 6) then says `without margins, print at
   (x, y) w x h px` in place of the margins (my call).
6. **The log line of each print** keeps today's geometry and, in place of
   `margin M mm (a x b px)`, names the margins and where the print went:
   `margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm, print at (18, 18)
   1147 x 1747 px`, with `, turned` at the end when it was turned.
7. **Examples** (good tests, a print of 1200 × 1800):

   | Printable area | dpi (x, y) | Margins (top, bottom, left, right) | Print at (x, y), size |
   |---|---|---|---|
   | 1200 × 1800 | 300, 300 | all 0 | (0, 0), 1200 × 1800, as today |
   | 1200 × 1800 | 300, 300 | 1.5, 3.0, 1.5, 3.0 | (18, 18), 1147 × 1747 |
   | 1800 × 1200 | 300, 300 | 1.5, 3.0, 0, 0 | turned, (35, 0), 1747 × 1200 |
   | 1200 × 1800 | 600, 300 | all 1.0 | (24, 12), 1152 × 1776 |
   | 2550 × 3300 (letter) | 300, 300 | 1.5, 3.0, 1.5, 3.0 | (193, 18), 2147 × 3247 |
   | 100 × 150 | 300, 300 | 0, 0, 2.5, 2.0 | none: too little left |

   (1.5 mm is 18 px at 300 dpi, 3.0 mm is 35 px; on the letter page the
   print's place is (175, 0), 2200 × 3300.)

- **What changes with the update:** with the single margin, two opposite
  edges sat further in than the margin said (finding 2). Now each edge sits
  exactly at its margin, so with the old value copied to the four sides
  (decision 6) those two edges come out up to half a margin further out than
  before. The README says to print a test once after the update.

### 6. Where the margins are kept

In `impresoras.toml`, as before, now with a table per printer (the `toml`
crate sorts tables and keys, so the file reads in alphabetical order):

```toml
[colors."Canon G1010 series"]
brightness = 0
contrast = 10
cyan = 0
magenta = 0
saturation = 10
shadows = 20
yellow = 15

[margins_mm."Canon G1010 series"]
bottom = 3.0
left = 1.5
right = 3.0
top = 1.5
```

- **Reading the margins:**
  - an entry that is a number, today's form (`"Canon G1010 series" = 2.0`),
    gives that value to all four sides: this is how the owner's margin
    carries over;
  - an entry that is a table gives each side its value: `top`, `bottom`,
    `left`, `right`; a missing side is 0;
  - every value is clamped to 0…5 and rounded to the nearest half
    millimeter, as today;
  - a value that is not a number (or is NaN), an unknown key, and an entry
    that is neither a number nor a table are skipped with a warning in the
    log, as for the colors.
- **Reading the colors:** as before, with three more keys, `brightness`,
  `contrast` and `shadows`; a file without them (today's) gives them 0.
- **Writing:** always the table form with all four sides (as decimals:
  `1.0`, `1.5`) and all seven colors, through a temporary file renamed over
  the old one, as today. Every adjusted printer is written, also when its
  values are back at 0. A printer gets a margins table once its margins
  have been adjusted (or read from the file) and a colors table once its
  colors have, as today, so the file reads back as it was written (my
  call). One save writes the margins and the colors.
- **If saving fails,** the new value still applies until the program closes,
  and the margins page says so (decision 8), as the color page does for the
  colors. The two messages stay separate, and a save that succeeds clears
  both, as before.
- **An older version** (for example a backup `photobooth-respaldo.exe` from
  before this change) reads the table form as "not a number", skips it with
  a warning and prints that printer without margins; it ignores the three
  new colors; if it saves, both are dropped. Accepted, as last time: the
  backup is made again from the new version once it runs.

### 7. «Configuración»

`Configuracion-Margenes.dc.html` (2026-12-17).

- **The «Margen» row leaves «Impresora»,** and so does the note under it
  («Si la impresora corta las orillas de la foto, súbelo de medio en medio
  milímetro.») and its save message. With a printer chosen, «Impresora»
  shows its name, then «Mantenimiento de la impresora» and the tip (Windows),
  as before.
- **The two texts that say why there is nothing to adjust** now say
  "márgenes":
  - «No hay una impresora elegida. Elige una en la pantalla del evento para
    ajustar sus márgenes y su color.»
  - «Se imprime con el comando de impresión de photobooth.toml, así que los
    márgenes y el color no aplican.»
- **«Márgenes de la impresión»,** an outlined button like «Color de la
  impresión» (22 pt, 360 × 64), in «Cerrar»'s row at x 436 (the «Programa»
  column's left edge), beside «Color de la impresión», which stays at x 36.
  It shows when «Color de la impresión» does (a printer chosen, no
  `print_command`) and is disabled when it is (while reinstalling).
- **Tab:** «Mantenimiento de la impresora» (Windows), «Color de la
  impresión», «Márgenes de la impresión», then «Programa»'s buttons, then
  «Cerrar».
- **A tap on it** replaces «Configuración» with «Márgenes de la impresión»,
  as «Color de la impresión» does, with the same cover against stray presses
  after the switch.
- The panel loses the margin row's height, so its fullest state still fits.

### 8. «Márgenes de la impresión»

`Margenes-Impresion.dc.html` (2026-12-17). The same panel as «Color de la
impresión» (look, 1232 wide, centered; «Regresar», Esc and a tap outside go
back to «Configuración»). In points from the panel's top-left corner:

- **Title** «Márgenes de la impresión», 40 pt, at (36, 28).
- **The printer's name** at x 36, y 92, 360 wide, one row, as on the color
  page.
- **The four sides around a picture of the print.** Each side is its label
  (22 pt, ivory, centered over the buttons, one row of 24) and, 8 under it,
  «−» (64 × 64), the value (26 pt, centered in 104) and «+» (64 × 64), 10
  apart: 252 wide and 96 tall.
  - **«Arriba»** at (242, 130), centered over the picture.
  - **The picture** at (308, 240), 120 × 180.
  - **«Abajo»** at (242, 434), centered under it.
  - **«Izquierda»** at (36, 282) and **«Derecha»** at (448, 282), level with
    the picture's middle, 20 from it.
- **The picture** is the event screen's print preview (the template with
  the event's texts), fitted into 120 × 180 keeping its shape; until there
  is one, a rectangle in the color the event screen shows while it makes
  it. It does not change with the margins.
- **Right column,** x 740, 456 wide:
  - **The note** at y 92, 20 pt in the note color, at most 4 rows:
    «Cada número mueve solo su orilla de la impresión, medio milímetro por
    toque. Si una orilla sale cortada en el papel, súbela; si sale con una
    línea blanca, bájala.»
    While the last save of the margins failed, «No se pudieron guardar los
    márgenes; se usarán hasta cerrar el programa.» takes its place, in the
    problem color.
  - **«Imprimir prueba»** (260 × 64) at y 194, whatever the note's height.
  - **Its text** under it, at y 272, 456 wide, at most 4 rows and then «…».
- **«Regresar»** at the bottom right, at y 550 (20 under «Abajo»); the panel
  is 642 tall, so at 1280 × 720 it spans y 39 to 681.
- **Tab:** «Arriba»'s «−» and «+», then «Izquierda»'s, «Derecha»'s and
  «Abajo»'s, then «Imprimir prueba», then «Regresar».
- **«Imprimir prueba»** is the color page's test print (decision 7 of the
  print color design): the newest saved print, sent again with the current
  margins and colors. The two pages share it: one test at a time, a test
  sent from one page shows «Mandando la prueba a la impresora…» on the other
  until it ends, and opening either page resets a finished one. Its texts
  here, where they differ from the color page's:

  | When | Text | Tone |
  |---|---|---|
  | Ready | «Imprime otra vez la última impresión con estos márgenes, para compararla con la anterior.» | note |
  | Sent | «Se mandó la prueba a la impresora. Si una orilla sigue cortada o con línea blanca, muévela otro medio milímetro y prueba de nuevo.» | good |

  The others («Mandando la prueba a la impresora…», no print yet, cannot
  read it, cannot print it) are the color page's.
- **It must fit:** at 1280 × 720 and 1280 × 960, with the note at 4 rows,
  the test's text at 4 rows and the longest printer name, nothing overlaps
  and everything is inside the panel.

### 9. Documentation and mockups

- **README:**
  - «Configuración»: no margin row; the two buttons; the two texts.
  - A new section «Márgenes de la impresión»: what each side does, where the
    top is, the slight stretch, and the update: the old margin is copied to
    the four sides, and two edges may come out a little further out than
    before, so print a test once.
  - «Color de la impresión»: the seven values, the new note and the test's
    "Sent" text.
  - `impresoras.toml`: four margins and seven values per printer.
  - The first printer setup: "a margin" becomes "the margins".
  - Troubleshooting: "one edge is cut and the opposite one has a white line"
    (raise the cut side, lower the other) and "the blacks look gray"
    («Sombras», then «Contraste»).
  - The booth checks of "To check on the real booth" below.
- **CLAUDE.md:** the module map (`print/color.rs` seven values,
  `print/printers.rs` four margins, `print/printer.rs` the placement,
  `ui/maintenance.rs` three pages, the margins page's module).
- **Mockups,** in [2026-12-04-backgrounds/](2026-12-04-backgrounds/) and its
  README, marked 2026-12-17: `Color-Impresion.dc.html` (now seven values),
  `Margenes-Impresion.dc.html` (new) and `Configuracion-Margenes.dc.html`
  (new: «Configuración» without the margin row, with the two buttons). The
  owner's canvas shows the three on a page of their own, «Tonos y márgenes
  por lado», with the color page as `Color-Impresion-Tonos.dc.html`, so that
  its page of 2026-12-09 stays as it was.
- **The print color design** gets a line under its header: its decisions 1
  and 2 (three more values), 4 (the margins' new form), 5 («Configuración»'s
  bottom row and the two texts), 6 (the panel's layout) and 7 (the shared
  test print and its "Sent" text) are extended by this document.

## Architecture

| Where | What changes |
|---|---|
| `src/print/color.rs` | Seven values; the tone steps in the per-channel tables. Pure, tested |
| `src/print/printers.rs` | Four margins per printer, read from both forms, written as tables; the three new color keys |
| `src/print/printer.rs` | The placement with four margins, turned with the print (pure, tested); the print and the test print take four margins |
| `src/print/windows.rs` | `print_page` places with the four margins; its log line |
| `src/ui/maintenance.rs` | No margin row; «Márgenes de la impresión» in «Cerrar»'s row; the two texts; which of the three pages shows |
| `src/ui/print_color.rs` | Seven rows in two columns, the new note and "Sent" text, fixed places |
| A new module, for example `src/ui/print_margins.rs` | The margins page: its texts, what it shows, its layout and its drawing |
| `src/ui/event_screen.rs`, `src/ui/mod.rs`, `src/ui/booth_screen.rs` | Steps per side and their saving; the page switch; the print job and the test print with four margins; the preview handed to the margins page |

The pure parts carry the tests, as everywhere in the program.

## Error handling

- **`impresoras.toml`** missing, unreadable, invalid, with the old or the new
  form, or not writable: decision 6. The program never stops over it.
- **Margins that leave too little of the print:** decision 5.
- **No preview yet** for the margins page's picture: decision 8.
- **The test print:** as before, on screen and in the log.
- **The adjustment and the placement** cannot fail.

## Testing

Unit tests (new behavior starts with a failing test):

- **The tone math:** the examples of decision 2; with the three new values at
  0 the tables are today's for every ink value; black and white kept and
  every table rising (never falling) for each new value alone at every step
  and for all seven at their ends together; a gray stays gray; each step
  only when its value is not 0.
- **The values:** seven in the page's order, their keys and labels; steps of 5
  stopping at −50 and +50.
- **The file:** today's file (a number per printer) reads as four equal sides
  and its colors with the new three at 0; the table form round-trips with odd
  printer names; a missing side is 0; clamping and rounding per side (5.3 →
  5.0, −1 → 0, 1.26 → 1.5, 1.24 → 1.0); a non-number, NaN, an unknown key
  and an entry that is neither a number nor a table are skipped with
  warnings; writing always gives the table form; saving the margins keeps the
  colors and the other way round; a failed save keeps the value and shows
  only its own message; a later save clears both.
- **The placement:** the examples of decision 5; with all four at 0 it is
  `place_on_page`'s; changing one side's margin moves only that edge, also
  when turned; a resolution of 0 or less means no margin on that axis, as
  today.
- **«Configuración»:** no margin row; the two buttons only with a chosen
  printer and no print command, disabled while reinstalling; the two texts;
  the fullest state still fits.
- **«Color de la impresión»:** fits at 1280 × 720 and 1280 × 960 with the
  tallest texts; the rows level across the two columns; nothing moves when
  the note or the test's text changes; the new texts.
- **«Márgenes de la impresión»:** fits at both sizes with the tallest texts;
  the four sides, the picture and the right column do not overlap; nothing
  moves when the texts change; the save message takes the note's place; the
  test's texts by page; one test print shared by the two pages.
- **What is sent:** the margins and the tones only for a chosen printer; the
  saved print and the preview never change.

The walk under Xvfb (CLAUDE.md) cannot reach the pages: Linux lists no
printers, so none can be chosen. The layout tests and the checks on the real
booth cover them, as for the colors.

## To check on the real booth

1. After the update, «Márgenes de la impresión» shows the old margin on all
   four sides.
2. With the new values at 0, a print's colors look exactly as before.
3. «Sombras» +20 (for example) and «Imprimir prueba»: the dark parts are
   darker and the blacks deeper; white and the light parts do not change.
4. «Contraste» +15 and another test: darker darks and lighter lights.
5. «Brillo» +10 and another test: the whole print is lighter, its black and
   white unchanged.
6. «Abajo» up by 1 mm and a test: only the bottom edge moves; the top stays
   where it was. The same for one other side.
7. Setting the four margins so that no edge is cut and none has a white line.
8. The values and the margins are still there after closing and opening the
   program.
9. «−», «+», «Imprimir prueba» and «Regresar» by touch on both pages; one tap
   moves a margin by exactly 0.5 mm and a value by exactly 5; the page a tap
   opens stays open; Esc goes back to «Configuración».

## Left to the builder

- Names and module placement (for example a `Margins` type and a `Side`
  enum in `print/printers.rs`, the margins page in its own module).
- How the two pages share their look, their rows and the test print's
  state.
- How the margins page gets the preview to draw.
- Whether the tone steps run in the same tables as the inks (they should, so
  each pixel is looked up once per channel).
