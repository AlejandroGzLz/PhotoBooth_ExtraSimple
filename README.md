# PhotoBooth Extra Simple

An extra simple photobooth for people tired of troubleshooting commercial
photobooth apps. Before the party, the staff set up the event on one screen:
the print's design, up to two lines of text such as the names, the
background of the guests' screen and the printer. Then guests press a
button: the booth counts down, takes three photos and prints them as two
identical strips on 4x6 photo paper, with the event's text under the photos.
No account, no internet, no activation. When something goes wrong (no
camera, camera busy, folder not writable, a print that fails) the screen
says so in plain words and the booth keeps going instead of crashing.

The booth runs on Windows 10 or 11 and is made for a Canon PIXMA G1110
photo printer; any printer installed in Windows works the same way. Its
screens are in Spanish. The program also runs on macOS and Linux, for
development: there it plays no sounds and prints only through a print
command (see [Settings](#settings)).

## How it works

When the program opens, it shows the staff's screen, **Configuración del
evento** (see [The event screen](#the-event-screen)). "Comenzar evento" hands
the screen to the guests. Everything there is in Spanish, in Crimson Pro
(the font of the print), on the background chosen for the event: a red
velvet curtain ("Telón rojo"), falling confetti ("Confeti") or fireworks
("Fuegos artificiales").

1. The live camera shows as a square in a gold frame, cropped to exactly
   what goes on the print, over "Toca la pantalla para tomar 3 fotos". For
   about 5 seconds after "Comenzar evento", a hint at the top-right corner
   says "Mantén presionada esta esquina para regresar al menú" (it never
   swallows a tap and never shows over the countdown).
2. A guest taps the screen. (Space, Enter and the other keys of a USB "big
   button" or a presenter clicker still work, though the screen no longer
   names a button.)
3. Three times: a 7-second countdown with a beep each second ("Foto 1 de 3"
   under the frame), then a different sound and a white flash as the photo
   is taken, and the frame freezes on the photo for 1.5 seconds. A
   session takes 25.5 seconds from the tap to "Procesando…".
4. "Procesando…" for 20 seconds: the three photos, the finished print, a
   bar with the time left and the print's state ("Enviando a la
   impresora…", then "¡Listo! Recoge tu foto en la impresora.", or "Tu foto
   quedó guardada." when nothing is printed). A tap does nothing
   meanwhile, so each print is on its way before the next group starts. On
   confetti, two cannons fire bursts; on fireworks, more go up.
5. Back to the start.

With `mirror_preview` (the default) the camera's picture is mirrored like
a mirror wherever the screen shows it: the live view, the frozen frame after
each photo, the three photos of "Procesando…" and the event screen's camera
view. The print, its preview on the event screen and the saved files are
never mirrored.

The print is a 4x6 inch portrait page (1200 x 1800 pixels at 300 dpi) with
two identical strips of three photos and the event's text under each strip.
It goes straight to the printer chosen for the event, with no dialog. Cut it
down the middle and two guests each take home a strip.

**A touchscreen alone is enough:**

- Tapping a text field on the event screen opens the program's own
  keyboard.
- Holding the top-right corner of the guests' screen for 5 seconds asks
  "¿Volver al menú?" (after 1 second a gold ring appears there and fills),
  and "Volver al menú" leads back to the event screen. A quick tap on the corner takes photos like a tap anywhere else.
- "Probar otra cámara" tries the next camera: on the event screen it is
  always under the camera's state, and on the guests' screen it comes with
  the message that the camera is not working.

## Getting the program

Windows needs nothing installed: every successful run of the CI on `main`
builds `photobooth.exe`, a single file with everything the booth needs. Only
the "N" editions of Windows, sold without media apps, first need Microsoft's
Media Feature Pack for the camera.

1. Open the
   [successful CI runs on `main`](https://github.com/AlejandroGzLz/PhotoBooth_ExtraSimple/actions/workflows/ci.yml?query=branch%3Amain+is%3Asuccess)
   and click the newest one.
2. At the bottom of its page, under **Artifacts**, click
   `photobooth-windows` (you need to be signed in to GitHub). It downloads
   as a zip file. Downloads are kept for 30 days, so take the newest run's.
3. Unzip `photobooth.exe` into a fixed folder such as `C:\PhotoBooth`, not
   into Downloads.
4. Double-click `photobooth.exe`. If Windows says it protected your PC (the
   program is not signed), click "More info", then "Run anyway".

The program keeps everything in the folder it starts in, which is its own
folder when you double-click it:

- `fotos`: the photos and prints, one folder per day; it appears at the
  first "Comenzar evento".
- `plantillas`: your templates; "Abrir carpeta de plantillas" creates it, or
  create it yourself.
- `ultimo-evento.toml`: the last event's choices, written by "Comenzar
  evento".
- `impresoras.toml`: the four margins (in millimeters) and the seven color
  values of each printer, by the printer's name; written when one of them
  changes in "Configuración". Delete the file to forget both (the margins
  go back to 0 mm and the colors to 0); a file that cannot be read is
  treated the same way, with a warning in the log.
- `photobooth.toml`: optional settings (see [Settings](#settings)).

- `photobooth-respaldo.exe`: a backup copy of the program. The first start
  makes it next to `photobooth.exe`. A later start makes it again only when
  the downloaded program is intact and the backup is missing or another
  version; "Revisar el programa" also repairs a damaged backup (see
  [Configuración](#configuración)).

The downloaded `photobooth.exe` is sealed by the CI, so the program can tell
whether it is intact. A copy you build yourself is not sealed and cannot be
checked. The program has its own icon, inside `photobooth.exe` and on the
window.

A black console window opens with the program and shows its log. Leave it
open: closing it closes the booth. To update, replace only `photobooth.exe`
with the newest one; the program updates its backup by itself, and photos,
templates and settings stay.

On macOS or Linux, build it from source (see [Development](#development)).

## First setup of the printer

Once, on the booth computer:

1. Install Canon's own driver for the PIXMA G1110 and connect the printer
   by USB.
2. In Windows' "Printers & scanners", open the printer's printing
   preferences and set 10x15 cm (4x6") paper, your photo paper as the media
   type, and borderless printing. The booth prints every page with these
   preferences and never shows a print dialog.
3. On the event screen, choose the printer under "Impresora". It is
   remembered for the next event.
4. In the same printing preferences, on the "Mantenimiento" tab, open "Ver
   estado de la impresora" and, in its "Opciones" menu, clear "Mostrar
   siempre el trabajo actual" ("Always Display Current Job"). Left checked,
   Canon's status monitor comes up at every print, and the booth's screen
   flickers and shows the desktop for a moment before "Procesando…".

With borderless set, the print fills the paper. With margins, nothing is
cut off; the print just shrinks a little. A printer that cuts the print's
edges anyway can be given margins, one per side, in "Configuración" (see
[Márgenes de la impresión](#márgenes-de-la-impresión)).

## The event screen

From top to bottom:

- **Plantilla:** the print's design (see [Templates](#templates)). "Plantilla
  sin logos (incluida)" is built in; the other entries are the image files
  in `plantillas`. "Abrir carpeta de plantillas" opens that folder.
- **Texto 1era línea:** and **Texto 2da línea:** the text on the print, up
  to 40 characters each. Tapping a field opens the on-screen keyboard. A
  line left empty is dropped and the other one gets the whole space, and
  each line gets the largest size that fits. Warnings under the fields list
  characters the font cannot print ("Estos caracteres no se pueden
  imprimir: …"; they are left out) and say when a line will print small
  ("La línea es muy larga; se imprimirá pequeña.").
- **Color del texto:** "Naranja", "Dorado" or "Gris oscuro". Choosing a
  template picks the color that matches its decoration; you can change it.
- **Fondo:** the guests' background: "Telón rojo", "Confeti" or "Fuegos
  artificiales".
- **Impresora:** the printers installed in Windows, then "No imprimir"
  (prints are only saved). Its margins, its print colors and
  "Mantenimiento de la impresora" are in "Configuración" (see [Configuración](#configuración)).
- On the right, the print as it will come out, which follows your changes.
  Under it are the live camera with its state ("Cámara lista", "Iniciando la
  cámara…" or why it is not working) and "Probar otra cámara".
- At the bottom, the date ("Hoy es viernes 4 de diciembre de 2026") and where
  the photos go ("Las fotos se guardan en: C:\PhotoBooth\fotos\2026-12-04").
  Check the date: the photo folders and the yearly cleanup depend on it.
- **Comenzar evento** starts the event. **Configuración** opens the
  printer's margins, print colors and maintenance and the program's check,
  backup and repair (see [Configuración](#configuración)). **Salir** closes the
  program.

**The on-screen keyboard** has the letters with ñ, "Mayús" (one tap: the
next letter in uppercase; two quick taps: uppercase until it is tapped
again), "´" (the next vowel gets an accent), "123" (digits and signs, and
ü), "Borrar", "espacio" and "Listo". An empty line starts with a capital, as
on a phone. The keyboard closes with "Listo", with a tap outside it and the
two text fields (that tap still does what it lands on), or as soon as a real
keyboard types.

**With a real keyboard,** Tab moves between the controls, Enter or Space
presses the focused one, and the arrow keys change the focused list or
choice. Accents and ñ come from the Windows keyboard layout. Esc twice closes
the program.

**What the screen remembers.** "Comenzar evento" saves the choices in
`ultimo-evento.toml`. The next time the program opens:

- The template, color, background and printer are the same as last time. If
  the template or the printer is gone, a note says so, and the included
  template or another printer (or "No imprimir") is chosen.
- The two lines come back only on the same event day, with "Texto
  recuperado del evento de hoy. Cámbialo si es otro evento." under them, so
  the next party never prints the last family's names.

With nothing remembered, the printer is Windows' default printer, or else
the only printer installed. Virtual printers such as "Microsoft Print to
PDF" are never chosen by themselves.

**Going back to the event screen** during the event: hold the top-right
corner for 5 seconds and tap "Volver al menú", or press Esc twice (the first
press shows "Presiona Esc otra vez para volver al menú"). A session in progress is dropped; its photos stay saved. The question
goes away with "Seguir con el evento", a tap outside it, the guest button,
or after 15 seconds, and it never starts photos.

The booth also goes back by itself when a new event day has begun and nobody
used it for 2 hours, for example on a laptop opened again at the next party.
Then the lines are empty and the screen says "Empezó un nuevo día: escribe
el texto del nuevo evento."

## Templates

All templates share the layout of the included one, "Plantilla sin logos
(incluida)" (`assets/print-template.png`); only the logo at the bottom and
the decoration's color change. A template is a PNG or JPEG of the whole 4x6
page, best at 1200 x 1800 pixels:

- The photo spots are large boxes of one solid color, like the gray boxes
  of the included template. Boxes at the same height get the same photo, so
  two strips of three take three photos per session.
- The event text goes between the two decorative lines under each strip, at
  x 108 to 488 and 708 to 1088, y 1385 to 1553 in a 1200 x 1800 page. Pages
  of another size scale these.
- The text color is suggested from the decoration: the top line under the
  left strip. Gold suggests "Dorado" and orange "Naranja".

To add a template, copy its file into `plantillas` ("Abrir carpeta de
plantillas" opens it, also while the program runs). The list shows it by
its file name without the extension, and reads the folder again each time
it opens. A file that cannot be used shows why under the list (for example
"No se encontraron los espacios para las fotos"), and "Comenzar evento"
stays off until another template is chosen.

## Photos and prints

- Each photo: `fotos\AAAA-MM-DD\photobooth_AAAAMMDD_HHMMSS_N.jpg`. It is
  square like the photo spots (1080 x 1080 from a 1920 x 1080 camera) and
  never mirrored.
- Each print: `fotos\AAAA-MM-DD\impresiones\photobooth_AAAAMMDD_HHMMSS_print.jpg`,
  1200 x 1800 and marked 300 dpi.
- Nothing is ever overwritten.

The day folder is the event's day, which changes at 6 a.m., not at
midnight: a party from 8 p.m. to 3 a.m. stays in one folder. It is set when
"Comenzar evento" is pressed. If photos cannot be saved there (a missing USB
drive, no permission), a red banner says "Las fotos NO se están guardando:
…" until saving works again.

**Yearly cleanup.** Each "Comenzar evento" deletes the day folders in
`fotos` that are more than 12 months older than the event's day. They are
deleted for good, not sent to the Recycle Bin. Only folders named exactly as
a date are touched, never anything else in `fotos`. The event screen says
what was done, for example "Se borraron 3 carpetas de fotos de hace más de
un año." Copy the photos you want to keep for longer somewhere else.

A wrong clock could delete the wrong folders, so nothing is deleted, and the
event screen asks you to check the computer's date, when:

- a folder is dated after today: "No se borraron fotos antiguas: hay
  carpetas con fecha posterior a hoy. Revisa la fecha de la computadora.";
- every dated folder except today's is more than a year old: "No se borraron
  fotos antiguas porque todas tienen más de un año. Revisa la fecha de la
  computadora." After a real year without events this blocks the cleanup
  once; it runs at the next event.

## Configuración

**Configuración**, on the event screen between "Comenzar evento" and
"Salir", opens a panel over it, with the printer's column beside the
program's column. It shows the program's version ("Versión del 5 de
diciembre de 2026 (5ad7492)": the date the program was built, which is the
date of the GitHub run you downloaded it from). "Cerrar", a tap outside the
panel or Esc closes it. It works by touch, by mouse and with Tab, Enter and
Esc.

**Impresora** (the printer chosen on the event screen):

- **Color de la impresión** and **Márgenes de la impresión** (two outlined
  buttons at the panel's bottom, beside each other; they show only when a
  printer is chosen and there is no `print_command`, and they are off while
  the program is being reinstalled) each open a page of the same panel,
  [described below](#color-de-la-impresión) and
  [after it](#márgenes-de-la-impresión). The panel has no margin row any
  more: with "No imprimir" or a `print_command` there is nothing to adjust,
  and the panel says so ("No hay una impresora elegida. Elige una en la
  pantalla del evento para ajustar sus márgenes y su color." and "Se
  imprime con el comando de impresión de photobooth.toml, así que los
  márgenes y el color no aplican.").
- **Mantenimiento de la impresora** (Windows only) opens Canon's IJ Printer
  Assistant Tool, which has Cleaning, Deep Cleaning, Ink Flush, Nozzle Check
  and Print Head Alignment. Without that tool it opens the chosen printer's
  printing preferences, whose Maintenance tab has them. The program cannot
  start a cleaning by itself: Canon offers no way to.
- Under it, a reminder of the cleaning that needs no computer: "Limpieza
  rápida sin computadora: mantén presionado el botón REANUDAR/CANCELAR de la
  impresora y suéltalo cuando la luz de alarma parpadee 1 vez."

**Programa** (the program's maintenance):

- **Revisar el programa** ("Revisa que el programa y su respaldo no estén
  dañados."): checks that `photobooth.exe` and its backup are intact and says
  so in plain words, for example "El programa está bien. El respaldo
  también." If the backup is missing, old or damaged, it makes a new one and
  says so. A program you built yourself says "Este programa no se puede
  revisar porque no es una copia descargada de GitHub."
- **Reinstalar el programa** appears only after a check, and only when the
  backup is good and the program is damaged ("El programa está dañado. El
  respaldo está bien: toca «Reinstalar el programa».") or a copy you built
  yourself. When you are running
  the backup, it appears if the main program is missing, damaged, cannot be
  checked or is another version; if the main program is fine and the same
  version ("Estás usando el respaldo. El programa principal está bien.") there
  is no button. The program closes and opens again with the good copy
  in place; the damaged one is moved to `photobooth-viejo.exe` and the program
  deletes it by itself shortly after. Photos, templates and settings are never touched. If it
  fails, the message says what went wrong and where the files are.
- **Reparar Windows** (Windows only) repairs Windows' own damaged files with
  DISM and then SFC. It takes 30 to 90 minutes or more, needs internet, and
  the booth cannot be used meanwhile. Tap it, read the question, and tap
  "Empezar la reparación" ("Cancelar" backs out). Windows asks for
  permission: answer yes. A window called "Reparar Windows" shows the
  progress and ends with "Listo. Reinicia la computadora." Close that window
  when it is done, and restart the computer. If you answer no, the panel
  says "Windows no dio permiso, así que la reparación no empezó."

**The program does not open.** Double-click `photobooth-respaldo.exe` in the
same folder: it is the same program, with the same photos, templates and
settings. Windows' SmartScreen may ask once: click "Más información", then
"Ejecutar de todas formas". Once it is open, tap "Configuración", "Revisar el
programa" and, if it offers it, "Reinstalar el programa": `photobooth.exe`
comes back and opens. If both files are damaged, download the program again
(see [Getting the program](#getting-the-program)).

### Color de la impresión

For a printer whose prints come out duller than the screen. The page shows
the chosen printer's name and seven values, each changed with "−" and "+",
in two columns:

| Value | "+" gives | Channel it changes |
|---|---|---|
| Saturación | more vivid colors ("−": grayer) | all three |
| Cian | more cyan ink | red |
| Magenta | more magenta ink | green |
| Amarillo | more yellow ink | blue |
| Brillo | a lighter print, mostly in the middle tones ("−": darker) | all three |
| Contraste | darker darks and lighter lights ("−": a flatter print) | all three |
| Sombras | darker dark tones and a deeper black; the light tones barely change ("−": lighter dark tones) | all three |

The last three change red, green and blue alike, so a gray stays gray, and
they never move black or white or swap two tones.

- Each tap moves a value by 5, from −50 to +50 (shown as "+15", "0",
  "−15"), and saves it at once in `impresoras.toml`, per printer. A printer
  never adjusted has 0 in all seven, and then the print is sent exactly as it
  is. Black and white never change.
- The note on the page says: "Solo cambia lo que se manda a esta impresora:
  las fotos guardadas y la pantalla quedan igual. Si un color sale apagado,
  súbelo de 5 en 5. Si los negros salen grises, sube «Sombras»; si toda la
  foto se ve plana, sube «Contraste»."
- Only what is sent to that printer changes: the saved photos, the saved
  print, "Procesando…" and the screen stay the same.
- **Imprimir prueba** prints the newest saved print again (the newest file in
  the `impresiones` folders of `fotos`) with the current colors and the
  printer's margins, so you can compare it with the earlier one. It runs in
  the background, one at a time, and saves nothing. The text beside it says
  how it went: "Mandando la prueba a la impresora…", "Se mandó la prueba a la
  impresora. Si todavía falta, sube o baja otros 5 y prueba de nuevo.",
  "Todavía no hay impresiones para probar: toma primero una sesión.", "No se
  pudo leer la última impresión (file name): reason." or "No se pudo imprimir
  la prueba en «printer»: reason."
- If saving the colors fails, the page says "No se pudieron guardar los
  colores; se usarán hasta cerrar el programa." and the log has the reason.
- "Regresar", Esc or a tap outside the panel go back to "Configuración".
- If Canon's own "Color/Intensidad" in "Preferencias de impresión" was set to
  "Manual", put it back on "Auto", so the two adjustments do not add up.

### Márgenes de la impresión

For a printer that does not put the print where the paper is: one edge cut
and the opposite one with a white line. The page shows the chosen printer's
name and four values around a small picture of the print, each changed with
"−" and "+": where a value sits says which edge it moves.

| Value | Moves |
|---|---|
| Arriba | the print's top edge down |
| Abajo | its bottom edge up |
| Izquierda | its left edge to the right |
| Derecha | its right edge to the left |

- The top is the print's top as people hold it: the top of the template,
  where the first photo of each strip goes, as in the event screen's
  preview, whichever way the page goes through the printer.
- Each tap moves a margin by 0.5 mm, from 0 to 5 mm (shown as "1.5 mm"), and
  saves it at once in `impresoras.toml`, per printer. A printer never
  adjusted has 0 on all four, and then the print goes where it always did.
- Each margin moves only its own edge, and the print is stretched a little
  to fill what is left: on 4x6 paper by about 1.3 % with 2 mm on all four
  sides, and at most 10 % (5 mm left and right, 0 top and bottom). It is not
  noticeable on a photo. If the margins leave less than half of the print's
  width or height (only on very small pages), the print goes without
  margins and the log says so.
- The note on the page says: "Cada número mueve solo su orilla de la
  impresión, medio milímetro por toque. Si una orilla sale cortada en el
  papel, súbela; si sale con una línea blanca, bájala."
- Only what is sent to that printer changes: the saved photos, the saved
  print, "Procesando…" and the screen stay the same. The picture on the page
  does not change with the margins.
- **Imprimir prueba** is the color page's: it prints the newest saved print
  again with the current margins and colors. The two pages share it: one
  test at a time, and a test sent from one page shows "Mandando la prueba a
  la impresora…" on the other until it ends. Its texts here: "Imprime otra
  vez la última impresión con estos márgenes, para compararla con la
  anterior." and, when it was sent, "Se mandó la prueba a la impresora. Si
  una orilla sigue cortada o con línea blanca, muévela otro medio milímetro
  y prueba de nuevo." The other texts are the color page's.
- If saving the margins fails, the page says "No se pudieron guardar los
  márgenes; se usarán hasta cerrar el programa." and the log has the reason.
- "Regresar", Esc or a tap outside the panel go back to "Configuración".

**After updating from a version with a single margin:** the old margin is
copied to the four sides, and `impresoras.toml` is rewritten with a table
per printer the first time something is saved. Before, two opposite edges
sat further in than the margin said; now each edge sits exactly at its
margin, so two edges may come out a little further out than before. Print a
test once after the update.

## Controls

| Who | Input | What happens |
|---|---|---|
| Guests | The button: Space, Enter, Page Down, Page Up, Right arrow, Down arrow (USB "big buttons" and presenter clickers send these keys), a mouse click or a screen tap | Starts a session on the guests' screen (the screen asks only for a tap) |
| Operator | Holding the top-right corner of the guests' screen for 5 seconds | Asks "¿Volver al menú?" |
| Operator | Esc twice within 2 seconds | On the guests' screen, back to the event screen; on the event screen, closes the program. One press only shows a notice |
| Operator | "Probar otra cámara", or C | Tries the next camera; a message gives its number for `camera_index` |
| Operator | R | Restarts the camera now |
| Operator | F11 | Toggles fullscreen |

Holding a key down does not start extra sessions. Presses are ignored during
the countdown and "Procesando…", and for 1 second after "Comenzar evento",
so a double tap or a second Enter on it starts nothing. On the event screen
the guest button never starts anything: at worst it types a space, which is
trimmed away. C, R and F11 work there only while no text field has the
cursor. When the camera is not working, a press or tap on the guests' screen
tries it again at once.

## Settings

Everything works without a settings file. To change something, copy
`photobooth.example.toml` from this repository to `photobooth.toml` in the
program's folder, and remove the `# ` in front of each setting you change.

| Key | Default | Meaning |
|---|---|---|
| `camera_index` | `0` | Which camera to use (see `--list-cameras`, or "Probar otra cámara") |
| `camera_width` | `1920` | Preferred camera width; the closest mode the camera supports is used |
| `camera_height` | `1080` | Preferred camera height |
| `countdown_seconds` | `7` | Countdown before each photo, 1 to 10 |
| `processing_seconds` | `20` | How long "Procesando…" stays on screen, 1 to 60 |
| `output_dir` | `"fotos"` | Where photos are saved: one folder per day, with the prints in its `impresiones` folder |
| `templates_dir` | `"plantillas"` | The templates offered on the event screen |
| `fullscreen` | `true` | Start fullscreen (`--windowed` overrides it) |
| `mirror_preview` | `true` | Show the camera's picture like a mirror wherever the screen shows it (live view, frozen frame, the three photos, the event screen's camera view); the print, its preview and the saved files are never mirrored |
| `sound` | `true` | The countdown beeps and the photo sound (Windows only) |
| `print_command` | `[]` | A program that prints each print instead of the event screen's printer (see below) |

A setting with a problem (a wrong value, a value out of range, a misspelled
name) is ignored and keeps its default, the other settings still apply, and
a yellow banner names the problem. `review_seconds` and `print_template`,
from the first version, no longer exist.

Leave `print_command` empty on Windows. When it is set, it runs for each
print instead of printing to the event screen's printer, on any system, and
the event screen says "Se usa el comando de impresión de photobooth.toml."
`{file}` is replaced by the print's path (or the path is added at the end
when no argument has `{file}`). No shell is involved, so paths with spaces
just work. On macOS and Linux it is the only way to print:

```toml
print_command = ["lp", "{file}"]
```

Command-line flags (`photobooth --help`):

| Flag | What it does |
|---|---|
| `--config FILE` | Use this settings file instead of `photobooth.toml` in the current folder |
| `--test-pattern` | Use an animated test image instead of a webcam |
| `--list-cameras` | Print the cameras this computer can see (number and name), then exit |
| `--windowed` | Run in a window instead of fullscreen |

## Troubleshooting

**The program does not open.** Double-click `photobooth-respaldo.exe` in the
same folder and follow [Configuración](#configuración). If that does not open
either, download the program again.

**"El programa está dañado."** The note on the event screen says the file
changed since it was downloaded (a disk problem, an antivirus, a bad copy).
Tap "Configuración", "Revisar el programa", and if it offers it, "Reinstalar
el programa". If it says the backup is damaged too, download the program
again.

**"Windows no dio permiso, así que la reparación no empezó."** You answered no
to Windows' permission question, or the account cannot give it. Tap "Reparar
Windows" again and answer yes, or sign in as an administrator.

**"No hay impresoras instaladas: las impresiones solo se guardarán."**
Windows has no printer apart from virtual ones such as "Microsoft Print to
PDF". Install Canon's driver, connect the printer and open the program
again: it reads the printers when it starts. Meanwhile prints are still
saved in `impresiones`.

**A print failed.** A red message names the printer, the reason and the
saved file, for example "No se pudo imprimir en «Canon G1010 series»:
<motivo>. La impresión quedó guardada en
impresiones\photobooth_…_print.jpg." The booth keeps going. Print that file
by hand from the day's `impresiones` folder.

**"¡Listo! Recoge tu foto en la impresora." but no print.** The job is in
Windows' print queue: a printer that is off or out of paper prints it later.
Canon's status monitor may show its own messages.

**The screen flickers and the desktop shows for a moment before
"Procesando…".** Canon's status monitor is coming up at every print: clear
its "Mostrar siempre el trabajo actual" (step 4 of
[First setup of the printer](#first-setup-of-the-printer)).

**The print does not fill the paper.** Set 10x15 cm photo paper and
borderless printing in the printer's preferences (see
[First setup of the printer](#first-setup-of-the-printer)). For each print,
the log has the printable area and the paper size Windows reported.

**No sound.** Sound goes to Windows' default output device, which may be a
monitor without speakers: choose the speakers in Windows' sound settings.
Check also that `photobooth.toml` does not say `sound = false`.

**The date is wrong.** The event screen shows "Hoy es …". Fix the computer's
date and time before "Comenzar evento": the photo folders and the yearly
cleanup use it.

**"La cámara no funciona".** Check the cable and that no other app (Zoom,
Teams, OBS, the browser) is using the camera. The booth tries again every
few seconds by itself; tap the screen or press the button to try at once.

**Wrong camera.** Tap "Probar otra cámara" until the right one shows; the
message gives its number to put in `camera_index`. Or run
`photobooth --list-cameras`.

**Black or frozen preview.** Check the lens cover or privacy shutter and
close other camera apps. A camera that sends no picture for 5 seconds
counts as not working and is restarted.

**Where are my photos?** The event screen shows the folder ("Las fotos se
guardan en: …"). A relative `output_dir` is relative to the folder the
program started in.

**The screen goes dark during the event.** Turn off the screen saver and
sleep in Windows' power settings.

**"Could not open the window".** The graphics driver needs OpenGL 2.0 or
newer. Update the graphics driver.

**macOS asks for camera access.** Allow it. The permission belongs to the
app you started the program from (for example Terminal). If you denied it
by mistake, turn it on in System Settings > Privacy & Security > Camera and
start the program again.

**One edge of the print is cut and the opposite one has a white line.** The
page is not centered under the print. Tap "Configuración", then "Márgenes
de la impresión": raise the margin of the cut side and lower the one of the
side with the white line, half a millimeter at a time, and tap "Imprimir
prueba" after each change.
If the side with the white line is already at 0.0 mm, check that the printer
is set to 10x15 cm photo paper and borderless printing (see
[First setup of the printer](#first-setup-of-the-printer)).

**The blacks look gray.** Tap "Configuración", then "Color de la
impresión": raise "Sombras" 5 at a time and tap "Imprimir prueba"; if the
whole print still looks flat, raise "Contraste" too.

**The prints look duller than the screen (the yellow looks weak).** Tap
"Configuración", then "Color de la impresión". Raise the dull color 5 at a
time ("Amarillo" for a weak yellow, "Saturación" for all the colors) and tap
"Imprimir prueba" after each change to compare it with the earlier print.
Canon's own "Color/Intensidad" in "Preferencias de impresión" should be on
"Auto", so the two adjustments do not add up.

**Linux: camera permission denied.** Add yourself to the `video` group
(`sudo usermod -aG video $USER`), then log out and back in.

## To check on the real booth

These depend on the booth's hardware and can only be checked there. Checks
1 to 26 come from earlier versions and still apply: any of them not yet done
on the booth is worth doing with this version. Checks 27 to 32 are from the
print color version and 33 to 41 are new with this one.

1. A print fills the 4x6 paper edge to edge when the printer is set to
   borderless photo paper. If not, the log has the page geometry Windows
   reported. If the print's edges are cut, raise the margins in
   "Configuración", "Márgenes de la impresión".
2. The beeps are audible. Sound goes to Windows' default output device, and
   a monitor without speakers may be the default.
3. "Mantenimiento de la impresora", in "Configuración", opens Canon's
   maintenance tool in front of the fullscreen program.
4. Printing works with the printer chosen by name and shows no dialog.
5. The webcam opens at its best mode: the log line "Using camera …" names
   it, and the live view is sharp and smooth. A USB button or clicker, if
   one is ever plugged in, starts the photos like a tap.
6. With a physical keyboard plugged in, ñ and accented letters typed on it
   reach the text fields (the on-screen keyboard has its own ñ and ´).
7. Confetti and fireworks move smoothly on the booth's computer, and the
   curtain appears within a few seconds of "Comenzar evento".
8. On a touchscreen, tapping a text field opens the program's keyboard, and
   Windows' own touch keyboard does not pop up over it (typing on it is
   check 18).
9. On a touchscreen, holding the top-right corner with a finger for 5
   seconds shows the question, and quick taps there still start photos.
10. **"Reparar Windows":**
    - Windows' permission prompt appears in front of the program;
    - after "Sí", the "Reparar Windows" window shows in front, runs DISM and
      then SFC with their progress, and ends with "Listo";
    - when that window is closed, the program comes back to the front;
    - after "No", the program comes back with its message.
11. Minimizing and restoring work while the program is fullscreen.
12. **The backup:**
    - `photobooth-respaldo.exe` appears next to `photobooth.exe` after the
      first start;
    - Windows Defender does not block the backup or the reinstall.
13. **Opening the backup:** a double click on `photobooth-respaldo.exe` opens
    the booth with the same photos and templates. SmartScreen may ask once:
    "Más información", then "Ejecutar de todas formas".
14. **Reinstalling:**
    - rename `photobooth.exe` (to simulate a missing program);
    - open `photobooth-respaldo.exe`, then "Configuración", "Revisar el
      programa" and "Reinstalar el programa";
    - `photobooth.exe` comes back and opens.
15. **Reinstalling a damaged program:**
    - copy `photobooth.exe` into a new empty folder, open it once and close
      it (it makes `photobooth-respaldo.exe`);
    - in PowerShell, in that folder, damage one byte of the seal's version
      (the program still runs, but counts as damaged):

      ```powershell
      $f = (Resolve-Path 'photobooth.exe').Path; $b = [IO.File]::ReadAllBytes($f); $b[$b.Length - 80] = $b[$b.Length - 80] -bxor 1; [IO.File]::WriteAllBytes($f, $b)
      ```

      (`Resolve-Path` matters: `[IO.File]` reads a relative path from the
      process's folder, not from PowerShell's current location);
    - open `photobooth.exe`: the note "El programa está dañado. Toca
      «Configuración» para revisarlo." shows on the event screen;
      "Configuración", "Revisar el programa" shows "El programa está dañado.
      El respaldo está bien: toca «Reinstalar el programa»." with the gold
      "Reinstalar el programa" (the version line shows a wrong year: the
      damaged byte is the first digit of the date); tapping it closes the
      program and opens the good copy;
    - `photobooth.exe` is then the same as the backup (`fc /b photobooth.exe
      photobooth-respaldo.exe` says no differences), and
      `photobooth-viejo.exe` is gone within a minute.
16. The version in the panel matches the date the program was built (the date
    of the GitHub run the download comes from).
17. **Fullscreen:** the program opens fullscreen on the 1920 × 1080 monitor,
    and the log says "Window: 1920 x 1080 pixels, fullscreen". F11 twice
    comes back fullscreen.
18. **The keyboard by touch:** fast with two fingers, slow, sliding, holding,
    between keys, on every row. The flash shows on each key, no letter comes
    out twice, and "Listo" never presses what was under it.
19. **Sloppy taps:** the other buttons also take them: the colors,
    "Comenzar evento", the panel's "−" and "+", and the question.
20. **The margins:** in "Configuración", "Márgenes de la impresión", print
    once with all four at 0.0 mm and once with all four at 1.0 mm on the
    Canon G1010. With the right margins the whole print shows. The margins
    are still there after closing and opening the program.
21. **The icon:** on the desktop (the file and its shortcut), in the taskbar,
    in Alt+Tab and in the title bar.
22. **The hint:** "Mantén presionada esta esquina para regresar al menú"
    shows for about 5 seconds after "Comenzar evento", and a tap during it
    starts the photos.
23. **The confetti** stays smooth on the booth's computer, also with the
    cannons in "Procesando…".
24. **The mirror:** the frozen frame and the three photos stay mirrored; the
    print does not.
25. **The countdown** goes from 7 to 1, with a beep each.
26. **The start screen** says "Toca la pantalla para tomar 3 fotos".
27. **No color change:** with all seven values at 0, a print looks exactly as
    before.
28. **Canon's own color:** in Canon's "Preferencias de impresión",
    "Color/Intensidad" is on "Auto".
29. **A color:** "Amarillo" +15 (for example) and "Imprimir prueba": the
    yellow is stronger on paper; the saved print in `impresiones` and the
    screen do not change.
30. **Saturation:** "Saturación" +10 and another test: the colors are
    livelier, and white and black are unchanged.
31. **Kept:** the values and the margins are still there after closing and
    opening the program.
32. **By touch:** "−", "+", "Imprimir prueba" and "Regresar" work by touch,
    one tap on "−" or "+" moves its value by exactly 5, and the page a tap
    opens stays open. Esc goes back to "Configuración".
33. **The old margin:** after the update, "Márgenes de la impresión" shows
    the old margin on all four sides.
34. **No change by itself:** with the three new values at 0, a print's
    colors look exactly as before.
35. **Sombras:** "Sombras" +20 (for example) and "Imprimir prueba": the dark
    parts are darker and the blacks deeper; white and the light parts do not
    change.
36. **Contraste:** "Contraste" +15 and another test: darker darks and
    lighter lights.
37. **Brillo:** "Brillo" +10 and another test: the whole print is lighter,
    its black and white unchanged.
38. **One side:** "Abajo" up by 1 mm and a test: only the bottom edge moves;
    the top stays where it was. The same for one other side.
39. **The four edges:** set the four margins so that no edge is cut and none
    has a white line.
40. **Kept, again:** the values and the margins are still there after
    closing and opening the program.
41. **By touch, on both pages:** "−", "+", "Imprimir prueba" and "Regresar"
    work by touch on "Color de la impresión" and on "Márgenes de la
    impresión"; one tap moves a margin by exactly 0.5 mm and a value by
    exactly 5; the page a tap opens stays open. Esc goes back to
    "Configuración".

## Development

You need Rust 1.95 or newer (`rustup update`).

- **Windows and macOS:** nothing else.
- **Linux:** install libclang first (the camera bindings are generated with
  it):
  - Debian, Ubuntu, Raspberry Pi OS: `sudo apt install libclang-dev`
  - Fedora: `sudo dnf install clang-devel`

  On a minimal Linux install without a desktop, the window also needs the
  `libxkbcommon-x11-0` package (X11).

```bash
cargo run -- --test-pattern --windowed   # try it without a camera
cargo run --release                      # what an event runs
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

The program ends up in `target/release/photobooth` (`photobooth.exe` on
Windows). Use `--release` for events: debug builds compose prints noticeably
slower.

Continuous integration (`.github/workflows/ci.yml`) checks the formatting
and runs clippy with `-D warnings` and the tests with `--locked` on Ubuntu,
Windows and macOS, for every pull request and every push to `main`. The
Windows job also builds the release program, checks that it needs no Visual
C++ runtime (`.cargo/config.toml` links the C runtime into it), seals a copy
in `dist\`, checks the seal with the program's own check and uploads that
copy as `photobooth-windows`. The Windows-only code (printing, sounds, opening the
maintenance tool) is built only on Windows, so that job is what checks it.
`CLAUDE.md` has notes for AI-assisted sessions, including how to check the
screens without a display.

Project layout:

```
src/
  main.rs                 start-up: logging, flags, settings, the window
  cli.rs                  command-line flags
  config.rs               photobooth.toml: defaults, read setting by setting
  event.rs                the event day, the text lines, colors, backgrounds, ultimo-evento.toml
  session.rs              the booth's state machine (countdown, photos, "Procesando…")
  storage.rs              saving JPEGs without overwriting, day folders, the yearly cleanup
  sound.rs                the beeps (played on Windows)
  camera/mod.rs           camera thread and frame sources
  camera/webcam.rs        USB webcams (nokhwa)
  camera/format.rs        ranking the camera modes
  camera/test_pattern.rs  the --test-pattern image
  print/layout.rs         templates, photo spots, text boxes, the included template
  print/text.rs           the event text in Crimson Pro
  print/compose.rs        filling the photo spots and drawing the text
  print/printers.rs       the four margins and the colors of each printer, impresoras.toml
  print/margins.rs        the four sides and their margins, the margin helpers
  print/color.rs          the seven color values and the adjustment of the image sent to a printer
  print/printer.rs        where a print goes, page placement with four margins, the test print, maintenance
  print/windows.rs        Windows printing (GDI), the printer list, the shell
  program.rs              the program's seal, check, backup and reinstall
  repair.rs               "Reparar Windows" (DISM, then SFC; Windows only)
  ui/mod.rs               the app: the two screens, the camera, background jobs, input
  ui/event_screen.rs      the event screen
  ui/widgets.rs           the event screen's lists and buttons
  ui/keyboard.rs          the on-screen keyboard
  ui/maintenance.rs       the "Configuración" panel (the printer's maintenance, the program's) and its three pages
  ui/print_color.rs       the "Color de la impresión" page and the cover after a page switch
  ui/print_margins.rs     the "Márgenes de la impresión" page
  ui/window.rs            the window: fullscreen or windowed, its icon
  ui/touch.rs             which presses count (a finger, not Windows' mouse echo of it)
  ui/booth_screen.rs      the guests' screen
  ui/backdrop.rs          the curtain, the confetti and the fireworks
assets/                   the included template, the font and its license
docs/superpowers/         designs, plans and the mockups of the screens
assets/icon.*             the program icon (icon.svg is the source)
build.rs                  puts the icon inside photobooth.exe (Windows)
photobooth.example.toml   every setting, with its default
```

## Not built yet

- other layouts, such as a 2x2 grid of four different photos;
- overlays and frames, GIF / boomerang / video;
- sharing (QR code, email, cloud);
- DSLR cameras (gphoto2, Canon EDSDK);
- an installer, or starting with Windows.

## License

Not chosen yet. The Crimson Pro font in `assets/fonts/` is under the SIL Open
Font License 1.1 (`assets/fonts/OFL.txt`).
