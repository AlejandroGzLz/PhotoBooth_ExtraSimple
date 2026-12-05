# Maintenance on the Event Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A "Mantenimiento" panel on the event screen: "Revisar el programa" checks `photobooth.exe` and its automatic backup `photobooth-respaldo.exe` against the SHA-256 seal that CI appends, "Reinstalar el programa" puts the good copy back and restarts, and on Windows "Reparar Windows" runs DISM /RestoreHealth and then SFC /scannow as administrator.

**Architecture:** `src/program.rs` holds the seal, the two files' names and states, the backup, the leftovers, the check's messages and the reinstall: pure functions, plus file operations tested in temporary folders. `src/repair.rs` builds the repair's command line (pure) and runs it with `ShellExecuteExW` (Windows only). `src/ui/maintenance.rs` holds the panel's state and layout (pure, tested) and draws it in an `egui::Modal`; `ui/mod.rs` runs every check, copy and wait in the background. CI seals a copy of the release build in `dist\` and checks it with the program's own code before uploading it.

**Tech Stack:** Rust 2024, eframe/egui 0.38 (glow), sha2 0.11 (new), chrono, windows-sys 0.61 (Windows only), tempfile (tests); PowerShell 7 in CI; Python 3, Xvfb and xdotool for local checks.

**Spec:** `docs/superpowers/specs/2026-12-05-maintenance-design.md` (builds on `docs/superpowers/specs/2026-12-04-event-setup-design.md`). Read it before each task: it holds the reasons and every Spanish text; this plan holds the names, values and tests.

## Global Constraints

- The booth runs Windows 10 or 11. The program still builds, lints and passes its tests on Ubuntu, Windows and macOS (CI). The check, the backup and the reinstall work on every system; "Reparar Windows" shows and runs only on Windows.
- Rust 2024, `rust-version = "1.95"`, eframe 0.38 with `eframe::Renderer::Glow`.
- Dependencies: one new crate, `sha2 = { version = "0.11.3", default-features = false }`. The `windows-sys` features gain `"Win32_System_Com"`, `"Win32_System_Registry"` and `"Win32_System_Threading"`. `diff <(git show c1d62dc:Cargo.lock | grep -A1 '^name = ') <(grep -A1 '^name = ' Cargo.lock)` shows only seven added packages: sha2 0.11.3, digest 0.11.3, block-buffer 0.12.1, crypto-common 0.2.2, hybrid-array 0.4.15, typenum 1.20.1 and cpufeatures 0.3.1.
- The seal, exact and shared with CI: the last 80 bytes of a sealed file are the version (32 bytes, ASCII, padded on the right with spaces), the SHA-256 of every byte before the hash (32 bytes), and the marker `PhotoBooth seal1` (16 bytes). The version is the UTC build date `YYYY-MM-DD`, a space, and the first 7 hex digits of the commit (a pull request's head commit). Known answer: the program `MZ` sealed as `2026-12-05 5ad7492` has the hash `c9fcf6da441d9e638b4cb7a99f776a6e337e0ee46c28f88d6b164ede6651dce3`.
- Files, all in the running file's folder: the backup `photobooth-respaldo` + `std::env::consts::EXE_SUFFIX`; the main program seen from the backup `photobooth` + suffix; the old copy `photobooth-viejo` + suffix; temporary copies end in `.nuevo`. Nothing else is ever written, renamed or deleted: never `fotos`, `plantillas`, `photobooth.toml` or `ultimo-evento.toml`.
- A backup or reinstalled program is always a copy that passed the check before it is renamed into place. A failed step leaves the files as they were. The reinstall never deletes the only good copy.
- On-screen text is Spanish with "tú", copied exactly from the spec. Code, comments, logs, docs and commit messages are in English. Every outcome and failure is logged in English. A `<motivo>` is the error's own text (`io::Error`'s `Display`), as elsewhere in the app.
- Nothing slow runs on the UI thread. Hashing, copying, renaming and deleting go through `spawn_job`; the repair's wait runs on a thread that `on_exit` does not wait for. At most one program job (startup, check, reinstall, leftovers) runs at a time.
- The panel works by touch, by mouse and with the keyboard alone (Tab, Enter or Space, Esc). Its buttons are at least 64 points tall and its texts 20 points or larger.
- Dead code: an item that nothing reachable from `main` uses yet gets `#[allow(dead_code)] // used from Task N`, N being the task whose code in `main.rs` or `ui/` first reaches it, and Task N removes the marker. Roughly: Task 2 reaches the program file and its seal, Task 8 the check, its messages and the version text, Task 9 the startup, leftovers and reinstall, Task 10 the repair; panel items are reached by the task that draws or drives them (8, 9 or 10). Items used only by Windows code get `#[cfg_attr(not(windows), allow(dead_code))]` for good. At the end, `grep -rn 'allow(dead_code)' src | grep -v 'cfg_attr(not(windows)'` prints nothing.
- Before every commit: `cargo fmt --all`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- Tests never print, never open windows, never start a process and never ask Windows for anything. File tests work only inside `tempfile::tempdir()`.
- Windows-only code cannot be built for Windows in this container. After Tasks 6 and 10, type-check it: take the scratch crate from CLAUDE.md (Gotchas), add a copy of `src/repair.rs` declared as `mod repair;` and the three new features, and run `cargo check --target x86_64-pc-windows-msvc --all-targets`. Then push and wait for "Lint and test (windows-latest)" to pass before the next task.
- Branch `claude/nifty-newton-jyddwg`; push with `git push -u origin claude/nifty-newton-jyddwg`. Every commit message ends with the session's two attribution lines. PR #3 stays a draft: never mark it ready, never merge it.

## Review Focus

1. **A double tap on «Revisar el programa», «Reinstalar el programa» or «Empezar la reparación»** (or Enter pressed twice). Expected: one job or one repair; the second press does nothing. Pinned by `only_one_program_job_runs_at_a_time` and `the_repair_asks_first_and_reports_how_it_went` in Task 7.
2. **A program folder the staff cannot write to, or a full disk.** Expected: the check says the program is fine but the backup could not be made, with the reason, and the old backup stays as it was. Pinned by `a_backup_that_cannot_be_written_keeps_the_old_one` in Task 3 and `results_running_as_the_main_program` in Task 4.
3. **A download the browser saved as `photobooth (1).exe`.** Expected: it is the main program, its backup is `photobooth-respaldo.exe`, and a reinstall puts the good copy back under `photobooth (1).exe`. Pinned by `the_main_program_can_have_any_name` in Task 2 and `reinstall_keeps_the_running_files_name` in Task 5.
4. **Esc while the panel is open, or during a reinstall.** Expected: Esc closes the panel and does not count towards closing the program; during a reinstall the panel stays and nothing closes. Pinned by `close_is_refused_while_reinstalling` in Task 7 and the Esc check in Task 8's walk.
5. **The good copy changes between the check and the reinstall** (replaced, damaged or deleted). Expected: the reinstall checks it again and stops with nothing changed. Pinned by `reinstall_rechecks_the_good_file` in Task 5.

## Calls this plan makes

The spec leaves these to the builder.

- **The panel's look:** 1000 points wide and centered on the screen, with the question's colors and shadow (dim `rgba(12, 3, 6, 158)`, fill `#1D1316`, a 2-point gold border, corner 14, shadow offset 18, blur 50, black 166). Padding 32. The title "Mantenimiento" is 40 points; the version under it is 20 points in the note color. Each action is a row: its button (300 × 64) on the left, its text (608 wide, 20 points, at most 4 rows, then "…") 28 points to the right. Rows are 20 apart. The confirmation's two buttons go under the repair's text: "Empezar la reparación" (300 × 64) and "Cancelar" (200 × 64), 20 apart. "Cerrar" (200 × 64) is at the bottom right. Button text is 22 points.
- **Hashing** reads the whole file (`fs::read`, about 20 MB) in a background job. The startup compares only the last 80 bytes of the two files unless it must check.
- **Leftovers:** the startup job's try plus up to 11 more, 5 seconds apart (about a minute). Each is a program job, and waits while another one runs.
- **Tones:** each message line is good (the "Cámara lista" green `#5BBF7A`), a problem (the error red `#FF8A80`) or a note (`#CBBDA9`), as Task 4's tests pin.
- **Focus:** opening the panel closes the on-screen keyboard and calls `ctx.memory_mut(|m| m.stop_text_input())`, so the form's text field lets go of the keys; closing it does the same. Tab then reaches the panel's first button.
- **An unreadable program at startup** gives no note on the event screen, only a log line. The check says why when asked.
- **A rollback that fails** says where the old program is: "No se pudo reinstalar el programa: <motivo>. El programa anterior quedó como photobooth-viejo.exe." ("Todo quedó como estaba" would not be true then.)
- **After a reinstall that could not reopen the program,** the spec's message replaces the check's result and "Reinstalar el programa" goes away; the panel can be closed again.
- **A repair that ends, is refused or fails opens the panel** if it was closed, so its message shows.
- **COM:** the repair thread initializes COM (apartment-threaded) for `ShellExecuteExW`, as Microsoft advises for the shell, and uninitializes it before waiting for the repair. A `ShellExecuteExW` that succeeds without a process handle reads "No se pudo empezar la reparación: Windows no abrió la ventana."
- **CI's check step** also fails unless the test output says `1 passed; 0 failed`, so a renamed test cannot pass by running nothing.
- **The startup job starts in `PhotoboothApp::new()`,** just before the first frame.
- **`repair.rs` has its own UTF-16 helper,** so the Windows type-check needs no other module.
- **Local checks seal a release build with `seal.py`** (Task 2), which writes the same 80 bytes, so the backup and the reinstall can be walked through on Linux.

