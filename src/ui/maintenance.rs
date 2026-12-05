//! The state of the "Mantenimiento" panel on the event screen: which buttons
//! are enabled, which texts show, one program job at a time, the repair's
//! confirmation and its events, and the leftover retries. No drawing here.

use std::time::{Duration, Instant};

use crate::program::{CheckMessage, Tone};

#[allow(dead_code)] // used from Task 8
pub const CHECK_PROMPT: &str = "Revisa que el programa y su respaldo no estén dañados.";
#[allow(dead_code)] // used from Task 8
pub const CHECKING: &str = "Revisando…";
#[allow(dead_code)] // used from Task 9
pub const REINSTALL_TEXT: &str = "El programa se cerrará y se abrirá de nuevo. Las fotos, las plantillas y los ajustes no se tocan.";
#[allow(dead_code)] // used from Task 9
pub const REINSTALLING: &str = "Reinstalando…";
#[allow(dead_code)] // used from Task 9
pub const NOT_REOPENED: &str = "El programa quedó reinstalado, pero no se pudo abrir: cierra este programa y abre photobooth.exe con doble clic.";
#[allow(dead_code)] // used from Task 10
pub const REPAIR_TEXT: &str = "Repara los archivos dañados de Windows con DISM y SFC. Tarda de 30 a 90 minutos o más y necesita internet.";
#[allow(dead_code)] // used from Task 10
pub const REPAIR_CONFIRM: &str = "No uses la cabina mientras tanto y no apagues la computadora. Windows te pedirá permiso. Al terminar, reinicia la computadora.";
#[allow(dead_code)] // used from Task 10
pub const REPAIR_RUNNING: &str =
    "La reparación está corriendo en la ventana «Reparar Windows». No apagues la computadora.";
#[allow(dead_code)] // used from Task 10
pub const REPAIR_ENDED: &str =
    "Se cerró la ventana de la reparación. Si llegó a «Listo», reinicia la computadora.";
#[allow(dead_code)] // used from Task 10
pub const REPAIR_REFUSED: &str = "Windows no dio permiso, así que la reparación no empezó.";

/// How many times the leftovers are tried in all (the startup job's try is the first).
const LEFTOVER_TRIES: u32 = 12;
/// The wait between two tries.
const LEFTOVER_GAP: Duration = Duration::from_secs(5);

/// The jobs on the program's files; only one runs at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub enum ProgramJob {
    Startup,
    Check,
    Reinstall,
    Leftovers,
}

/// What the repair's thread reports.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 10
pub enum RepairEvent {
    Started,
    Ended,
    Refused,
    Failed(String),
}

