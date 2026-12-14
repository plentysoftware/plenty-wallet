//! A phone for tests: answers with fixed values and remembers what was asked.

use std::cell::RefCell;
use std::path::PathBuf;

use plenty_shell::remind::Reminder;

use crate::phone::{Note, Phone};

/// Monday 14 December 2026, 8:00 am in Brisbane.
pub const MONDAY_8AM: i64 = 1_797_199_200_000;

/// The fake phone.
pub struct Fake {
    /// Now.
    pub now: RefCell<i64>,
    /// The files folder.
    pub dir: Option<PathBuf>,
    /// The last plan of reminders.
    pub planned: RefCell<Vec<Reminder>>,
    /// Notifications shown.
    pub notes: RefCell<Vec<Note>>,
    /// Jobs asked for.
    pub ran: RefCell<Vec<String>>,
    /// Shortcuts set.
    pub shortcuts: RefCell<Vec<plenty_shell::shortcut::Shortcut>>,
    /// The tile's line.
    pub tile: RefCell<String>,
    /// Widgets drawn again.
    pub redrawn: RefCell<usize>,
    /// On Wi-Fi.
    pub wifi: bool,
}

impl Default for Fake {
    fn default() -> Self {
        Fake::new()
    }
}

impl Fake {
    /// A phone at [`MONDAY_8AM`], keeping nothing.
    pub fn new() -> Fake {
        Fake {
            now: RefCell::new(MONDAY_8AM),
            dir: None,
            planned: RefCell::new(Vec::new()),
            notes: RefCell::new(Vec::new()),
            ran: RefCell::new(Vec::new()),
            shortcuts: RefCell::new(Vec::new()),
            tile: RefCell::new(String::new()),
            redrawn: RefCell::new(0),
            wifi: true,
        }
    }

    /// The jobs asked for.
    pub fn jobs(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

impl Phone for Fake {
    fn now(&self) -> i64 {
        *self.now.borrow()
    }
    fn zone(&self) -> String {
        "Australia/Brisbane".into()
    }
    fn files(&self) -> Option<PathBuf> {
        self.dir.clone()
    }
    fn plan_reminders(&self, reminders: &[Reminder]) -> Result<(), String> {
        *self.planned.borrow_mut() = reminders.to_vec();
        Ok(())
    }
    fn notify(&self, note: &Note) {
        self.notes.borrow_mut().push(note.clone());
    }
    fn widgets_changed(&self) {
        *self.redrawn.borrow_mut() += 1;
    }
    fn set_shortcuts(&self, list: &[plenty_shell::shortcut::Shortcut]) {
        *self.shortcuts.borrow_mut() = list.to_vec();
    }
    fn set_tile(&self, line: &str) {
        *self.tile.borrow_mut() = line.to_string();
    }
    fn run_job(&self, job: &str, _network: bool) {
        self.ran.borrow_mut().push(job.to_string());
    }
    fn on_wifi(&self) -> bool {
        self.wifi
    }
}