---

## File Structure

| File | Responsibility | Tasks |
|---|---|---|
| `Cargo.toml`, `Cargo.lock` | sha2; the new windows-sys features | 1, 6 |
| `src/event.rs` | `date_es`, the date without the weekday | 1 |
| `src/program.rs` (new) | The seal and version text; names and states; the backup, leftovers and startup; the check and its messages; the reinstall; starting the program | 1–5 |
| `src/repair.rs` (new) | The repair's command line; running it as administrator (Windows) | 6 |
| `src/ui/maintenance.rs` (new) | The panel: state, layout, drawing, actions | 7–10 |
| `src/ui/widgets.rs` | `GOLD` (moved here), `gold_button`, `outline_button_enabled` | 8 |
| `src/ui/event_screen.rs` | "Mantenimiento" in the start row; closing the keyboard; adding a note; shared tone colors | 8, 9 |
| `src/ui/booth_screen.rs` | `DIM` shared with the panel | 8 |
| `src/ui/mod.rs` | Panel and program fields, reports, jobs, keys while the panel is open, minimizing and restoring | 8–10 |
| `src/main.rs` | Modules; the program file and its version in the log | 1, 2, 6 |
| `.github/workflows/ci.yml`, `README.md`, `CLAUDE.md` | Sealing, checking and uploading in CI; docs | 11 |

---

### Task 1: The seal and the version text

**Files:**
- Create: `src/program.rs`
- Modify: `Cargo.toml`, `Cargo.lock`, `src/event.rs`, `src/main.rs` (`mod program;`)

**Interfaces:**
- Produces:
  - `event::date_es(day: NaiveDate) -> String`, e.g. "5 de diciembre de 2026". `long_date_es` becomes the weekday, a space and `date_es(day)`.
  - `program::SEAL_LEN: usize = 80` and `program::MARKER: &[u8; 16] = b"PhotoBooth seal1"`.
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Seal { pub version: String, pub hash: [u8; 32] }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum FileState { Intact { version: String }, Damaged, NotSealed, Missing, Unreadable(String) }`
  - `pub fn read_seal(bytes: &[u8]) -> Option<Seal>`: `None` unless the bytes are at least 80 long and end with `MARKER`. The version is the 32 bytes read lossily as UTF-8, trailing spaces removed.
  - `pub fn check_bytes(bytes: &[u8]) -> FileState`: `NotSealed`, `Damaged` or `Intact`.
  - `pub fn version_phrase(version: &str) -> String`: "del 5 de diciembre de 2026 (5ad7492)" for exactly `YYYY-MM-DD` (a real date), a space and 7 hex digits; any other text as it is.
  - `pub fn version_text(version: &str) -> String`: "Versión " + `version_phrase(version)`.

- [ ] **Step 1: Write the failing tests**

In `src/event.rs`'s tests:

```rust
#[test]
fn date_es_leaves_out_the_weekday() {
    assert_eq!(date_es(day(2026, 12, 5)), "5 de diciembre de 2026");
    assert_eq!(long_date_es(day(2026, 12, 5)), "sábado 5 de diciembre de 2026");
}
```

Declare `mod program;` in `src/main.rs` and give `src/program.rs` a test module. Tasks 2 to 5 add their tests to it and use its helpers.

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    const V1: &str = "2026-12-05 5ad7492";
    const V2: &str = "2026-12-06 1234567";

    /// `program` sealed as CI seals it: the version padded to 32 bytes, the
    /// SHA-256 of the program and the version, then the marker.
    fn sealed(program: &[u8], version: &str) -> Vec<u8> {
        let mut bytes = [program, format!("{version:<32}").as_bytes()].concat();
        let hash: [u8; 32] = Sha256::digest(&bytes).into();
        bytes.extend_from_slice(&hash);
        bytes.extend_from_slice(b"PhotoBooth seal1");
        bytes
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_test_seal_is_the_ci_seal() {
        let bytes = sealed(b"MZ", V1);
        assert_eq!(&bytes[2..34], b"2026-12-05 5ad7492              ");
        assert_eq!(
            hex(&bytes[34..66]),
            "c9fcf6da441d9e638b4cb7a99f776a6e337e0ee46c28f88d6b164ede6651dce3"
        );
        assert_eq!(&bytes[66..], MARKER);
    }

    #[test]
    fn a_sealed_file_is_intact_and_has_its_version() {
        let bytes = sealed(b"MZ program", V1);
        assert_eq!(check_bytes(&bytes), FileState::Intact { version: V1.into() });
        assert_eq!(read_seal(&bytes).map(|seal| seal.version), Some(V1.to_string()));
    }

    #[test]
    fn one_changed_byte_is_damage() {
        let good = sealed(b"MZ program", V1);
        // In the program (0..10), the version (10..42) and the hash (42..74).
        for at in [0, 9, 10, 27, 41, 50, 73] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            assert_eq!(check_bytes(&bad), FileState::Damaged, "byte {at}");
        }
    }

    #[test]
    fn without_the_marker_or_80_bytes_nothing_is_sealed() {
        assert_eq!(check_bytes(b""), FileState::NotSealed);
        assert_eq!(check_bytes(&[b' '; 79]), FileState::NotSealed);
        let mut bytes = sealed(b"MZ", V1);
        *bytes.last_mut().unwrap() = b'2';
        assert_eq!((check_bytes(&bytes), read_seal(&bytes)), (FileState::NotSealed, None));
    }

    #[test]
    fn the_version_reads_as_a_date_in_spanish() {
        assert_eq!(version_text(V1), "Versión del 5 de diciembre de 2026 (5ad7492)");
        assert_eq!(version_phrase("2027-01-31 abcdef0"), "del 31 de enero de 2027 (abcdef0)");
        for raw in ["2026-13-05 5ad7492", "2026-12-05", "2026-12-05 5ad749", "2026-12-05 5ad7492 x", "algo raro"] {
            assert_eq!(version_text(raw), format!("Versión {raw}"));
        }
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked date_es`
Expected: the build fails: `date_es`, `sha2` and the program's items do not exist.

- [ ] **Step 3: Implement**

- `cargo add sha2@0.11.3 --no-default-features`, then check the lockfile against the Global Constraints.
- `date_es` and `long_date_es` in `src/event.rs` (one month table).
- `read_seal`, `check_bytes`, `version_phrase` and `version_text` in `src/program.rs`. Hash with `Sha256::digest(&bytes[..len - 48])`. Parse the date with `NaiveDate::parse_from_str(date, "%Y-%m-%d")` and word it with `event::date_es`. Dead-code markers: `// used from Task 2` on `Seal`, `read_seal`, `SEAL_LEN` and `MARKER`; `// used from Task 8` on the rest.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass, the `long_date_es` tests included.

- [ ] **Step 5: Commit** — "Read and check the seal that CI appends to the program"

---

### Task 2: The two files, their states, and the CI check

**Files:**
- Modify: `src/program.rs`, `src/main.rs`

**Interfaces:**
- Consumes: Task 1's `read_seal`, `check_bytes`, `Seal`, `FileState`, `SEAL_LEN`, `MARKER`, `version_phrase`.
- Produces:
  - `pub const NEW_SUFFIX: &str = ".nuevo";`
  - `pub fn main_name() -> String`, `pub fn backup_name() -> String`, `pub fn old_name() -> String`: `photobooth`, `photobooth-respaldo`, `photobooth-viejo`, each + `EXE_SUFFIX`.
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct ProgramFiles { pub running: PathBuf, pub as_backup: bool, pub main: PathBuf, pub backup: PathBuf }`, with:
    - `pub fn for_exe(exe: &Path) -> ProgramFiles`: running as the backup when the file name equals `backup_name()` ignoring ASCII case (then `main` is `main_name()` beside it); otherwise `main` is `exe` and `backup` is `backup_name()` beside it.
    - `pub fn current() -> Result<ProgramFiles, String>` (from `std::env::current_exe()`).
    - `pub fn old(&self) -> PathBuf` (`old_name()` beside `running`).
  - `pub fn new_path(target: &Path) -> PathBuf`: the target's file name + `NEW_SUFFIX`, in its folder.
  - `pub fn check_file(path: &Path) -> FileState`: reads the whole file; `NotFound` gives `Missing`, any other error `Unreadable(e.to_string())`.
  - `pub fn seal_of_file(path: &Path) -> Result<Option<Seal>, String>`: reads only the last 80 bytes; a file shorter than 80 bytes gives `Ok(None)`.
  - `pub fn same_build(a: &Path, b: &Path) -> bool`: both files sealed and their last 80 bytes equal.
  - The ignored test `program::tests::ci_sealed_exe_is_intact`, which CI runs (Task 11).

- [ ] **Step 1: Write the failing tests** (in `program::tests`; add `use std::env::consts::EXE_SUFFIX;` and `use std::fs;`)

```rust
#[test]
fn the_main_program_can_have_any_name() {
    for name in [main_name(), format!("photobooth (1){EXE_SUFFIX}")] {
        let exe = Path::new("booth").join(name);
        let files = ProgramFiles::for_exe(&exe);
        assert!(!files.as_backup);
        assert_eq!((&files.running, &files.main), (&exe, &exe));
        assert_eq!(files.backup, Path::new("booth").join(backup_name()));
        assert_eq!(files.old(), Path::new("booth").join(old_name()));
    }
}

