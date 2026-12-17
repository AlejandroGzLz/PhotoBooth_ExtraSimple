# Mockups of the screens (chosen 2026-12-04)

These are the mockups the owner chose from: three backgrounds and the
screens drawn on them. Decisions 15 and 16 of the
[event setup design](../2026-12-04-event-setup-design.md) say what they
mean for the app. `Teclado.dc.html` and `Volver.dc.html` were added on
2026-12-05 for decision 16, a booth with only a touchscreen. The mockups
marked 2026-12-08 come from the first test on a real booth; the
[booth feedback design](../2026-12-08-booth-feedback-design.md) says what
they mean, and where it differs from the older mockups it wins. The two
marked 2026-12-09 show the print color adjustment of the
[print color design](../2026-12-09-print-color-design.md), which likewise
wins over the older ones. The three marked 2026-12-17 show the tones and
the margins per side of the
[print tone and margins design](../2026-12-17-print-tone-and-margins-design.md),
which wins over the 2026-12-09 ones where they differ.

They are design canvas files. Their markup gives the sizes (in a 1280 × 720
screen) and the colors; their scripts (`class Component`) draw the
backgrounds. They render in the owner's design canvas artifact
(<https://claude.ai/artifact/BMQYqYmupGC2DYRtjCTnBs>). Opened straight in a
browser they lack the canvas runtime (`support.js`), but the text is the
reference.

| File | What it shows |
|---|---|
| `Telon-Inicio.dc.html` | The start screen on the curtain |
| `Telon-Cuenta.dc.html` | The countdown on the curtain |
| `Telon-Procesando.dc.html` | "Procesando…" on the open curtain |
| `Confeti-Inicio.dc.html`, `Confeti-Procesando.dc.html` | The start and "Procesando…" on confetti |
| `Fuegos-Inicio.dc.html`, `Fuegos-Procesando.dc.html` | The start and "Procesando…" on fireworks |
| `Evento.dc.html` | The event screen |
| `Teclado.dc.html` | The event screen with the on-screen keyboard open, after a tap on "Texto 1era línea" |
| `Volver.dc.html` | The question after the top-right corner was held for 5 seconds, on the curtain's start screen («¿Volver al menú?» since 2026-12-08) |
| `Configuracion.dc.html` | 2026-12-08: the event screen with «Configuración» in its bottom row, and the «Configuración» panel open over it (decisions 6 and 7 of the booth feedback design) |
| `Configuracion-Color.dc.html` | 2026-12-09: the «Configuración» panel with the «Color de la impresión» button at its bottom left (decision 5 of the print color design); `Configuracion-Margenes.dc.html` replaces it |
| `Configuracion-Margenes.dc.html` | 2026-12-17: the «Configuración» panel without the margin row, with «Color de la impresión» and «Márgenes de la impresión» in «Cerrar»'s row (decision 7 of the print tone and margins design) |
| `Color-Impresion.dc.html` | 2026-12-17: the «Color de la impresión» panel with seven values in two columns, «Imprimir prueba» and «Regresar» (decision 3 of the print tone and margins design; the 2026-12-09 version had four values) |
| `Margenes-Impresion.dc.html` | 2026-12-17: the «Márgenes de la impresión» panel: the four sides around a picture of the print, the note, «Imprimir prueba» and «Regresar» (decision 8 of the print tone and margins design) |
| `Aviso-Esquina.dc.html` | 2026-12-08: the hint shown for about 5 seconds when the event starts; on the canvas it repeats every 8 seconds |
| `Confeti-Mas.dc.html` | 2026-12-08: the start screen on the livelier confetti |
| `FondoConfetiMas.dc.html` | 2026-12-08: the livelier confetti the app draws, at its defaults (`piezas` 210, `colores` «Más colores», `rapidez` 1.4); the other values are only for trying |
| `Icono.dc.html` | 2026-12-08: three program icons; the owner chose A, «Cámara» (symbol `ico-a`) |
| `FondoTelon.dc.html` | The curtain. `draw()` computes the fabric pixel by pixel and `trim()` draws the gold trim; `abierto` 0 is closed, 1 open |
| `FondoConfeti.dc.html` | The confetti before 2026-12-08: `piece()`, `step()`, `paint()`; `festejo` turns on the bursts. `FondoConfetiMas.dc.html` replaces it |
| `FondoFuegos.dc.html` | The fireworks: `launch()`, `explode()`, `step()`, `paint()`; `festejo` launches more often |
| `Camara.dc.html`, `Impresion.dc.html` | Stand-ins for the camera view and the print |
| `curtain-fabric-reference.js` | The fabric part of `FondoTelon.dc.html`'s `draw()`, unchanged, for Node: `node curtain-fabric-reference.js` prints the pixels that `the_curtain_matches_the_mockup` (`src/ui/backdrop.rs`) expects |

The app uses the curtain screens' positions for all three backgrounds.