/// A button and the text beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub struct Button {
    pub enabled: bool,
    pub lines: Vec<(String, Tone)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub struct RepairView {
    pub button: Button,
    /// Whether the two confirmation buttons show.
    pub confirm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub struct PanelView {
    pub version: Option<String>,
    pub check: Button,
    pub reinstall: Option<Button>,
    pub repair: Option<RepairView>,
    pub can_close: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepairStage {
    Idle,
    /// The confirmation shows.
    Asking,
    /// Confirmed; the caller is starting the repair.
    Starting,
    Running,
}

#[allow(dead_code)] // used from Task 8
pub struct MaintenancePanel {
    version: Option<String>,
    open: bool,
    job: Option<ProgramJob>,
    result: Option<Vec<(String, Tone)>>,
    offer: bool,
    reinstall_failure: Option<String>,
    repair: RepairStage,
    repair_note: Option<(String, Tone)>,
    leftover_tries: u32,
    leftover_left: bool,
    last_try: Option<Instant>,
}

fn one(text: impl Into<String>, tone: Tone) -> Vec<(String, Tone)> {
    vec![(text.into(), tone)]
}

impl MaintenancePanel {
    /// `version` is the version line as shown, `None` for an unsealed program.
    #[allow(dead_code)] // used from Task 8
    pub fn new(version: Option<String>) -> MaintenancePanel {
        MaintenancePanel {
            version,
            open: false,
            job: None,
            result: None,
            offer: false,
            reinstall_failure: None,
            repair: RepairStage::Idle,
            repair_note: None,
            leftover_tries: 0,
            leftover_left: false,
            last_try: None,
        }
    }

    #[allow(dead_code)] // used from Task 8
    pub fn is_open(&self) -> bool {
        self.open
    }

    #[allow(dead_code)] // used from Task 8
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the panel; refused (`false`) while a reinstall runs.
    #[allow(dead_code)] // used from Task 8
    pub fn close(&mut self) -> bool {
        if self.job == Some(ProgramJob::Reinstall) {
            return false;
        }
        self.open = false;
        true
    }

    /// Starts a program job; `false`, changing nothing, while another runs.
    #[allow(dead_code)] // used from Task 8
    pub fn start(&mut self, job: ProgramJob) -> bool {
        if self.job.is_some() {
            return false;
        }
        self.job = Some(job);
        match job {
            ProgramJob::Check => {
                self.result = None;
                self.offer = false;
                self.reinstall_failure = None;
            }
            ProgramJob::Reinstall => self.reinstall_failure = None,
            ProgramJob::Startup | ProgramJob::Leftovers => {}
        }
        true
    }

    #[allow(dead_code)] // used from Task 8
    pub fn finished(&mut self, job: ProgramJob) {
        if self.job == Some(job) {
            self.job = None;
        }
    }

    #[allow(dead_code)] // used from Task 8
    pub fn checked(&mut self, message: CheckMessage) {
        self.result = Some(message.lines);
        self.offer = message.offer_reinstall;
        self.reinstall_failure = None;
    }

    /// The reinstall failed: its message replaces the reinstall's text.
    #[allow(dead_code)] // used from Task 9
    pub fn reinstall_failed(&mut self, message: String) {
        self.reinstall_failure = Some(message);
    }

    /// The program was reinstalled but did not open again.
    #[allow(dead_code)] // used from Task 9
    pub fn not_reopened(&mut self) {
        self.result = Some(one(NOT_REOPENED, Tone::Problem));
        self.offer = false;
        self.reinstall_failure = None;
    }

    #[allow(dead_code)] // used from Task 10
    pub fn repair_pressed(&mut self) {
        if self.repair == RepairStage::Idle {
            self.repair = RepairStage::Asking;
        }
    }

    #[allow(dead_code)] // used from Task 10
    pub fn repair_cancelled(&mut self) {
        if self.repair == RepairStage::Asking {
            self.repair = RepairStage::Idle;
        }
    }

    /// `true` once per confirmation; the caller then starts the repair.
    #[allow(dead_code)] // used from Task 10
    pub fn repair_confirmed(&mut self) -> bool {
        if self.repair != RepairStage::Asking {
            return false;
        }
        self.repair = RepairStage::Starting;
        self.repair_note = None;
        true
    }

    /// Any event but `Started` also opens the panel, so its message shows.
    #[allow(dead_code)] // used from Task 10
    pub fn repair_event(&mut self, event: RepairEvent) {
        let note = match event {
            RepairEvent::Started => {
                self.repair = RepairStage::Running;
                return;
            }
            RepairEvent::Ended => (REPAIR_ENDED.to_string(), Tone::Note),
            RepairEvent::Refused => (REPAIR_REFUSED.to_string(), Tone::Problem),
            RepairEvent::Failed(reason) => (
                format!("No se pudo empezar la reparación: {reason}."),
                Tone::Problem,
            ),
        };
        self.repair = RepairStage::Idle;
        self.repair_note = Some(note);
        self.open = true;
    }

    /// Records a try of the leftovers and whether something is still there.
    #[allow(dead_code)] // used from Task 9
    pub fn leftovers_tried(&mut self, left: bool, now: Instant) {
        self.leftover_tries += 1;
        self.leftover_left = left;
        self.last_try = Some(now);
    }

    #[allow(dead_code)] // used from Task 9
    pub fn leftover_try_due(&self, now: Instant) -> bool {
        self.leftover_left
            && self.leftover_tries < LEFTOVER_TRIES
            && self.job.is_none()
            && self
                .last_try
                .is_some_and(|last| now.saturating_duration_since(last) >= LEFTOVER_GAP)
    }

    /// What the panel shows; the repair only on Windows.
    #[allow(dead_code)] // used from Task 8
    pub fn view(&self, windows: bool) -> PanelView {
        let idle = self.job.is_none();
        let check_lines = if self.job == Some(ProgramJob::Check) {
            one(CHECKING, Tone::Note)
        } else {
            self.result
                .clone()
                .unwrap_or_else(|| one(CHECK_PROMPT, Tone::Note))
        };
        let reinstall = self.offer.then(|| Button {
            enabled: idle,
            lines: if self.job == Some(ProgramJob::Reinstall) {
                one(REINSTALLING, Tone::Note)
            } else if let Some(failure) = &self.reinstall_failure {
                one(failure.clone(), Tone::Problem)
            } else {
                one(REINSTALL_TEXT, Tone::Note)
            },
        });
        let repair = windows.then(|| {
            let (enabled, lines) = match self.repair {
                RepairStage::Asking => (false, one(REPAIR_CONFIRM, Tone::Note)),
                RepairStage::Starting => (false, one(REPAIR_TEXT, Tone::Note)),
                RepairStage::Running => (false, one(REPAIR_RUNNING, Tone::Note)),
                RepairStage::Idle => (
                    true,
                    match &self.repair_note {
                        Some((text, tone)) => one(text.clone(), *tone),
                        None => one(REPAIR_TEXT, Tone::Note),
                    },
                ),
            };
            RepairView {
                button: Button { enabled, lines },
                confirm: self.repair == RepairStage::Asking,
            }
        });
        PanelView {
            version: self.version.clone(),
            check: Button {
                enabled: idle,
                lines: check_lines,
            },
            reinstall,
            repair,
            can_close: self.job != Some(ProgramJob::Reinstall),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str, tone: Tone) -> Vec<(String, Tone)> {
        vec![(text.to_string(), tone)]
    }

    fn offer() -> CheckMessage {
        CheckMessage {
            lines: text("El programa está dañado.", Tone::Problem),
            offer_reinstall: true,
        }
    }

    #[test]
    fn only_one_program_job_runs_at_a_time() {
        let mut panel = MaintenancePanel::new(None);
        assert!(panel.start(ProgramJob::Startup));
        assert!(!panel.start(ProgramJob::Check));
        assert_eq!(
            panel.view(false).check,
            Button {
                enabled: false,
                lines: text(CHECK_PROMPT, Tone::Note)
            }
        );
        panel.finished(ProgramJob::Startup);
        assert!(panel.view(false).check.enabled);
        assert!(panel.start(ProgramJob::Check));
        assert!(!panel.start(ProgramJob::Check));
        assert_eq!(
            panel.view(false).check,
            Button {
                enabled: false,
                lines: text(CHECKING, Tone::Note)
            }
        );
    }

    #[test]
    fn a_check_shows_its_result_and_may_offer_the_reinstall() {
        let mut panel =
            MaintenancePanel::new(Some("Versión del 5 de diciembre de 2026 (5ad7492)".into()));
        panel.start(ProgramJob::Check);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        let view = panel.view(false);
        assert_eq!(
            view.version.as_deref(),
            Some("Versión del 5 de diciembre de 2026 (5ad7492)")
        );
        assert_eq!(
            view.check,
            Button {
                enabled: true,
                lines: text("El programa está dañado.", Tone::Problem)
            }
        );
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: true,
                lines: text(REINSTALL_TEXT, Tone::Note)
            })
        );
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
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: false,
                lines: text(REINSTALLING, Tone::Note)
            })
        );
        assert!(!panel.close() && panel.is_open());
        let failed = "No se pudo reinstalar el programa: x. Todo quedó como estaba.";
        panel.reinstall_failed(failed.into());
        panel.finished(ProgramJob::Reinstall);
        let view = panel.view(false);
        assert!(view.can_close);
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: true,
                lines: text(failed, Tone::Problem)
            })
        );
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
        assert_eq!(
            (view.check.lines, view.reinstall, view.can_close),
            (text(NOT_REOPENED, Tone::Problem), None, true)
        );
    }

    #[test]
    fn the_repair_asks_first_and_reports_how_it_went() {
        let mut panel = MaintenancePanel::new(None);
        assert_eq!(panel.view(false).repair, None);
        let repair = |panel: &MaintenancePanel| panel.view(true).repair.unwrap();
        assert_eq!(
            repair(&panel),
            RepairView {
                button: Button {
                    enabled: true,
                    lines: text(REPAIR_TEXT, Tone::Note)
                },
                confirm: false
            }
        );
        assert!(!panel.repair_confirmed());
        panel.repair_pressed();
        assert_eq!(
            repair(&panel),
            RepairView {
                button: Button {
                    enabled: false,
                    lines: text(REPAIR_CONFIRM, Tone::Note)
                },
                confirm: true
            }
        );
        panel.repair_cancelled();
        assert!(!repair(&panel).confirm && !panel.repair_confirmed());
        panel.repair_pressed();
        assert!(panel.repair_confirmed());
        assert!(!panel.repair_confirmed());
        assert!(!repair(&panel).button.enabled);
        panel.repair_event(RepairEvent::Started);
        assert_eq!(
            repair(&panel).button,
            Button {
                enabled: false,
                lines: text(REPAIR_RUNNING, Tone::Note)
            }
        );
        panel.repair_event(RepairEvent::Ended);
        assert_eq!(
            repair(&panel).button,
            Button {
                enabled: true,
                lines: text(REPAIR_ENDED, Tone::Note)
            }
        );
        assert!(panel.is_open());
        panel.repair_pressed();
        panel.repair_confirmed();
        panel.repair_event(RepairEvent::Refused);
        assert_eq!(
            repair(&panel).button.lines,
            text(REPAIR_REFUSED, Tone::Problem)
        );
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
}