#[test]
fn the_backup_knows_where_the_main_program_is() {
    for name in [backup_name(), backup_name().to_uppercase()] {
        let exe = Path::new("booth").join(name);
        let files = ProgramFiles::for_exe(&exe);
        assert!(files.as_backup);
        assert_eq!((&files.main, &files.backup), (&Path::new("booth").join(main_name()), &exe));
    }
    assert_eq!(
        new_path(&Path::new("booth").join("photobooth-respaldo.exe")),
        Path::new("booth").join("photobooth-respaldo.exe.nuevo")
    );
}

#[test]
fn a_file_on_disk_has_a_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p");
    assert_eq!(check_file(&path), FileState::Missing);
    fs::write(&path, sealed(b"MZ", V1)).unwrap();
    assert_eq!(check_file(&path), FileState::Intact { version: V1.into() });
    assert!(matches!(check_file(dir.path()), FileState::Unreadable(_)));
}

#[test]
fn same_build_compares_the_seals() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    let a = file("a", &sealed(b"MZ one", V1));
    let b = file("b", &sealed(b"MZ one", V1));
    let c = file("c", &sealed(b"MZ two", V2));
    let plain = file("plain", &[b'x'; 100]);
    assert!(same_build(&a, &b));
    assert!(!same_build(&a, &c));
    assert!(!same_build(&a, &dir.path().join("missing")));
    assert!(!same_build(&plain, &plain));
    assert_eq!(seal_of_file(&a).unwrap().map(|seal| seal.version), Some(V1.to_string()));
    assert_eq!(seal_of_file(&plain), Ok(None));
    assert_eq!(seal_of_file(&file("short", b"MZ")), Ok(None));
}

