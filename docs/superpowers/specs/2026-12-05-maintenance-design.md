# Maintenance on the event screen: design

> **Changed on 2026-12-08:** [the booth-feedback design](2026-12-08-booth-feedback-design.md) replaces the «Mantenimiento» button and panel (now «Configuración», with the printer's column beside the program's) and the text of the notes on the event screen.

- **Date:** 2026-12-05
- **Status:** approved by the owner on 2026-12-05. Plan:
  [2026-12-05-maintenance.md](../plans/2026-12-05-maintenance.md).
- **Builds on:** [the event setup design](2026-12-04-event-setup-design.md)
  (merged in PR #2). Everything there still holds unless this document
  changes it. This document changes the event screen's start row
  (decision 2) and adds to how the program reaches the booth (decision 14).
- **Ships with:** PR #3, which links the C runtime into `photobooth.exe`. The
  owner wants to review all these changes before a new `photobooth.exe`
  reaches the booth.

## Intent and why

The owner runs photobooth cabins on old Windows PCs, and the staff who set
them up are not computer-savvy. The owner asked for two maintenance options
on the configuration (event) screen:

- *"Una opción de revisar integridad del programa, puede ser una comparación
  de hash simple, puede ayudar a diagnosticar en caso de problemas. Sería
  ideal si pudiera reinstalar a partir de otro archivo."*
- *"Una opción de realizar en Windows /RestoreHealth de DISM y /Scannow en
  secuencia a través de un shortcut. En las PC viejas es común que haya
  componentes dañados, facilitaría su mantenimiento por el personal menos
  conocedor de computadoras."*

So the staff should be able to:

- learn, in plain words, whether the program file is damaged;
- put a good copy back with one tap;
- repair Windows' own files without typing commands.

"Shortcut" means a button on the event screen that runs both commands.

The project's guiding principle still applies: the owner should never have
to troubleshoot. Every result is a plain-Spanish message that says what to
do next.

## Goals

1. **A "Mantenimiento" button** on the event screen opens a panel with the
   maintenance options.
2. **"Revisar el programa"** checks `photobooth.exe` and its backup against
   the SHA-256 fingerprint that CI recorded in each file. It says in plain
   Spanish whether each one is fine, and shows the program's version.
3. **An automatic backup.** The program keeps a copy of itself,
   `photobooth-respaldo.exe`, in its own folder. The copy is made only from a
   program that passed the check, the first time the program runs and after
   each update. (Option A, chosen by the owner, see
   [Approaches considered](#approaches-considered).)
4. **"Reinstalar el programa"** appears when the program is damaged and the
   backup is good. The program closes, the backup takes its place, and the
   program opens again. Photos, templates and settings are not touched.
5. **When the program does not open at all,** the staff double-click
   `photobooth-respaldo.exe`. It works like the program, with the same
   photos and templates, and it can reinstall the main program.
6. **When both files are damaged,** the panel says that the program has to
   be downloaded again.
7. **"Reparar Windows"** (Windows only) runs `DISM /Online /Cleanup-Image
   /RestoreHealth` and then `sfc /scannow` in one window. It first explains
   the conditions and asks for confirmation:
   - it takes 30 to 90 minutes or more;
   - it needs internet;
   - Windows asks for permission;
   - the computer should restart afterwards.

   SFC runs even if DISM fails.

## Non-goals

- Choosing another file to install from (option B). It could be added
  later, for example for updates.
- Downloading or installing updates from the internet.
- Signing the program with a code-signing certificate.
- Checking the templates, the settings or the photos. They are already
  checked when they load.
- Checking the disk (`chkdsk`), drivers or the camera.
- Reading DISM's and SFC's results and explaining them in the app. Windows
  shows its own progress and results in its window.
- Restarting Windows from the app.
- Loading Media Foundation only when the camera starts (delay-loading), so
  that the program would also open on the "N" editions of Windows without
  the Media Feature Pack. It changes how the program starts and is a change
  of its own.
- An installer (still a non-goal of the event setup design).
- Any change to the guests' screen.

## Anti-goals

- **A false alarm:** "El programa está dañado" for a program that is fine.
  A wrong seal format or a mismatch between how CI seals and how the program
  checks would say this for every copy. CI must check each sealed
  `photobooth.exe` with the program's own check before uploading it
  (decision 2).
- **A booth left without a working program.** A reinstall must never delete
  or overwrite the only good copy. If any step fails, everything goes back
  as it was (decision 5).
- **A backup made from a damaged program,** which would overwrite a good
  backup with a bad one.
- **Touching anything but the two program files.** This includes `fotos`,
  `plantillas`, `photobooth.toml` and `ultimo-evento.toml`.
- **Starting the Windows repair by accident,** above all during an event: it
  makes an old PC slow for an hour. It takes two taps and Windows'
  permission.
- **A screen that freezes** while checking, copying or waiting for Windows.

## Constraints

- **Booth:**
  - Windows 10 or 11.
  - The program lives in a fixed folder that its user can write to, such as
    `C:\PhotoBooth`, as the README already says.
  - The staff's Windows account may or may not be an administrator. Windows'
    permission prompt handles both cases.
- **Touch:** a touchscreen alone is enough to run the booth (decision 16 of
  the event setup design). Every new control works by touch, by mouse and
  with the keyboard alone (Tab, Enter or Space, Esc).
- **Conventions:**
  - Pure functions carry the tests; screen and system code stay thin.
  - On-screen text is in Spanish with "tú", quoted exactly as below.
  - Code, logs, comments and repository text are in English.
- **Dependencies:** new ones need a clear reason. `sha2` is the only new
  crate (see [Approaches considered](#approaches-considered)).
- **CI:** it still runs fmt, clippy and the tests on Ubuntu, Windows and
  macOS. Windows-only code can only be built there.

## Approaches considered

### Where the good copy for a reinstall comes from

- **Options:**
  - **A. A backup the program keeps by itself,** next to itself.
  - **B. A file the staff choose,** from a USB stick or Downloads.
  - **C. Both.**
- **Chosen:** A (the owner's choice).
- **Why:**
  - A asks nothing of the staff.
  - It also covers a program that no longer opens: the backup is a program
    that can be opened.
  - Its risk is that it lives on the same disk as the program. B would also
    help with updates, but someone must have the file at hand and find it.
- **Cost:** the owner asked whether A slows the program's start. It does
  not:
  - At each start, the program compares only the seals at the end of the two
    files, a few bytes.
  - The full check and the copy run only on the first start and after an
    update. They take about a second on an old PC, in the background, after
    the event screen is showing.

### Where the fingerprint lives

- **Options:**
  - **Appended to the end of `photobooth.exe` by CI**, with the version.
  - A separate `.sha256` file.
  - A code-signing certificate, checked by Windows.
- **Chosen:** appended by CI.
- **Why:**
  - Every copy carries its own fingerprint, the backup included. Windows
    ignores data after the end of a program, so it still runs.
  - A separate file gets lost when someone copies only the program, and the
    backup would need its own.
  - A certificate costs money every year and needs an identity check. It
    would also stop the SmartScreen warning. It can be considered later.

### Where the maintenance lives

- **Options:**
  - **Inside `photobooth.exe`, on the event screen.**
  - A separate maintenance program.
  - Windows shortcuts or `.cmd` files, run with "Run as administrator".
- **Chosen:** inside the program.
- **Why:**
  - The owner asked for it on the configuration screen.
  - A second program is another file to look after, and the backup already
    covers a program that does not open.
  - Shortcuts need a right-click and a choice that the staff would have to
    learn.

### How the program computes SHA-256

- **Options:**
  - **The `sha2` crate** (RustCrypto).
  - Windows' own cryptography (CNG), through `windows-sys`.
  - A CRC-32 with `crc32fast`, which the build already has.
- **Chosen:** `sha2` *(my call)*.
- **Why:**
  - The same check runs on every system, so it and its tests run in the
    development container and in every CI job, not only on Windows.
  - CI seals with SHA-256 from .NET, which Windows' PowerShell has built in.
  - CNG would make the check Windows-only code that only CI can build.
  - A CRC-32 is not what people call a hash, and Windows' tools cannot
    compute it.

## Decisions

### 1. The "Mantenimiento" button and panel

**The button.** The event screen's start row becomes:

```
[        Comenzar evento        ] [ Mantenimiento ] [ Salir ]
```

- "Mantenimiento" is outlined and has ivory 22-point text, like "Salir".
  "Comenzar evento" shrinks to make room.
- In keyboard order it comes after "Comenzar evento" and before "Salir", so
  the nine Tabs to "Comenzar evento" in CLAUDE.md's walk do not change.
- It shows on every system *(my call)*. The program check works everywhere,
  which also lets the panel be checked under Xvfb. "Reparar Windows" shows
  only on Windows.

**The panel.** Tapping the button opens a panel over the event screen, as
the owner saw it:

```
┌ Mantenimiento ──────────────────────────────────┐
│ Versión del 5 de diciembre de 2026 (5ad7492)    │
│                                                 │
│ [ Revisar el programa ]                         │
│   Revisa que el programa y su respaldo no       │
│   estén dañados.                                │
│ [ Reinstalar el programa ]   (only when offered)│
│                                                 │
│ [ Reparar Windows ]                             │
│   Repara los archivos dañados de Windows con    │
│   DISM y SFC. Tarda de 30 a 90 minutos o más y  │
│   necesita internet.                            │
│                                      [ Cerrar ] │
└─────────────────────────────────────────────────┘
```

- **Look:** like the question "¿Volver a la configuración?" (`Volver.dc.html`):
  - the screen behind is dimmed;
  - the panel has a dark fill, a gold border and the title in Crimson Pro;
  - outlined buttons have ivory text;
  - the button that goes ahead with an action ("Reinstalar el programa",
    "Empezar la reparación") is gold.
- **Sizes:**
  - buttons at least 64 points tall, for fingers;
  - text 20 points or larger, wrapping inside the panel;
  - it fits the 1280 × 720 design box and scales like the rest of the screen.
- **Result colors:**
  - green for "bien" (the camera's "Cámara lista" green);
  - the event screen's error red for problems;
  - the note color for explanations.
- **The version line** shows only for a sealed program (decision 2),
  without waiting for a check: reading a seal is instant.
- **Closing:** "Cerrar", a tap outside the panel, or Esc.
  - Esc closes the panel and does not count towards the two presses that
    close the program.
- **While the panel is open, only the panel reacts:**
  - taps and keys do not reach the form behind it;
  - C (next camera) and R (retry the camera) do nothing;
  - the on-screen keyboard closes when the panel opens.
- **Background work:** every check, copy and wait runs in a background job.
  Only one maintenance job runs at a time. While one runs, its button shows
  what it is doing ("Revisando…", "Reinstalando…") and the other program
  buttons wait.
  - The startup job (decision 4) counts as one. Until it ends, about a
    second, "Revisar el programa" waits.
  - While a reinstall runs, the panel cannot be closed *(my call)*. Otherwise
    an event could start just before the program closes and reopens.

### 2. The seal: the fingerprint CI records in the program

**The format** (exact, shared by CI and the program). CI appends 80 bytes to
the end of `photobooth.exe`:

| Bytes | What |
|---|---|
| 32 | The version: ASCII, padded on the right with spaces, for example `2026-12-05 5ad7492` |
| 32 | The SHA-256 of everything before these 32 bytes: the program and the version |
| 16 | The marker `PhotoBooth seal1` (ASCII) |

- **A file is sealed** when it is at least 80 bytes long and ends with the
  marker.
- **A sealed file is intact** when the SHA-256 of all its bytes except the
  last 48 equals the recorded one. The version is covered, so a damaged
  version also counts as damage.
- **The version** is the build's date (UTC, `YYYY-MM-DD`), a space, and the
  first 7 hex digits of the commit. For pull requests that is the PR's head
  commit, not GitHub's merge commit.
- **On screen** it reads "Versión del 5 de diciembre de 2026 (5ad7492)". A
  version that does not parse shows as it is: "Versión <texto>".

**CI** (Windows job), after "Check that photobooth.exe needs no Visual C++
runtime":

1. **Copy** `target\release\photobooth.exe` to `dist\photobooth.exe` and seal
   the copy. `target\` stays untouched, so a cached or reused build is never
   sealed twice. The sealing, in PowerShell 7, appends to the file rather
   than joining byte arrays, which PowerShell would turn into a slow
   20 MB object array:

   ```pwsh
   $exe = 'dist\photobooth.exe'
   $version = '{0:yyyy-MM-dd} {1}' -f (Get-Date).ToUniversalTime(), $env:COMMIT.Substring(0, 7)
   $s = [IO.File]::Open($exe, [IO.FileMode]::Append, [IO.FileAccess]::Write)
   try { $b = [Text.Encoding]::ASCII.GetBytes($version.PadRight(32)); $s.Write($b, 0, $b.Length) } finally { $s.Dispose() }
   $hash = [Convert]::FromHexString((Get-FileHash -Algorithm SHA256 $exe).Hash)
   $s = [IO.File]::Open($exe, [IO.FileMode]::Append, [IO.FileAccess]::Write)
   try { $m = [Text.Encoding]::ASCII.GetBytes('PhotoBooth seal1'); $s.Write($hash, 0, 32); $s.Write($m, 0, 16) } finally { $s.Dispose() }
   ```

   `COMMIT` is `${{ github.event.pull_request.head.sha || github.sha }}`.
2. **Check the seal with the program's own check** *(my call)*: an ignored
   test, `program::tests::ci_sealed_exe_is_intact`
   (`#[ignore = "CI runs it on the sealed photobooth.exe"]`), reads the file
   named by the environment variable `PHOTOBOOTH_SEALED_EXE` and checks it
   with the same code the panel uses. It fails unless the file is sealed and
   intact; without the variable it fails and says so. The step sets the
   variable to the full path of `dist\photobooth.exe` and runs
   `cargo test --locked -- --ignored --exact program::tests::ci_sealed_exe_is_intact`,
   which reuses the build of the earlier `cargo test --locked` step. CI does
   not start `dist\photobooth.exe` itself: the program needs Media
   Foundation, which a CI runner may lack, and checking it that way would
   need a command-line flag of its own. The test program already runs on the
   runner, like the other tests.
3. **Upload `dist\photobooth.exe`** as the `photobooth-windows` artifact
   (instead of `target\release\photobooth.exe`).

No new command-line flag is added for this.

**Local builds** (`cargo build`, `cargo run`) are not sealed. They never make
a backup, and the panel says they cannot be checked.

**At startup** the log names the program file and its version, or says it is
not sealed.

### 3. The two files and their states

**The names:**

- **The backup** is always `photobooth-respaldo` plus the system's program
  extension (`.exe` on Windows). It sits in the running program's folder,
  the folder of `std::env::current_exe()`.
- **When the running file has the backup's name,** the program is running
  *as the backup*. The main program is then `photobooth.exe` in the same
  folder.
- **Otherwise** the running file is the main program, whatever its name (a
  browser may have saved it as `photobooth (1).exe`).

**Each file is in one of these states:**

- **intact,** with its version;
- **damaged** (sealed, but the hash does not match);
- **not sealed;**
- **missing;**
- **unreadable,** with the reason.

**Two files are the same build** when their last 80 bytes are equal. This is
how the startup check avoids reading whole files.

### 4. The backup

**At startup**, in a background job that starts once the event screen is
showing:

- **When running as the main program:**
  1. If the program is not sealed, do nothing.
  2. If the backup is the same build, do nothing.
  3. Otherwise check the program fully.
     - If it is intact, make the backup.
     - If it is damaged, make no backup. Add a note to the event screen's
       notes: "El programa está dañado. Toca «Mantenimiento» para
       revisarlo."
- **When running as the backup:** add the note "Estás usando el respaldo del
  programa. Toca «Mantenimiento» para revisar el programa principal." Make
  no backup.
- **In both cases,** delete what an earlier reinstall or copy left behind
  (decision 5): `photobooth-viejo.exe` and any `*.nuevo` file of the two
  names. The old program may still be closing, so keep trying for about a
  minute *(my call)*. Anything left is tried again at the next start.

**Making the backup:**

1. Copy the verified program to `photobooth-respaldo.exe.nuevo`.
2. Check the copy.
3. Rename it over `photobooth-respaldo.exe`.

If anything fails, the temporary file is deleted and the old backup stays as
it was. The failure is logged, and the panel's check reports it.

**Updates:** the owner replaces `photobooth.exe` with a new download, as the
README already says. At its first start, the new version checks itself and
replaces the backup.

- If the new download is damaged, the old backup stays, and the event screen
  shows the damaged-program note.
- If the new version crashes before its startup job runs, the backup still
  holds the previous version, which the staff can open.
- Otherwise the backup follows the program: after an update it holds the new
  version, not the previous one. It is there to repair damage, not to go
  back to an older version.

### 5. "Revisar el programa" and "Reinstalar el programa"

**"Revisar el programa"** checks both files fully. When running as the main
program, it also makes the backup if needed. It then shows one of the
results below.

- Before the first check, the text under the button is "Revisa que el
  programa y su respaldo no estén dañados."
- While it runs, the text is "Revisando…".

**Running as the main program:**

| Program | Backup | Message | Then |
|---|---|---|---|
| intact | intact, same build | "El programa está bien. El respaldo también." | — |
| intact | missing | "El programa está bien. No había respaldo, así que hice uno." | makes the backup |
| intact | damaged, not sealed or unreadable | "El programa está bien. El respaldo estaba dañado, así que hice uno nuevo." | makes the backup |
| intact | intact, another build | "El programa está bien. El respaldo era de otra versión, así que lo actualicé." | makes the backup |
| intact | making the backup failed | "El programa está bien, pero no se pudo hacer el respaldo: <motivo>." | — |
| damaged | intact | "El programa está dañado. El respaldo está bien: toca «Reinstalar el programa»." | offers the reinstall |
| damaged | anything else | "El programa está dañado y no hay un respaldo bueno. Hay que descargar el programa otra vez." | — |
| not sealed | intact | "Este programa no se puede revisar porque no es una copia descargada de GitHub. Si falla, toca «Reinstalar el programa» para poner el respaldo." | offers the reinstall |
| not sealed | anything else | "Este programa no se puede revisar porque no es una copia descargada de GitHub." | — |
| unreadable | anything | "No se pudo revisar el programa: <motivo>." | — |

When the reinstall is offered and the backup is another build, a second line
names it: "El respaldo es la versión del <fecha> (<commit>)."

**Running as the backup** (main program = `photobooth.exe`):

| Backup (running) | Main program | Message | Then |
|---|---|---|---|
| intact | intact, same build | "Estás usando el respaldo. El programa principal está bien." On Windows, also: "Si no abre, prueba «Reparar Windows»." | — |
| intact | intact, another build | "Estás usando el respaldo. El programa principal está bien, pero es otra versión: la del <fecha> (<commit>). Si no abre, toca «Reinstalar el programa» para poner la versión de este respaldo en su lugar." | offers the reinstall |
| intact | damaged or unreadable | "Estás usando el respaldo. El programa principal está dañado: toca «Reinstalar el programa»." | offers the reinstall |
| intact | missing | "Estás usando el respaldo. El programa principal no está: toca «Reinstalar el programa»." | offers the reinstall |
| intact | not sealed | "Estás usando el respaldo. El programa principal no se puede revisar: toca «Reinstalar el programa» para cambiarlo por el respaldo." | offers the reinstall |
| damaged | intact | "El respaldo que estás usando está dañado. Ciérralo y abre photobooth.exe." | — |
| damaged | anything else | "El respaldo y el programa principal están dañados. Hay que descargar el programa otra vez." | — |
| not sealed | anything | "Este programa no se puede revisar porque no es una copia descargada de GitHub." | — |
| unreadable | anything | "No se pudo revisar el programa: <motivo>." | — |

When the main program is intact but another build, the reinstall is offered
*(my call)*: it puts the backup's version back, so an update that does not
open on this computer can be undone without a download. "Reparar Windows" is
not suggested then, because the other version is the likelier cause.

**"Reinstalar el programa"** appears in gold under the result, only when the
result offers it.

- Its text: "El programa se cerrará y se abrirá de nuevo. Las fotos, las
  plantillas y los ajustes no se tocan."
- One tap starts it, with no second question *(my call)*. The button only
  appears after a check found a problem, and the action loses nothing.
- While it runs, the text is "Reinstalando…".

**The steps.** The good file is the backup when running as the main
program, and the running file itself when running as the backup. The target
is the running file's path, or `photobooth.exe` when running as the backup.
The old copy goes to `photobooth-viejo.exe` in the same folder.

1. Check the good file fully. It must be intact.
2. If `photobooth-viejo.exe` exists, delete it. If that fails, stop:
   nothing was changed yet.
3. If the target exists, rename it to `photobooth-viejo.exe`. Windows allows
   renaming a running program, but not overwriting it.
4. Copy the good file to `<target>.nuevo`, check the copy, and rename it to
   the target.
5. **If step 4 fails:**
   - delete `<target>.nuevo`;
   - rename `photobooth-viejo.exe` back to the target;
   - show "No se pudo reinstalar el programa: <motivo>. Todo quedó como
     estaba."
6. **Stop the camera** *(my call)*, so the new program can open it.
7. **Start the target** with the same command-line arguments and the same
   working folder. That folder holds `fotos` and `plantillas`. If it cannot
   start, show "El programa quedó reinstalado, pero no se pudo abrir:
   cierra este programa y abre photobooth.exe con doble clic." and stay
   open.
8. **Close this program** the usual way. Photo and print jobs still finish
   (`on_exit`).

The new program deletes `photobooth-viejo.exe` at its start (decision 4).
Text typed on the event screen and not yet started is lost, as with any
restart *(my call)*.

### 6. "Reparar Windows" (Windows only)

**The steps:**

1. **"Reparar Windows"** shows its text: "Repara los archivos dañados de
   Windows con DISM y SFC. Tarda de 30 a 90 minutos o más y necesita
   internet."
2. **The first tap** replaces that text with the confirmation: "No uses la
   cabina mientras tanto y no apagues la computadora. Windows te pedirá
   permiso. Al terminar, reinicia la computadora." Two buttons follow:
   "Empezar la reparación" (gold) and "Cancelar".
3. **"Empezar la reparación":**
   1. In a background thread, the program asks Windows to run `cmd.exe` as
      administrator. It uses `ShellExecuteExW` with the verb `runas`,
      `SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC` and `SW_SHOWNORMAL`, and
      sets the owner window (`hwnd`) to the foreground window, which is the
      booth. The booth is not minimized yet: with a minimized requester and
      no owner window, Windows tends to show the permission prompt as a
      flashing taskbar button instead of in front.
   2. When the repair has started, the program minimizes its window, so
      that the repair window is in front of it.
   3. `cmd.exe` is `%SystemRoot%\System32\cmd.exe`, or plain `cmd.exe` when
      `SystemRoot` is not set.
   4. The call waits while Windows shows its prompt, which is why it runs in
      the background.

**The outcomes:**

| What happens | The program |
|---|---|
| The staff say no (`ERROR_CANCELLED`) | Restores its window and shows "Windows no dio permiso, así que la reparación no empezó." |
| Any other failure | Restores its window and shows "No se pudo empezar la reparación: <motivo>." |
| The repair starts | Stays minimized and shows "La reparación está corriendo en la ventana «Reparar Windows». No apagues la computadora." "Reparar Windows" stays disabled while it runs |
| The repair window closes (the process ends) | Restores and focuses its window and shows "Se cerró la ventana de la reparación. Si llegó a «Listo», reinicia la computadora." |

**Waiting for the repair.** The thread that waits for the repair process
(`WaitForSingleObject`) is not one of the jobs the program waits for when it
closes. Closing the program during a repair must not hang, and the repair
goes on by itself.

**Minimized windows.** The restore comes from `App::logic`, which eframe 0.38
keeps running while the window is minimized; `App::ui` does not.

- Restore means `Minimized(false)`, then `Focus`.
- Fullscreen stays as it was.

**The command line** is built by a pure function and tested.

- It is `/k`, then one quoted string of commands joined with ` & `. Never
  `&&`, so SFC runs even when DISM fails:

  ```
  /k "title Reparar Windows & echo Paso 1 de 2: DISM repara la imagen de Windows. Puede tardar mucho, no cierres esta ventana. & DISM /Online /Cleanup-Image /RestoreHealth & echo. & echo Paso 2 de 2: SFC revisa y repara los archivos de Windows. & sfc /scannow & echo. & echo Listo. Reinicia la computadora. Ya puedes cerrar esta ventana."
  ```

- `/k` keeps the window open with Windows' results until the staff close it.
- The echo texts avoid characters that `cmd` treats specially (`< > | ^ ( )`)
  and accents, so the console's code page cannot garble them.
- DISM and SFC print their own progress and results, in Windows' language.

### 7. Documentation

- **README:**
  - **"Getting the program":** the first start makes
    `photobooth-respaldo.exe` next to the program. To update, replace only
    `photobooth.exe`; the program updates its backup by itself.
  - **A "Maintenance" section,** next to "Printer maintenance":
    - the panel;
    - what "Revisar el programa" and "Reinstalar el programa" do;
    - what to do when the program does not open (double-click
      `photobooth-respaldo.exe`; SmartScreen may ask once);
    - "Reparar Windows": time, internet, permission and the restart.
  - **Troubleshooting entries:** "The program does not open"; "El programa
    está dañado"; "Windows no dio permiso".
- **CLAUDE.md:**
  - the module map;
  - the seal (format, local builds are unsealed, CI seals a copy in `dist\`);
  - how CI checks the sealed copy (the ignored test and
    `PHOTOBOOTH_SEALED_EXE`);
  - the Windows-only type-check recipe now includes the repair's
    Windows-only file.

## Architecture

| File | Change |
|---|---|
| `src/program.rs` (new) | The seal: reading and checking it; the file names and which one is running; each file's state; making the backup and the reinstall (file operations); the panel's messages and actions from the two states (pure); the version text |
| `src/repair.rs` (new) | The repair's command line (pure); starting it as administrator and waiting for it (Windows only) |
| `src/ui/maintenance.rs` (new) | The panel: layout, buttons, states, and the jobs it starts |
| `src/ui/event_screen.rs` | "Mantenimiento" in the start row; the notes about the backup and a damaged program |
| `src/ui/mod.rs` | The startup job; new `Report` variants; minimizing and restoring the window; Esc closing the panel |
| `src/main.rs` | The program file and its version in the log at startup |
| `Cargo.toml` | `sha2` (default features off); the `windows-sys` features `Win32_System_Registry` (`ShellExecuteExW` and `SHELLEXECUTEINFOW` need it) and `Win32_System_Threading` (waiting on the process), plus `Win32_System_Com` if COM is initialized |
| `.github/workflows/ci.yml` | Seal a copy in `dist\`, check it with the ignored test, upload it |
| `README.md`, `CLAUDE.md` | Decision 7 |

**Dependency added:** `sha2`. Its reason is in
[Approaches considered](#approaches-considered).

## Error handling

| Situation | What the staff see |
|---|---|
| The program's own file cannot be read | "No se pudo revisar el programa: <motivo>." |
| The backup cannot be made (folder not writable, disk full) | "El programa está bien, pero no se pudo hacer el respaldo: <motivo>." The old backup is kept |
| A reinstall step fails | "No se pudo reinstalar el programa: <motivo>. Todo quedó como estaba." |
| The reinstalled program does not start | "El programa quedó reinstalado, pero no se pudo abrir: cierra este programa y abre photobooth.exe con doble clic." |
| Windows' permission is refused | "Windows no dio permiso, así que la reparación no empezó." |
| The repair cannot start | "No se pudo empezar la reparación: <motivo>." |
| A leftover file cannot be deleted | Nothing on screen; it is logged and tried again at the next start |

The `<motivo>` is the system's error message, which Windows gives in its own
language, as for the other messages the app shows. Every step is logged in
English.

## Testing

Pure, unit-tested on every system, each starting with a failing test:

- **The seal:**
  - a sealed buffer is intact, and its version is read;
  - one changed byte anywhere in the program part counts as damaged, and so
    does one changed byte in the version;
  - no marker, or a file shorter than 80 bytes, is not sealed;
  - a test seals bytes exactly as the CI script does (version padded to 32,
    hash over the program and the version, marker), so the two cannot drift.
- **The version text:** "2026-12-05 5ad7492" gives "Versión del 5 de
  diciembre de 2026 (5ad7492)", and a text that does not parse is shown as
  it is.
- **Names and roles:**
  - `photobooth.exe` and `photobooth (1).exe` run as the main program;
  - `photobooth-respaldo.exe` runs as the backup, with `photobooth.exe` as
    the main program.
- **Same build:** equal last 80 bytes; a missing or unsealed file is never
  the same build.
- **The startup decision:** nothing for an unsealed program or the same
  build; a backup only from an intact program; a damaged program gives the
  note and no backup; running as the backup gives its note.
- **The results:** every row of both tables in decision 5, with the
  reinstall offered exactly where the tables say.
- **File operations,** in temporary folders:
  - making the backup leaves the old backup untouched when the copy fails
    its check;
  - the reinstall puts the good file in place and moves the old one to
    `photobooth-viejo.exe`;
  - a failure at each step leaves both files as they were;
  - leftovers are deleted.
- **The repair's command line:** DISM before SFC, joined with ` & ` and never
  `&&`, `/k` first, the final "Listo" line, and no `< > | ^ ( )` in the
  texts.
- **The panel's layout:** it fits 1280 × 720 and scales on 16:9 and 4:3,
  the buttons are at least 64 points tall, and the parts do not overlap.

**What CI checks:**

- The sealed `photobooth.exe` passes the program's own check (the ignored
  test `program::tests::ci_sealed_exe_is_intact`) before it is uploaded.
  This checks the CI script and the program's check against each other.
- The Windows-only repair code is compiled and linted there, but it cannot
  be run there.

**Under Xvfb:** with `--test-pattern`, the panel opens from "Mantenimiento"
by tap and by keyboard, the check says that a local build cannot be checked,
and the panel closes with "Cerrar", a tap outside and Esc. The nine Tabs to
"Comenzar evento" still work.

## To check on the real booth

1. **"Reparar Windows":**
   - Windows' permission prompt appears in front of the program;
   - after "Sí", the "Reparar Windows" window shows in front, runs DISM
     and then SFC with their progress, and ends with "Listo";
   - when that window is closed, the program comes back to the front;
   - after "No", the program comes back with its message.
2. **Minimizing and restoring** work while the program is fullscreen.
3. **The backup:**
   - `photobooth-respaldo.exe` appears next to `photobooth.exe` after the
     first start;
   - Windows Defender does not block the backup or the reinstall.
4. **Opening the backup:** a double click on `photobooth-respaldo.exe` opens
   the booth with the same photos and templates. SmartScreen may ask once:
   "Más información", then "Ejecutar de todas formas".
5. **Reinstalling:**
   - rename `photobooth.exe` (to simulate a missing program);
   - open `photobooth-respaldo.exe`, then "Mantenimiento", "Revisar el
     programa" and "Reinstalar el programa";
   - `photobooth.exe` comes back and opens.
6. **Reinstalling a damaged program:**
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
     «Mantenimiento» para revisarlo." shows on the event screen;
     "Mantenimiento", "Revisar el programa" shows "El programa está
     dañado. El respaldo está bien: toca «Reinstalar el programa»." with
     the gold "Reinstalar el programa" (the version line shows a wrong year:
     the damaged byte is the first digit of the date); tapping it closes
     the program and opens the good copy;
   - `photobooth.exe` is then the same as the backup (`fc /b photobooth.exe
     photobooth-respaldo.exe` says no differences), and
     `photobooth-viejo.exe` is gone within a minute.
7. **The version** in the panel matches the date the program was built
   (the date of the GitHub Actions run the download comes from).

## Left to the builder

- The panel's exact look within decision 1 (there is no mockup).
- Internal names, and how `program.rs`, `repair.rs` and the panel divide the
  work.
- Whether the hash streams the file or reads it whole.
- Whether to initialize COM on the thread that calls `ShellExecuteExW`, as
  Microsoft advises for the shell.
- How the about-a-minute retry for leftovers is spread out.
