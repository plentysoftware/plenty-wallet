//! What Wallet's logic asks of the phone. On Android the app's `android.rs` answers through Plenty Core's shell
//! (`plenty_shell::remind`, `notify`, `widget`, `background`); in tests, [`crate::fake`] answers and remembers what
//! was asked. Everything has a harmless default, so a fake only writes what a test looks at.

use std::path::PathBuf;

use plenty_shell::remind::Reminder;

/// One notification (the shell's `notify::Note`, which exists on Android only).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Note {
    /// The app's own number for it: showing the same number again replaces it.
    pub id: i32,
    /// The channel.
    pub channel: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
}

/// The phone, as Wallet's logic sees it.
pub trait Phone {
    /// Now, in ms since 1970.
    fn now(&self) -> i64;
    /// The phone's time zone (an IANA name, "Australia/Brisbane").
    fn zone(&self) -> String;
    /// The phone's language ("en"), for a pass's translation.
    fn language(&self) -> String {
        "en".into()
    }
    /// The phone's region ("AU"), for Format's defaults.
    fn country(&self) -> String {
        "AU".into()
    }
    /// The phone's own 24-hour clock setting, if it says.
    fn phone_24(&self) -> Option<bool> {
        None
    }
    /// The app's own `files` folder (None: nothing is kept, as on a computer).
    fn files(&self) -> Option<PathBuf>;
    /// Sets every reminder at once, taking away any other (the shell's `remind::plan`).
    fn plan_reminders(&self, _reminders: &[Reminder]) -> Result<(), String> {
        Ok(())
    }
    /// Makes a notification channel (made again each start: Android keeps the person's choices).
    fn make_channel(&self, _id: &str, _name: &str, _loud: bool) {}
    /// Shows a notification.
    fn notify(&self, _note: &Note) {}
    /// Whether Wallet may show notifications at all.
    fn notifications_allowed(&self) -> bool {
        true
    }
    /// Draws the home-screen widget and the tile again.
    fn widgets_changed(&self) {}
    /// The icon's shortcuts (the shell's `shortcut::set`).
    fn set_shortcuts(&self, _list: &[plenty_shell::shortcut::Shortcut]) {}
    /// The Quick Settings tile's line under its name.
    fn set_tile(&self, _line: &str) {}
    /// Runs Wallet's background job `job` soon (a sync after a change), on a network when `network`.
    fn run_job(&self, _job: &str, _network: bool) {}
    /// Runs the job once, in about `secs` seconds (the next sync with your other devices).
    fn run_later(&self, _job: &str, _secs: i64) {}
    /// Runs the job every so many minutes, or stops it with 0.
    fn every(&self, _job: &str, _minutes: i64) {}
    /// The phone is on Wi-Fi (or another connection that isn't metered).
    fn on_wifi(&self) -> bool {
        true
    }
    /// A line in the phone's log: ids and counts only.
    fn log(&self, _line: &str) {}
}

/// The phone's time zone, as jiff knows it (UTC when the name isn't known).
pub fn tz(phone: &dyn Phone) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(&phone.zone()).unwrap_or(jiff::tz::TimeZone::UTC)
}

/// Makes Wallet's two channels with 0.20.4's ids (`wallet_reminders`, and `wallet_today` a step louder), before
/// anything is planned or shown.
pub fn make_channels(phone: &dyn Phone) {
    phone.make_channel(
        wallet::remind::CHANNEL_REMINDERS,
        &crate::w("w_reminders"),
        false,
    );
    phone.make_channel(
        wallet::remind::CHANNEL_TODAY,
        &crate::w("w_channel_today"),
        true,
    );
}

/// The background jobs.
pub mod jobs {
    /// Plenty Connect's sync (soon after a change, and every so often).
    pub const SYNC: &str = "sync";
    /// Pass updates (every few hours, only for passes coming up).
    pub const PASSES: &str = "passes";
    /// A scheduled backup.
    pub const BACKUP: &str = "backup";
    /// Other ways to sync.
    pub const OTHER: &str = "other_sync";
}