#[test]
#[ignore = "CI runs it on the sealed photobooth.exe"]
fn ci_sealed_exe_is_intact() {
    let path = std::env::var_os("PHOTOBOOTH_SEALED_EXE")
        .expect("PHOTOBOOTH_SEALED_EXE must name the sealed photobooth.exe");
    let path = Path::new(&path);
    let state = check_file(path);
    let FileState::Intact { version } = &state else {
        panic!("{} is not sealed and intact: {state:?}", path.display());
    };
    assert!(version_phrase(version).starts_with("del "), "the version is not a date: {version}");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked program::`
Expected: the build fails on the missing names.

- [ ] **Step 3: Implement** the items above, then the log line in `main.rs`, after "Photos are saved in": `info` naming the running file, " (the backup)" when it runs as the backup, and its version from `seal_of_file`; or that it is not sealed, so it cannot be checked; `warn` when it cannot be found or read.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass; one test ignored.

- [ ] **Step 5: Check the ignored test against a seal made like CI's**

Write this `seal.py` in a scratch folder outside the repository. Tasks 9 and 11 use it too.

```python
# Seals FILE the way CI does. Usage: python3 -I seal.py FILE VERSION
import hashlib, sys
path, version = sys.argv[1], sys.argv[2]
data = open(path, 'rb').read() + version.ljust(32).encode('ascii')
open(path, 'wb').write(data + hashlib.sha256(data).digest() + b'PhotoBooth seal1')
```

Run: `cargo build --locked`, copy `target/debug/photobooth` into the scratch folder, `python3 -I seal.py <copy> "2026-12-05 5ad7492"`, then `PHOTOBOOTH_SEALED_EXE=<copy> cargo test --locked -- --ignored --exact program::tests::ci_sealed_exe_is_intact`.
Expected: `1 passed; 0 failed`. It fails, with its message, without the variable, and on a copy with one byte changed.

- [ ] **Step 6: Commit** — "Find the program and its backup, and check files on disk"

---

### Task 3: The backup at startup, and leftovers

**Files:**
- Modify: `src/program.rs`

**Interfaces:**
- Consumes: Task 2's `ProgramFiles`, `check_file`, `seal_of_file`, `same_build`, `new_path`, `old_name`.
- Produces:
  - `pub const DAMAGED_NOTE: &str = "El programa está dañado. Toca «Mantenimiento» para revisarlo.";`
  - `pub const BACKUP_NOTE: &str = "Estás usando el respaldo del programa. Toca «Mantenimiento» para revisar el programa principal.";`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Startup { pub note: Option<&'static str>, pub backup: Option<Result<(), String>>, pub leftovers: bool }`: the note for the event screen, the backup if one was tried, and whether a leftover file is still there.
  - `pub fn startup(files: &ProgramFiles) -> Startup`: deletes the leftovers first. Running as the backup, it gives `BACKUP_NOTE`. Running as the main program, it does nothing more when the program is not sealed, unreadable or the same build as the backup; otherwise it checks the program fully: intact makes the backup, damaged gives `DAMAGED_NOTE`.
  - `pub fn make_backup(files: &ProgramFiles) -> Result<(), String>`: `copy_checked(&files.running, &files.backup)`.
  - `fn copy_checked(from: &Path, to: &Path) -> Result<(), String>` (private; Task 5 uses it): copies to `new_path(to)`, checks that the copy is intact (else the reason is "la copia salió dañada"), and renames it over `to`. After any failure it deletes `new_path(to)` and leaves `to` alone.
  - `pub fn delete_leftovers(files: &ProgramFiles) -> bool`: deletes `files.old()`, `new_path(&files.main)` and `new_path(&files.backup)` when they exist, never `files.running`; `true` when one of them is still there. Logs each deletion and failure.

- [ ] **Step 1: Write the failing tests**

```rust
/// A folder holding the running program `name` with `bytes`.
fn booth(dir: &Path, name: &str, bytes: &[u8]) -> ProgramFiles {
    let exe = dir.join(name);
    fs::write(&exe, bytes).unwrap();
    ProgramFiles::for_exe(&exe)
}

/// Sealed, then one byte of the program changed: the seal stays the same.
fn damaged(program: &[u8], version: &str) -> Vec<u8> {
    let mut bytes = sealed(program, version);
    bytes[0] ^= 1;
    bytes
}

#[test]
fn startup_leaves_an_unsealed_program_alone() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), b"MZ a local build");
    assert_eq!(startup(&files), Startup { note: None, backup: None, leftovers: false });
    assert!(!files.backup.exists());
}

#[test]
fn startup_compares_only_the_seals_of_the_same_build() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
    fs::write(&files.backup, damaged(b"MZ", V1)).unwrap();
    assert_eq!(startup(&files), Startup { note: None, backup: None, leftovers: false });
    assert_eq!(fs::read(&files.backup).unwrap(), damaged(b"MZ", V1));
}

#[test]
fn startup_backs_up_an_intact_program() {
    for old_backup in [None, Some(sealed(b"MZ old", V2))] {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
        if let Some(bytes) = &old_backup {
            fs::write(&files.backup, bytes).unwrap();
        }
        assert_eq!(startup(&files), Startup { note: None, backup: Some(Ok(())), leftovers: false });
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
        assert!(!new_path(&files.backup).exists());
    }
}

#[test]
fn a_damaged_program_gets_the_note_and_no_backup() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V2));
    fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
    assert_eq!(startup(&files), Startup { note: Some(DAMAGED_NOTE), backup: None, leftovers: false });
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
}

#[test]
fn running_as_the_backup_gives_its_note() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
    assert_eq!(startup(&files), Startup { note: Some(BACKUP_NOTE), backup: None, leftovers: false });
    assert!(!files.main.exists());
}

#[test]
fn a_backup_that_cannot_be_written_keeps_the_old_one() {
    // A folder in the copy's way stands for a folder the staff cannot write to.
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
    fs::create_dir(new_path(&files.backup)).unwrap();
    assert!(matches!(startup(&files).backup, Some(Err(_))));
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
}

#[test]
fn a_copy_that_fails_its_check_is_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
    assert_eq!(make_backup(&files), Err("la copia salió dañada".to_string()));
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
    assert!(!new_path(&files.backup).exists());
}

#[test]
fn leftovers_are_deleted_but_never_the_running_file() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
    let leftovers = [files.old(), new_path(&files.main), new_path(&files.backup)];
    for path in &leftovers {
        fs::write(path, b"x").unwrap();
    }
    assert!(!delete_leftovers(&files));
    assert!(leftovers.iter().all(|path| !path.exists()) && files.running.exists());
    // Someone opened photobooth-viejo itself: it stays.
    let files = booth(dir.path(), &old_name(), b"MZ");
    assert!(!delete_leftovers(&files));
    assert!(files.running.exists());
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked program::`
Expected: the build fails on `startup`, `Startup`, `make_backup` and the rest.

- [ ] **Step 3: Implement** the items above, logging each step in English ("Made the backup …", "Could not make the backup: …", "Deleted …", "Could not delete …").

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass.

- [ ] **Step 5: Commit** — "Keep a checked backup of the program and clean up after copies"

---

### Task 4: «Revisar el programa»: the check and its messages

**Files:**
- Modify: `src/program.rs`

**Interfaces:**
- Consumes: `ProgramFiles`, `check_file`, `same_build`, `make_backup`, `FileState`, `version_phrase`.
- Produces:
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Checked { pub running: FileState, pub other: FileState, pub same_build: bool, pub backup_made: Option<Result<(), String>> }`. `other` is the backup when running as the main program and the main program when running as the backup, as found before any backup was made.
  - `pub fn check_program(files: &ProgramFiles) -> Checked`: checks both files fully. A missing running file becomes `Unreadable("no se encontró el archivo del programa")`. As the main program, an intact program makes the backup unless the backup is intact and the same build.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Tone { Good, Problem, Note }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct CheckMessage { pub lines: Vec<(String, Tone)>, pub offer_reinstall: bool }`
  - `pub fn check_message(checked: &Checked, as_backup: bool, windows: bool) -> CheckMessage`: the two tables of the spec's decision 5, with the tones the tests give. A `Missing` running file reads like the unreadable row, with "no se encontró el archivo del programa".

- [ ] **Step 1: Write the failing tests**

```rust
fn intact(version: &str) -> FileState {
    FileState::Intact { version: version.into() }
}

fn checked(running: FileState, other: FileState, same_build: bool, backup_made: Option<Result<(), String>>) -> Checked {
    Checked { running, other, same_build, backup_made }
}

fn lines(lines: &[(&str, Tone)]) -> Vec<(String, Tone)> {
    lines.iter().map(|(text, tone)| (text.to_string(), *tone)).collect()
}

#[test]
fn results_running_as_the_main_program() {
    use FileState::{Damaged, Missing, NotSealed, Unreadable};
    use Tone::{Good, Note, Problem};
    const REPLACED: &str = "El programa está bien. El respaldo estaba dañado, así que hice uno nuevo.";
    const USE_BACKUP: &str = "El programa está dañado. El respaldo está bien: toca «Reinstalar el programa».";
    const DOWNLOAD: &str = "El programa está dañado y no hay un respaldo bueno. Hay que descargar el programa otra vez.";
    let made = || Some(Ok(()));
    let rows = [
        (checked(intact(V1), intact(V1), true, None), lines(&[("El programa está bien. El respaldo también.", Good)]), false),
        (checked(intact(V1), Missing, false, made()), lines(&[("El programa está bien. No había respaldo, así que hice uno.", Good)]), false),
        (checked(intact(V1), Damaged, false, made()), lines(&[(REPLACED, Good)]), false),
        (checked(intact(V1), NotSealed, false, made()), lines(&[(REPLACED, Good)]), false),
        (checked(intact(V1), Unreadable("x".into()), false, made()), lines(&[(REPLACED, Good)]), false),
        (checked(intact(V1), intact(V2), false, made()), lines(&[("El programa está bien. El respaldo era de otra versión, así que lo actualicé.", Good)]), false),
        (checked(intact(V1), Missing, false, Some(Err("disco lleno".into()))), lines(&[("El programa está bien, pero no se pudo hacer el respaldo: disco lleno.", Problem)]), false),
        (checked(Damaged, intact(V1), true, None), lines(&[(USE_BACKUP, Problem)]), true),
        (checked(Damaged, intact(V2), false, None), lines(&[(USE_BACKUP, Problem), ("El respaldo es la versión del 6 de diciembre de 2026 (1234567).", Note)]), true),
        (checked(Damaged, Missing, false, None), lines(&[(DOWNLOAD, Problem)]), false),
        (checked(Damaged, Damaged, false, None), lines(&[(DOWNLOAD, Problem)]), false),
        (checked(NotSealed, intact(V1), false, None), lines(&[("Este programa no se puede revisar porque no es una copia descargada de GitHub. Si falla, toca «Reinstalar el programa» para poner el respaldo.", Note), ("El respaldo es la versión del 5 de diciembre de 2026 (5ad7492).", Note)]), true),
        (checked(NotSealed, Missing, false, None), lines(&[("Este programa no se puede revisar porque no es una copia descargada de GitHub.", Note)]), false),
        (checked(Unreadable("acceso denegado".into()), intact(V1), false, None), lines(&[("No se pudo revisar el programa: acceso denegado.", Problem)]), false),
    ];
    for (input, expected, offer) in rows {
        let message = check_message(&input, false, true);
        assert_eq!((message.lines, message.offer_reinstall), (expected, offer), "{input:?}");
    }
}

#[test]
fn results_running_as_the_backup() {
    use FileState::{Damaged, Missing, NotSealed, Unreadable};
    use Tone::{Good, Note, Problem};
    const FINE: &str = "Estás usando el respaldo. El programa principal está bien.";
    const BROKEN: &str = "Estás usando el respaldo. El programa principal está dañado: toca «Reinstalar el programa».";
    let rows = [
        (checked(intact(V1), intact(V1), true, None), true, lines(&[(FINE, Good), ("Si no abre, prueba «Reparar Windows».", Note)]), false),
        (checked(intact(V1), intact(V1), true, None), false, lines(&[(FINE, Good)]), false),
        (checked(intact(V1), intact(V2), false, None), true, lines(&[("Estás usando el respaldo. El programa principal está bien, pero es otra versión: la del 6 de diciembre de 2026 (1234567). Si no abre, toca «Reinstalar el programa» para poner la versión de este respaldo en su lugar.", Note)]), true),
        (checked(intact(V1), Damaged, false, None), true, lines(&[(BROKEN, Problem)]), true),
        (checked(intact(V1), Unreadable("x".into()), false, None), true, lines(&[(BROKEN, Problem)]), true),
        (checked(intact(V1), Missing, false, None), true, lines(&[("Estás usando el respaldo. El programa principal no está: toca «Reinstalar el programa».", Problem)]), true),
        (checked(intact(V1), NotSealed, false, None), true, lines(&[("Estás usando el respaldo. El programa principal no se puede revisar: toca «Reinstalar el programa» para cambiarlo por el respaldo.", Note)]), true),
        (checked(Damaged, intact(V1), false, None), true, lines(&[("El respaldo que estás usando está dañado. Ciérralo y abre photobooth.exe.", Problem)]), false),
        (checked(Damaged, Missing, false, None), true, lines(&[("El respaldo y el programa principal están dañados. Hay que descargar el programa otra vez.", Problem)]), false),
        (checked(NotSealed, intact(V1), false, None), true, lines(&[("Este programa no se puede revisar porque no es una copia descargada de GitHub.", Note)]), false),
        (checked(Unreadable("acceso denegado".into()), Missing, false, None), true, lines(&[("No se pudo revisar el programa: acceso denegado.", Problem)]), false),
    ];
    for (input, windows, expected, offer) in rows {
        let message = check_message(&input, true, windows);
        assert_eq!((message.lines, message.offer_reinstall), (expected, offer), "{input:?}");
    }
}

#[test]
fn checking_the_main_program_makes_a_missing_backup_once() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
    assert_eq!(check_program(&files), checked(intact(V1), FileState::Missing, false, Some(Ok(()))));
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
    assert_eq!(check_program(&files), checked(intact(V1), intact(V1), true, None));
}

#[test]
fn checking_a_damaged_program_makes_no_backup() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
    assert_eq!(check_program(&files), checked(FileState::Damaged, intact(V2), false, None));
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
}

#[test]
fn checking_from_the_backup_makes_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
    assert_eq!(check_program(&files), checked(intact(V1), FileState::Missing, false, None));
    assert!(!files.main.exists());
}

#[test]
fn a_missing_program_file_cannot_be_checked() {
    let dir = tempfile::tempdir().unwrap();
    let files = ProgramFiles::for_exe(&dir.path().join(main_name()));
    let running = check_program(&files).running;
    assert_eq!(running, FileState::Unreadable("no se encontró el archivo del programa".into()));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked program::`
Expected: the build fails on `Checked`, `Tone`, `check_message` and `check_program`.

- [ ] **Step 3: Implement** `check_program` and `check_message`. The second line of the main table ("El respaldo es la versión …") comes whenever the reinstall is offered and the two files are not the same build.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass.

- [ ] **Step 5: Commit** — "Check the program and its backup, and say what to do"

---

### Task 5: «Reinstalar el programa»

**Files:**
- Modify: `src/program.rs`

**Interfaces:**
- Consumes: `ProgramFiles`, `check_file`, `copy_checked`, `new_path`, `old_name`.
- Produces:
  - `pub fn reinstall(files: &ProgramFiles) -> Result<PathBuf, String>`: steps 1 to 5 of the spec's decision 5. The good file is `files.running` as the backup, else `files.backup`; the target is `files.main` as the backup, else `files.running`. `Ok` is the target; `Err` is the whole message to show.
  - `pub fn reinstall_failed(reason: &str, restored: bool) -> String`: "No se pudo reinstalar el programa: {reason}. Todo quedó como estaba." or, when the old program could not be put back, "No se pudo reinstalar el programa: {reason}. El programa anterior quedó como {old_name()}."
  - `pub fn start_program(path: &Path) -> Result<(), String>`: starts `path` with `std::env::args_os().skip(1)` in the current working folder and does not wait. Not tested: it starts a process.
  - The reasons, `{name}` being the good file's name: "{name} está dañado", "no se encontró {name}", "{name} no se puede revisar", or its unreadable text; "no se pudo borrar {old_name()}: {e}"; a failed rename or copy gives `e.to_string()`; a copy that fails its check gives "la copia salió dañada".

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn reinstall_puts_the_backup_in_place_of_a_damaged_program() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
    assert_eq!(reinstall(&files), Ok(files.running.clone()));
    assert_eq!(fs::read(&files.running).unwrap(), sealed(b"MZ", V1));
    assert_eq!(fs::read(files.old()).unwrap(), damaged(b"MZ", V1));
    assert!(!new_path(&files.running).exists());
}

#[test]
fn reinstall_keeps_the_running_files_name() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &format!("photobooth (1){EXE_SUFFIX}"), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
    assert_eq!(reinstall(&files), Ok(files.running.clone()));
    assert_eq!(fs::read(&files.running).unwrap(), sealed(b"MZ", V1));
    assert!(!dir.path().join(main_name()).exists());
}

