//! What's kept, once for the whole process: the screens, the reminder hook, the widget, the tile, files handed in
//! and the background jobs all share one copy behind a lock, so a change in one is never lost to another. A hook
//! that changes something asks the open screen (if any) to show it again.

use std::cell::RefCell;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use plenty_sync::Client;
use serde_json::Value;
use wallet_logic::connect::{self, Restorer, Server};
use wallet_logic::keep::Wallet;
use wallet_logic::phone::Phone;

static KEPT: OnceLock<Arc<Mutex<Wallet>>> = OnceLock::new();

/// The process's copy of what's kept, opened (and taken over from 0.20.4) the first time.
pub fn kept(files: Option<&Path>, now_ms: i64) -> Arc<Mutex<Wallet>> {
    KEPT.get_or_init(|| Arc::new(Mutex::new(Wallet::open(files, now_ms))))
        .clone()
}

/// Locks it (a lock poisoned by a crash elsewhere is still used: what's in it is whole).
pub fn lock(k: &Mutex<Wallet>) -> MutexGuard<'_, Wallet> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static HOOKED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// The open screen's way of showing what a hook changed (set by `run`).
pub fn on_hooked(f: Box<dyn Fn()>) {
    HOOKED.with(|h| *h.borrow_mut() = Some(f));
}

/// Something changed away from the screen: show it again, if the app is open.
pub fn refresh_ui() {
    let _ = slint::invoke_from_event_loop(|| {
        HOOKED.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    });
}

/// plenty-sync's client as a round's server.
pub struct ClientServer<'a>(pub &'a Client);

impl Server for ClientServer<'_> {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        self.0.call(method, path, body).map_err(|e| e.message)
    }
    fn upload(&self, path: &str, bytes: &[u8], mime: &str) -> Result<Value, String> {
        self.0.upload(path, bytes, mime).map_err(|e| e.message)
    }
    fn download(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0.download(path).map_err(|e| e.message)
    }
    fn person(&self) -> Option<String> {
        self.0.person_id()
    }
}

/// Wallet's settings as the settings copy on Plenty Connect sees them.
struct SettingsCopy<'a>(&'a dyn Phone, Arc<Mutex<Wallet>>);

impl plenty_sync::settings_copy::SettingsFile for SettingsCopy<'_> {
    fn settings_json(&self) -> Value {
        wallet_logic::data::settings_json(&lock(&self.1))
    }
    fn take_copy(&self, settings: &Value) {
        let mut t = lock(&self.1);
        wallet_logic::data::take_settings(self.0, &mut t, settings);
    }
}

/// One whole sync with Plenty Connect: your cards from an old install taken back once, the round, the settings
/// copy, then saved, reminders planned, the widget. Returns the problem in words, if any.
pub fn sync(phone: &dyn Phone, client: &Client, k: &Arc<Mutex<Wallet>>) -> Option<String> {
    if !client.is_joined() {
        return None;
    }
    let now = phone.now();
    if let Some(prefix) = client.prefix() {
        let r = Restorer {
            kept: k.as_ref(),
            prefix,
            restore: Mutex::new(wallet::phone::Restore::new()),
            now,
        };
        if let Err(e) = client.restore(&r) {
            phone.log(&format!(
                "sync: restore didn't finish ({})",
                e.message.len()
            ));
        }
    }
    let result = connect::round(phone, &ClientServer(client), k);
    if result.is_ok() && lock(k).own.sends.settings {
        let copy = SettingsCopy(phone, k.clone());
        let _ = client.settings_copy(&copy);
    }
    let mut t = lock(k);
    let problem = match result {
        Ok(p) => {
            t.own.last_sync = phone.now();
            p
        }
        Err(e) => Some(e),
    };
    t.own.last_problem = problem.clone();
    t.save();
    wallet_logic::remind::replan(phone, &t);
    wallet_logic::widgets::changed(phone, &t);
    problem
}