#[test]
fn the_backup_brings_back_a_missing_main_program() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
    assert_eq!(reinstall(&files), Ok(files.main.clone()));
    assert_eq!(fs::read(&files.main).unwrap(), sealed(b"MZ", V1));
    assert!(!files.old().exists());
}

#[test]
fn reinstall_rechecks_the_good_file() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, damaged(b"MZ", V2)).unwrap();
    let damaged_backup = format!("No se pudo reinstalar el programa: {} está dañado. Todo quedó como estaba.", backup_name());
    assert_eq!(reinstall(&files), Err(damaged_backup));
    fs::remove_file(&files.backup).unwrap();
    let missing_backup = format!("No se pudo reinstalar el programa: no se encontró {}. Todo quedó como estaba.", backup_name());
    assert_eq!(reinstall(&files), Err(missing_backup));
    assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
    assert!(!files.old().exists());
}

#[test]
fn reinstall_stops_when_the_old_copy_cannot_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
    fs::create_dir(files.old()).unwrap();
    let message = reinstall(&files).unwrap_err();
    let start = format!("No se pudo reinstalar el programa: no se pudo borrar {}: ", old_name());
    assert!(message.starts_with(&start) && message.ends_with(". Todo quedó como estaba."), "{message}");
    assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
}

#[test]
fn a_failed_copy_puts_the_old_program_back() {
    let dir = tempfile::tempdir().unwrap();
    let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
    fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
    fs::create_dir(new_path(&files.running)).unwrap();
    assert!(reinstall(&files).unwrap_err().ends_with(". Todo quedó como estaba."));
    assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
    assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
    assert!(!files.old().exists());
}

#[test]
fn a_failed_reinstall_says_where_the_old_program_is() {
    assert_eq!(reinstall_failed("disco lleno", true), "No se pudo reinstalar el programa: disco lleno. Todo quedó como estaba.");
    assert_eq!(
        reinstall_failed("disco lleno", false),
        format!("No se pudo reinstalar el programa: disco lleno. El programa anterior quedó como {}.", old_name())
    );
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked program::`
Expected: the build fails on `reinstall` and `reinstall_failed`.

- [ ] **Step 3: Implement** `reinstall`, `reinstall_failed` and `start_program`, logging each step in English.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass.

- [ ] **Step 5: Commit** — "Reinstall the program from its good copy"

---

### Task 6: The Windows repair

**Files:**
- Create: `src/repair.rs`
- Modify: `Cargo.toml` (the three `windows-sys` features), `src/main.rs` (`mod repair;`)

**Interfaces:**
- Produces:
  - `pub fn repair_parameters() -> String`: exactly the spec's `/k "…"` line (decision 6).
  - `pub fn cmd_path(system_root: Option<&OsStr>) -> PathBuf`: `system_root` joined with `System32` and `cmd.exe`, or `cmd.exe` alone.
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum RepairError { Refused, Failed(String) }`
  - `pub fn run_repair(started: impl FnOnce()) -> Result<(), RepairError>`: blocks until the repair window closes, and calls `started` once Windows has started it.
    - On Windows: `CoInitializeEx(null, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)`. Then `ShellExecuteExW` with `cbSize`, `fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC`, `lpVerb: "runas"`, `lpFile: cmd_path(env::var_os("SystemRoot"))`, `lpParameters: repair_parameters()`, `nShow: SW_SHOWNORMAL` and no window. Then `CoUninitialize()` if the initialization succeeded.
    - If the call fails, `GetLastError()` decides: `ERROR_CANCELLED` (1223) is `Refused`; anything else is `Failed(io::Error::from_raw_os_error(code).to_string())`. A null `hProcess` is `Failed("Windows no abrió la ventana")`.
    - Otherwise: `started()`, `WaitForSingleObject(process, INFINITE)`, `CloseHandle(process)`.
    - Elsewhere: `Err(RepairError::Failed("solo funciona en Windows".into()))`.
  - `repair_parameters` and `cmd_path` get `#[cfg_attr(not(windows), allow(dead_code))]`; `RepairError` and `run_repair` get `// used from Task 10`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_repair_runs_dism_then_sfc_in_one_window() {
    let line = repair_parameters();
    assert_eq!(
        line,
        r#"/k "title Reparar Windows & echo Paso 1 de 2: DISM repara la imagen de Windows. Puede tardar mucho, no cierres esta ventana. & DISM /Online /Cleanup-Image /RestoreHealth & echo. & echo Paso 2 de 2: SFC revisa y repara los archivos de Windows. & sfc /scannow & echo. & echo Listo. Reinicia la computadora. Ya puedes cerrar esta ventana.""#
    );
    let inner = line.strip_prefix("/k \"").and_then(|rest| rest.strip_suffix('"')).unwrap();
    assert!(!inner.contains("&&"));
    assert!(inner.find("DISM /Online").unwrap() < inner.find("sfc /scannow").unwrap());
    assert!(inner.split(" & ").last().unwrap().starts_with("echo Listo."));
    assert!(inner.is_ascii() && !inner.contains(['<', '>', '|', '^', '(', ')', '"']));
}

#[test]
fn cmd_is_found_under_system_root() {
    let root = OsStr::new(r"C:\Windows");
    assert_eq!(cmd_path(Some(root)), Path::new(root).join("System32").join("cmd.exe"));
    assert_eq!(cmd_path(None), PathBuf::from("cmd.exe"));
}

#[cfg(not(windows))]
#[test]
fn the_repair_needs_windows() {
    let result = run_repair(|| panic!("nothing starts"));
    assert_eq!(result, Err(RepairError::Failed("solo funciona en Windows".into())));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked repair::`
Expected: the build fails on the missing names.

- [ ] **Step 3: Implement** `src/repair.rs` (with its own `wide(&OsStr) -> Vec<u16>` helper) and add the three features to `windows-sys` in `Cargo.toml`.

- [ ] **Step 4: Run the tests and the Windows type-check**

Run: `cargo test --locked`, then the scratch crate's `cargo check --target x86_64-pc-windows-msvc --all-targets` (Global Constraints).
Expected: all pass; the check reports no errors.

- [ ] **Step 5: Commit, push, wait** — "Build and run the Windows repair: DISM, then SFC". Push and wait for "Lint and test (windows-latest)" to pass.

---

### Task 7: The panel's state

**Files:**
- Create: `src/ui/maintenance.rs`
- Modify: `src/ui/mod.rs` (`mod maintenance;`)

**Interfaces:**
- Consumes: Task 4's `CheckMessage` and `Tone`.
- Produces, in `ui::maintenance`, with the spec's exact texts:
  - `CHECK_PROMPT` = "Revisa que el programa y su respaldo no estén dañados.", `CHECKING` = "Revisando…", `REINSTALL_TEXT` = "El programa se cerrará y se abrirá de nuevo. Las fotos, las plantillas y los ajustes no se tocan.", `REINSTALLING` = "Reinstalando…", `NOT_REOPENED` = "El programa quedó reinstalado, pero no se pudo abrir: cierra este programa y abre photobooth.exe con doble clic.", `REPAIR_TEXT` = "Repara los archivos dañados de Windows con DISM y SFC. Tarda de 30 a 90 minutos o más y necesita internet.", `REPAIR_CONFIRM` = "No uses la cabina mientras tanto y no apagues la computadora. Windows te pedirá permiso. Al terminar, reinicia la computadora.", `REPAIR_RUNNING` = "La reparación está corriendo en la ventana «Reparar Windows». No apagues la computadora.", `REPAIR_ENDED` = "Se cerró la ventana de la reparación. Si llegó a «Listo», reinicia la computadora.", `REPAIR_REFUSED` = "Windows no dio permiso, así que la reparación no empezó."; a failed start reads `format!("No se pudo empezar la reparación: {reason}.")`. All `pub const …: &str`.
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ProgramJob { Startup, Check, Reinstall, Leftovers }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub enum RepairEvent { Started, Ended, Refused, Failed(String) }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Button { pub enabled: bool, pub lines: Vec<(String, Tone)> }`: a button and the text beside it.
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct RepairView { pub button: Button, pub confirm: bool }`
  - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct PanelView { pub version: Option<String>, pub check: Button, pub reinstall: Option<Button>, pub repair: Option<RepairView>, pub can_close: bool }`
  - `pub struct MaintenancePanel` with:
    - `pub fn new(version: Option<String>) -> MaintenancePanel`: the version line as shown, `None` for an unsealed program.
    - `pub fn is_open(&self) -> bool`, `pub fn open(&mut self)`, and `pub fn close(&mut self) -> bool`, which refuses (`false`) while a reinstall runs.
    - `pub fn start(&mut self, job: ProgramJob) -> bool`: `false`, changing nothing, while another program job runs. Starting a check clears the last result and the reinstall offer.
    - `pub fn finished(&mut self, job: ProgramJob)`.
    - `pub fn checked(&mut self, message: CheckMessage)`.
    - `pub fn reinstall_failed(&mut self, message: String)`: the message replaces the reinstall's text, as a problem.
    - `pub fn not_reopened(&mut self)`: `NOT_REOPENED` replaces the check's result, as a problem, and the offer goes away.
    - `pub fn repair_pressed(&mut self)`, `pub fn repair_cancelled(&mut self)`.
    - `pub fn repair_confirmed(&mut self) -> bool`: `true` once per confirmation; the caller then starts the repair.
    - `pub fn repair_event(&mut self, event: RepairEvent)`: any event but `Started` also opens the panel.
    - `pub fn leftovers_tried(&mut self, left: bool, now: Instant)` and `pub fn leftover_try_due(&self, now: Instant) -> bool`: 12 tries in all, 5 s apart, never while a program job runs.
    - `pub fn view(&self, windows: bool) -> PanelView`: `repair` only when `windows`.

- [ ] **Step 1: Write the failing tests**

```rust
fn text(text: &str, tone: Tone) -> Vec<(String, Tone)> {
    vec![(text.to_string(), tone)]
}

fn offer() -> CheckMessage {
    CheckMessage { lines: text("El programa está dañado.", Tone::Problem), offer_reinstall: true }
}

#[test]
fn only_one_program_job_runs_at_a_time() {
    let mut panel = MaintenancePanel::new(None);
    assert!(panel.start(ProgramJob::Startup));
    assert!(!panel.start(ProgramJob::Check));
    assert_eq!(panel.view(false).check, Button { enabled: false, lines: text(CHECK_PROMPT, Tone::Note) });
    panel.finished(ProgramJob::Startup);
    assert!(panel.view(false).check.enabled);
    assert!(panel.start(ProgramJob::Check));
    assert!(!panel.start(ProgramJob::Check));
    assert_eq!(panel.view(false).check, Button { enabled: false, lines: text(CHECKING, Tone::Note) });
}

#[test]
fn a_check_shows_its_result_and_may_offer_the_reinstall() {
    let mut panel = MaintenancePanel::new(Some("Versión del 5 de diciembre de 2026 (5ad7492)".into()));
    panel.start(ProgramJob::Check);
    panel.checked(offer());
    panel.finished(ProgramJob::Check);
    let view = panel.view(false);
    assert_eq!(view.version.as_deref(), Some("Versión del 5 de diciembre de 2026 (5ad7492)"));
    assert_eq!(view.check, Button { enabled: true, lines: text("El programa está dañado.", Tone::Problem) });
    assert_eq!(view.reinstall, Some(Button { enabled: true, lines: text(REINSTALL_TEXT, Tone::Note) }));
    panel.start(ProgramJob::Check);
    assert_eq!(panel.view(false).reinstall, None);
}

#[test]
fn close_is_refused_while_reinstalling() {
    let mut panel = MaintenancePanel::new(None);
    panel.open();
    panel.start(ProgramJob::Check);
    panel.checked(offer());
    panel.finished(ProgramJob::Check);
    assert!(panel.start(ProgramJob::Reinstall));
    let view = panel.view(false);
    assert!(!view.can_close && !view.check.enabled);
    assert_eq!(view.reinstall, Some(Button { enabled: false, lines: text(REINSTALLING, Tone::Note) }));
    assert!(!panel.close() && panel.is_open());
    let failed = "No se pudo reinstalar el programa: x. Todo quedó como estaba.";
    panel.reinstall_failed(failed.into());
    panel.finished(ProgramJob::Reinstall);
    let view = panel.view(false);
    assert!(view.can_close);
    assert_eq!(view.reinstall, Some(Button { enabled: true, lines: text(failed, Tone::Problem) }));
    assert!(panel.close() && !panel.is_open());
}

#[test]
fn a_reinstalled_program_that_did_not_open_says_so() {
    let mut panel = MaintenancePanel::new(None);
    panel.start(ProgramJob::Check);
    panel.checked(offer());
    panel.finished(ProgramJob::Check);
    panel.start(ProgramJob::Reinstall);
    panel.not_reopened();
    panel.finished(ProgramJob::Reinstall);
    let view = panel.view(false);
    assert_eq!((view.check.lines, view.reinstall, view.can_close), (text(NOT_REOPENED, Tone::Problem), None, true));
}

#[test]
fn the_repair_asks_first_and_reports_how_it_went() {
    let mut panel = MaintenancePanel::new(None);
    assert_eq!(panel.view(false).repair, None);
    let repair = |panel: &MaintenancePanel| panel.view(true).repair.unwrap();
    assert_eq!(repair(&panel), RepairView { button: Button { enabled: true, lines: text(REPAIR_TEXT, Tone::Note) }, confirm: false });
    assert!(!panel.repair_confirmed());
    panel.repair_pressed();
    assert_eq!(repair(&panel), RepairView { button: Button { enabled: false, lines: text(REPAIR_CONFIRM, Tone::Note) }, confirm: true });
    panel.repair_cancelled();
    assert!(!repair(&panel).confirm && !panel.repair_confirmed());
    panel.repair_pressed();
    assert!(panel.repair_confirmed());
    assert!(!panel.repair_confirmed());
    assert!(!repair(&panel).button.enabled);
    panel.repair_event(RepairEvent::Started);
    assert_eq!(repair(&panel).button, Button { enabled: false, lines: text(REPAIR_RUNNING, Tone::Note) });
    panel.repair_event(RepairEvent::Ended);
    assert_eq!(repair(&panel).button, Button { enabled: true, lines: text(REPAIR_ENDED, Tone::Note) });
    assert!(panel.is_open());
    panel.repair_pressed();
    panel.repair_confirmed();
    panel.repair_event(RepairEvent::Refused);
    assert_eq!(repair(&panel).button.lines, text(REPAIR_REFUSED, Tone::Problem));
    panel.repair_pressed();
    panel.repair_confirmed();
    panel.repair_event(RepairEvent::Failed("Acceso denegado. (os error 5)".into()));
    let failed = "No se pudo empezar la reparación: Acceso denegado. (os error 5).";
    assert_eq!(repair(&panel).button.lines, text(failed, Tone::Problem));
}

#[test]
fn leftovers_are_tried_for_about_a_minute() {
    let mut panel = MaintenancePanel::new(None);
    let start = Instant::now();
    panel.leftovers_tried(true, start);
    assert!(!panel.leftover_try_due(start + Duration::from_millis(4900)));
    assert!(panel.start(ProgramJob::Check));
    assert!(!panel.leftover_try_due(start + Duration::from_secs(5)));
    panel.finished(ProgramJob::Check);
    let mut now = start;
    for _ in 2..=12 {
        now += Duration::from_secs(5);
        assert!(panel.leftover_try_due(now));
        assert!(panel.start(ProgramJob::Leftovers));
        panel.leftovers_tried(true, now);
        panel.finished(ProgramJob::Leftovers);
    }
    assert!(!panel.leftover_try_due(now + Duration::from_secs(60)));
    let mut done = MaintenancePanel::new(None);
    done.leftovers_tried(false, start);
    assert!(!done.leftover_try_due(start + Duration::from_secs(60)));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked maintenance::`
Expected: the build fails on the missing names.

- [ ] **Step 3: Implement** `MaintenancePanel` (dead-code markers per the Global Constraints).

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked`
Expected: all pass.

- [ ] **Step 5: Commit** — "The maintenance panel's state"

---

### Task 8: The panel on the event screen, with «Revisar el programa»

**Files:**
- Modify: `src/ui/maintenance.rs`, `src/ui/widgets.rs`, `src/ui/event_screen.rs`, `src/ui/booth_screen.rs`, `src/ui/mod.rs`

**Interfaces:**
- Consumes: Task 7's panel; Task 4's `check_program`, `check_message`, `CheckMessage`, `Tone`; Task 2's `ProgramFiles::current` and `seal_of_file`; Task 1's `version_text`.
- Produces:
  - In `widgets`: `GOLD` (moved from `event_screen`).
    - `pub(super) fn gold_button(ui: &Ui, rect: Rect, id: Id, text: &str, size: f32, enabled: bool) -> Response`: today's "Comenzar evento" look (fill `GOLD`, `#D4B262` when hovered, `GOLD` × 0.4 and no click when disabled, `GROUND` text, corner 10, focus outline).
    - `pub(super) fn outline_button_enabled(ui: &Ui, rect: Rect, id: Id, text: &str, size: f32, enabled: bool) -> Response`: when disabled, no click, no hover fill, ivory × 0.4 text. `outline_button` calls it with `true`.
  - `event_screen::start_row(row: Rect, maintenance_width: f32, quit_width: f32) -> [Rect; 3]`: start, maintenance and quit, placed from the right, 16 apart.
  - `EventScreen::close_keyboard(&mut self)`. `CAMERA_READY` and `ERROR` in `event_screen` and `DIM` in `booth_screen` become `pub(super)`.
  - In `maintenance`:
    - `PANEL_WIDTH = 1000.0` and `TEXT_WIDTH = 608.0`; the other sizes as in Calls.
    - `pub fn tone_color(tone: Tone) -> Color32`: `CAMERA_READY`, `ERROR`, `NOTE`.
    - `pub fn text_galley(painter: &Painter, lines: &[(String, Tone)]) -> Arc<Galley>`: 20 points, `TEXT_WIDTH` wide, at most 4 rows, then "…".
    - `pub struct PanelParts { pub version: bool, pub check_text: f32, pub reinstall_text: Option<f32>, pub repair_text: Option<f32>, pub confirm: bool }`: which rows show, with the texts' measured heights.
    - `pub struct PanelLayout { pub panel: Rect, pub title: Rect, pub version: Option<Rect>, pub check: Rect, pub check_text: Rect, pub reinstall: Option<Rect>, pub reinstall_text: Option<Rect>, pub repair: Option<Rect>, pub repair_text: Option<Rect>, pub start_repair: Option<Rect>, pub cancel_repair: Option<Rect>, pub close: Rect }`
    - `pub fn panel_layout(screen: Rect, parts: &PanelParts) -> PanelLayout`.
    - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PanelAction { Check, Close }`; Task 9 adds `Reinstall`, Task 10 adds `Repair`, `StartRepair` and `CancelRepair`.
    - `pub(super) fn show_panel(ctx: &egui::Context, screen: Rect, view: &PanelView) -> Option<PanelAction>`.
  - In `ui/mod.rs`:
    - fields `panel: MaintenancePanel` and `program: Result<ProgramFiles, String>`;
    - `Report::ProgramChecked(CheckMessage)`;
    - `fn open_maintenance(&mut self, ctx: &egui::Context)`.

- [ ] **Step 1: Write the failing tests**

In `event_screen`'s tests:

```rust
#[test]
fn the_start_row_puts_maintenance_between_start_and_quit() {
    let row = Rect::from_min_max(pos2(48.0, 616.0), pos2(884.0, 680.0));
    assert_eq!(
        start_row(row, 196.0, 101.0),
        [
            Rect::from_min_max(pos2(48.0, 616.0), pos2(555.0, 680.0)),
            Rect::from_min_max(pos2(571.0, 616.0), pos2(767.0, 680.0)),
            Rect::from_min_max(pos2(783.0, 616.0), pos2(884.0, 680.0)),
        ]
    );
}
```

In `maintenance`'s tests:

```rust
fn painter(screen: Rect) -> Painter {
    let ctx = egui::Context::default();
    ctx.set_fonts(super::super::fonts());
    Painter::new(ctx, LayerId::background(), screen)
}

fn longest(screen: Rect) -> Arc<Galley> {
    text_galley(&painter(screen), &[("palabra ".repeat(200), Tone::Note)])
}

#[test]
fn a_long_text_stops_at_four_rows() {
    let galley = longest(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
    assert!(galley.elided && galley.rows.len() == 4 && galley.size().x <= TEXT_WIDTH);
}

#[test]
fn the_fullest_panel_fits_and_nothing_overlaps() {
    for size in [vec2(1280.0, 720.0), vec2(1280.0, 960.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let tallest = longest(screen).size().y;
        let parts = PanelParts { version: true, check_text: tallest, reinstall_text: Some(tallest), repair_text: Some(tallest), confirm: true };
        let l = panel_layout(screen, &parts);
        assert!(screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH, "{size:?}: {:?}", l.panel);
        assert!((l.panel.center() - screen.center()).length() < 1.0);
        let buttons = [Some(l.check), l.reinstall, l.repair, l.start_repair, l.cancel_repair, Some(l.close)].map(Option::unwrap);
        assert!(buttons.iter().all(|button| button.height() >= 64.0));
        let texts = [l.title, l.version.unwrap(), l.check_text, l.reinstall_text.unwrap(), l.repair_text.unwrap()];
        let all: Vec<Rect> = buttons.into_iter().chain(texts).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(l.panel.contains_rect(*a), "{a:?}");
            for b in &all[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} and {b:?}");
            }
        }
    }
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --locked`
Expected: the build fails on `start_row`, `text_galley`, `panel_layout` and the other new names.

- [ ] **Step 3: Implement the widgets and the start row**

`gold_button` and `outline_button_enabled`. "Comenzar evento" uses `gold_button` at 30 points and keeps its look. `show_start_row` lays out with `start_row` (the maintenance width is `text_width("Mantenimiento", 22) + 56`). It creates "Comenzar evento", "Mantenimiento" (outline, 22 points) and "Salir" in that order, so Tab reaches them in that order. "Mantenimiento" calls `open_maintenance`.

- [ ] **Step 4: Implement the panel**

- `panel_layout`, `text_galley` and `tone_color`.
- `show_panel` measures the texts and lays the panel out. Then it shows `egui::Modal::new(id).backdrop_color(DIM).frame(Frame::NONE)` with `.area(Modal::default_area(id).anchor(Align2::LEFT_TOP, <the panel's offset from the screen's top-left>))`.
- Inside the modal it first calls `ui.allocate_exact_size(layout.panel.size(), Sense::hover())`, so a tap on the panel is not a tap on the backdrop. Then it paints the shadow, fill, border, title, version, buttons and texts.
- It returns the action of the button clicked; `should_close()` (a tap outside or Esc) gives `Close`.
- In this task it draws the version, «Revisar el programa» and «Cerrar» only (`reinstall_text: None`, `repair_text: None`).

- [ ] **Step 5: Wire it in `ui/mod.rs`**

- `new()` fills `program` from `ProgramFiles::current()` and the panel's version from `seal_of_file(&files.running)` and `version_text`.
- `open_maintenance` closes the on-screen keyboard, calls `stop_text_input` and opens the panel.
- In the Event branch of `ui()`, while `self.panel.is_open()`: no quit guard, and no F11, C or R.
- At the end of `show_event_screen`, while the panel is open: `show_panel(&ctx, screen, &self.panel.view(cfg!(windows)))`, then act:
  - `Check`: `if self.panel.start(ProgramJob::Check)`, a "program check" job reports `Report::ProgramChecked(check_message(&check_program(&files), files.as_backup, cfg!(windows)))`.
  - `Close`: `if self.panel.close()`, `stop_text_input`.
- When `program` is `Err(e)`, or the job cannot start, `checked` gets "No se pudo revisar el programa: {e}." as a problem, without a job.
- `Report::ProgramChecked(message)`: log each line, `panel.checked(message)`, `panel.finished(ProgramJob::Check)`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 7: Walk through it under Xvfb**

Build with `cargo build --release --locked`. Run `--test-pattern --windowed` from a fresh empty folder, following CLAUDE.md's recipe; find the buttons in the screenshots.

1. Ten Tabs from the start, then Enter: the panel opens over the dimmed screen, with the gold border and "Mantenimiento", and no version line (a local build).
2. Tab, then Enter on «Revisar el programa»: "Revisando…", then "Este programa no se puede revisar porque no es una copia descargada de GitHub." in the note color.
3. Esc closes the panel with no toast. Esc again shows "Presiona Esc otra vez para salir".
4. Click «Mantenimiento». Press C and type "x": the log gets no new camera line, and "Texto 1era línea" does not change.
5. Click outside the panel: it closes. Open it again and click «Cerrar»: it closes.
6. From a fresh start, nine Tabs and Enter still open the booth screen.

Expected: as listed. Keep the screenshots for the PR.

- [ ] **Step 8: Commit** — "Mantenimiento on the event screen: the panel and the program check"

---

### Task 9: The backup at startup, the notes, and the reinstall

**Files:**
- Modify: `src/ui/mod.rs`, `src/ui/maintenance.rs`, `src/ui/event_screen.rs`

**Interfaces:**
- Consumes:
  - Task 3: `startup`, `Startup`, `delete_leftovers`;
  - Task 5: `reinstall`, `start_program`;
  - Task 7: `start`, `finished`, `reinstall_failed`, `not_reopened`, `leftovers_tried`, `leftover_try_due`;
  - Task 8: `show_panel`, `panel_layout`, `PanelAction`.
- Produces:
  - `Report::ProgramStartup(Startup)`, `Report::Reinstalled(Result<PathBuf, String>)` and `Report::LeftoversTried(bool)`;
  - `PanelAction::Reinstall`;
  - `EventScreen::add_note(&mut self, note: &str)`, which adds a note to the event screen's notes once.

- [ ] **Step 1: Write the failing test** (in `event_screen`'s tests)

```rust
#[test]
fn a_note_is_added_once() {
    let mut event = EventScreen::new(PathBuf::from("plantillas"), Arc::new(Layout::included()));
    event.add_note(crate::program::DAMAGED_NOTE);
    event.add_note(crate::program::DAMAGED_NOTE);
    assert_eq!(event.notes, vec![crate::program::DAMAGED_NOTE.to_string()]);
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked a_note_is_added_once`
Expected: the build fails: no `add_note`.

- [ ] **Step 3: Implement**

- `add_note`.
- **The startup job:** at the end of `new()`, when `program` is `Ok` and `panel.start(ProgramJob::Startup)`, a "program startup" job reports `Report::ProgramStartup(program::startup(&files))`.
- **`ProgramStartup(s)`:** `panel.finished(ProgramJob::Startup)`, `add_note` for `s.note`, log the backup's result, `panel.leftovers_tried(s.leftovers, now)`.
- **Each frame, after `handle_reports`:** when `panel.leftover_try_due(now)` and `panel.start(ProgramJob::Leftovers)`, a "leftovers" job reports `LeftoversTried(delete_leftovers(&files))`. On `LeftoversTried(left)`: `panel.finished(ProgramJob::Leftovers)` and `panel.leftovers_tried(left, now)`.
- **The reinstall row:** `show_panel` draws it when `view.reinstall` is `Some`: gold «Reinstalar el programa» (disabled while it runs) with its text. `PanelAction::Reinstall`: `if panel.start(ProgramJob::Reinstall)`, a "reinstall" job reports `Reinstalled(program::reinstall(&files))`. If the job cannot start: `panel.reinstall_failed(program::reinstall_failed(&e, true))` and `panel.finished(ProgramJob::Reinstall)`.
- **`Reinstalled(Err(message))`:** log it, `panel.reinstall_failed(message)`, `panel.finished(ProgramJob::Reinstall)`.
- **`Reinstalled(Ok(target))`:** `stop_camera()`, then `start_program(&target)`.
  - `Ok`: log it and `ViewportCommand::Close`; `on_exit` still waits for photos and prints.
  - `Err`: log it, `panel.not_reopened()`, `panel.finished(ProgramJob::Reinstall)`, `start_camera(ctx)`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings`
Expected: all pass, no warnings.

- [ ] **Step 5: Walk through the backup and the reinstall under Xvfb**

Build with `cargo build --release --locked`. Copy `target/release/photobooth` into a fresh empty folder and seal it there: `python3 -I <scratch>/seal.py photobooth "2026-12-05 0000000"`. Run every step from that folder with `--test-pattern --windowed`.

1. **First start:** start `./photobooth`. The log names the file and the version "2026-12-05 0000000". Within seconds `photobooth-respaldo` appears and `cmp photobooth photobooth-respaldo` passes.
   - The panel shows "Versión del 5 de diciembre de 2026 (0000000)".
   - «Revisar el programa» says "El programa está bien. El respaldo también." in green.
   - Close with Esc twice.
2. **Missing program:** `mv photobooth guardado`, then start `./photobooth-respaldo`.
   - The event screen shows the note "Estás usando el respaldo del programa. Toca «Mantenimiento» para revisar el programa principal.".
   - «Revisar el programa» says "Estás usando el respaldo. El programa principal no está: toca «Reinstalar el programa»." in red, with the gold «Reinstalar el programa».
   - Tap it: "Reinstalando…", then a new PhotoBooth window opens and the old one closes.
   - `cmp photobooth photobooth-respaldo` passes, and `photobooth-viejo` does not exist.
3. **Damaged program:** close everything, keep a copy of `photobooth-respaldo`, and change one byte early in `photobooth` with Python. Start `./photobooth`.
   - The note "El programa está dañado. Toca «Mantenimiento» para revisarlo." shows, and `photobooth-respaldo` is unchanged.
   - «Revisar el programa» says "El programa está dañado. El respaldo está bien: toca «Reinstalar el programa»."
   - «Reinstalar el programa» opens a new window. Then `cmp photobooth photobooth-respaldo` passes, and `photobooth-viejo` is gone within a minute.

Expected: as listed. Keep the screenshots for the PR.

- [ ] **Step 6: Commit** — "Back up the program at startup, and reinstall it from the panel"

---

### Task 10: «Reparar Windows» in the panel

**Files:**
- Modify: `src/ui/mod.rs`, `src/ui/maintenance.rs`

**Interfaces:**
- Consumes:
  - Task 6: `run_repair`, `RepairError`;
  - Task 7: `repair_pressed`, `repair_cancelled`, `repair_confirmed`, `repair_event`, `RepairEvent`;
  - Task 8: `show_panel`, `PanelAction`.
- Produces:
  - `RepairEvent::ended(result: Result<(), RepairError>) -> RepairEvent`;
  - `PanelAction::{Repair, StartRepair, CancelRepair}`;
  - `Report::Repair(RepairEvent)`;
  - `fn spawn_detached(&self, ctx: &egui::Context, name: &str, job: impl FnOnce(&dyn Fn(Report)) + Send + 'static) -> Result<(), String>`: like `spawn_job`, but the thread is not kept in `jobs`, so `on_exit` does not wait for it.

- [ ] **Step 1: Write the failing test** (in `maintenance`'s tests)

```rust
#[test]
fn a_repair_result_becomes_an_event() {
    assert_eq!(RepairEvent::ended(Ok(())), RepairEvent::Ended);
    assert_eq!(RepairEvent::ended(Err(RepairError::Refused)), RepairEvent::Refused);
    assert_eq!(RepairEvent::ended(Err(RepairError::Failed("x".into()))), RepairEvent::Failed("x".into()));
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test --locked a_repair_result_becomes_an_event`
Expected: the build fails: no `RepairEvent::ended`.

- [ ] **Step 3: Implement**

- **`show_panel`** draws the repair row when `view.repair` is `Some`: outline «Reparar Windows» with its text. With `confirm`, it adds the gold «Empezar la reparación» and the outline «Cancelar» under the text.
- **The actions:**
  - `Repair`: `repair_pressed()`.
  - `CancelRepair`: `repair_cancelled()`.
  - `StartRepair`: `if self.panel.repair_confirmed()`, send `ViewportCommand::Minimized(true)`. Then `spawn_detached` a "windows repair" thread that reports `Repair(RepairEvent::Started)` from `run_repair`'s `started` callback and `Repair(RepairEvent::ended(result))` at the end. If the thread cannot start, handle it as `Report::Repair(RepairEvent::Failed(e))`.
- **`Report::Repair(event)`:** log it. For any event but `Started`, send `ViewportCommand::Minimized(false)` and then `ViewportCommand::Focus`. Then `panel.repair_event(event)`.

- [ ] **Step 4: Run the tests and the Windows type-check**

Run: `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`, and the scratch crate's Windows `cargo check` (Global Constraints).
Expected: all pass, no warnings, no errors.

- [ ] **Step 5: Commit, push, wait** — "Reparar Windows in the maintenance panel". Push and wait for "Lint and test (windows-latest)" to pass.

---

### Task 11: CI sealing and check, docs, and the full check

**Files:**
- Modify: `.github/workflows/ci.yml`, `README.md`, `CLAUDE.md`

- [ ] **Step 1: Seal and check in CI**

After "Check that photobooth.exe needs no Visual C++ runtime", add these two steps:

```yaml
      - name: Seal a copy of photobooth.exe
        if: runner.os == 'Windows'
        shell: pwsh
        env:
          COMMIT: ${{ github.event.pull_request.head.sha || github.sha }}
        run: |
          New-Item -ItemType Directory -Force dist | Out-Null
          Copy-Item target\release\photobooth.exe dist\photobooth.exe
          $exe = 'dist\photobooth.exe'
          $version = '{0:yyyy-MM-dd} {1}' -f (Get-Date).ToUniversalTime(), $env:COMMIT.Substring(0, 7)
          $s = [IO.File]::Open($exe, [IO.FileMode]::Append, [IO.FileAccess]::Write)
          try { $b = [Text.Encoding]::ASCII.GetBytes($version.PadRight(32)); $s.Write($b, 0, $b.Length) } finally { $s.Dispose() }
          $hash = [Convert]::FromHexString((Get-FileHash -Algorithm SHA256 $exe).Hash)
          $s = [IO.File]::Open($exe, [IO.FileMode]::Append, [IO.FileAccess]::Write)
          try { $m = [Text.Encoding]::ASCII.GetBytes('PhotoBooth seal1'); $s.Write($hash, 0, 32); $s.Write($m, 0, 16) } finally { $s.Dispose() }
          "Sealed $exe as $version"
      - name: Check the seal with the program's own check
        if: runner.os == 'Windows'
        shell: pwsh
        run: |
          $env:PHOTOBOOTH_SEALED_EXE = (Resolve-Path dist\photobooth.exe).Path
          $out = cargo test --locked -- --ignored --exact program::tests::ci_sealed_exe_is_intact
          $out
          if ($LASTEXITCODE -ne 0) { throw 'The sealed photobooth.exe failed its check' }
          if (-not ($out -match '1 passed; 0 failed')) { throw 'The seal check did not run' }
```

Then change "Upload photobooth.exe" to `path: dist/photobooth.exe`.

- [ ] **Step 2: README.md** (English; the spec's decision 7)

- **"Getting the program":** the first start makes `photobooth-respaldo.exe`; to update, replace only `photobooth.exe`.
- **A "Maintenance" section beside "Printer maintenance":**
  - the panel;
  - «Revisar el programa» and «Reinstalar el programa»;
  - when the program does not open: double-click `photobooth-respaldo.exe` (SmartScreen may ask once: "Más información", then "Ejecutar de todas formas");
  - «Reparar Windows»: 30 to 90 minutes or more, internet, Windows' permission, restart afterwards.
- **Troubleshooting:** "The program does not open", "El programa está dañado" and "Windows no dio permiso".
- **"To check on the real booth":** the spec's list.

- [ ] **Step 3: CLAUDE.md**

- **The module map:** `program.rs`, `repair.rs`, `ui/maintenance.rs`.
- **The seal:** its format; local builds are unsealed; CI seals a copy in `dist\`, checks it with the ignored test `program::tests::ci_sealed_exe_is_intact` through `PHOTOBOOTH_SEALED_EXE`, and uploads it.
- **The Windows type-check recipe** gains `repair.rs` and the three features.
- **The headless walk:** ten Tabs reach «Mantenimiento».

- [ ] **Step 4: Verify locally**

Run:
- `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"`
- `cargo fmt --all --check`
- `cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`
- the lockfile `diff` and the dead-code `grep` from the Global Constraints
- CLAUDE.md's headless walk

Expected: all pass, the `grep` prints nothing, and the `diff` shows only the seven packages.

- [ ] **Step 5: Commit, push, check the download** — "CI seals and checks photobooth.exe; maintenance docs"

Wait for every CI job to pass. The Windows run logs "Sealed dist\photobooth.exe as <today> <head commit>" and "1 passed". Download that run's `photobooth-windows` artifact with `gh api` into a new empty folder, unzip it there, and check it with Python run from outside that folder:

```python
# Usage: python3 -I check.py FILE
import hashlib, sys
data = open(sys.argv[1], 'rb').read()
assert data.endswith(b'PhotoBooth seal1'), 'not sealed'
assert hashlib.sha256(data[:-48]).digest() == data[-48:-16], 'damaged'
print('intact:', data[-80:-48].decode('ascii').rstrip())
```

Expected: `intact: <today> <the head commit's first 7 digits>`.
