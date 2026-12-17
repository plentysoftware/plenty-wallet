//! What Wallet keeps, in the app's own `files` folder:
//!
//! - `wallet.json`: every card, exactly as 0.20.4 kept them (the same file, so nothing moves on the update),
//!   written through a new file then put in place.
//! - `wallet-files/` (each card's front, back and .pkpass) and `wallet-bin/` (those of cards in the bin), by name,
//!   as 0.20.4 kept them.
//! - `wallet-app.json`: everything else: Wallet's settings (0.20.4's `plenty_wallet` keys), the shared settings
//!   (0.20.4's `Prefs`), App lock, the recycle bin and this phone's own state.
//!
//! On the first start after the update from 0.20.4 there's no `wallet-app.json`: 0.20.4's settings files, bin and
//! Plenty Connect state are read once (`plenty_store::takeover`) and left where they are. The join itself is
//! Plenty Core's to take over (no rejoin): its details wait in [`Wallet::old_connect`] for the client.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plenty_store::takeover::{self, BinEntry, Pref};
use plenty_ui::lock::Lock;
use plenty_ui::shared::Shared;
use serde_json::{json, Map, Value};
use wallet::settings::Settings;
use wallet::store::{FileOp, Store};
use wallet::sync::Sends;

/// The list file (0.20.4's).
pub const STORE_FILE: &str = "wallet.json";
/// The cards' files (0.20.4's).
pub const FILES_DIR: &str = "wallet-files";
/// The files of cards in the bin (0.20.4's).
pub const BIN_DIR: &str = "wallet-bin";
/// The file for everything but the cards.
pub const APP_FILE: &str = "wallet-app.json";

/// 0.20.4's settings files the takeover reads.
pub const OLD_FILES: [&str; 7] = [
    takeover::MAIN_PREFS,
    wallet::settings::FILE,
    "plenty_connect_app",
    "plenty_connect",
    "plenty_connect_pull",
    "plenty_connect_restore",
    "plenty_backups_here",
];

/// This phone's own state: never exported, never sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    /// First open is done.
    pub welcomed: bool,
    /// The chosen chip (`filter`: "" for All, a group, or Archived).
    pub filter: String,
    /// The reminders that have come (0.20.4's `reminded_<key>`).
    pub reminded: Vec<String>,
    /// Where the last pull from Plenty Connect got to.
    pub since: i64,
    /// When the last sync finished (ms), or 0.
    pub last_sync: i64,
    /// The last sync's problem, in plain words.
    pub last_problem: Option<String>,
    /// How often to sync in the background (minutes).
    pub sync_minutes: i64,
    /// What this app sends.
    pub sends: Sends,
    /// Backups: OFF, DAILY or WEEKLY (Plenty Core's page).
    pub backup_every: String,
    /// The folder backups go to (a tree address), if picked.
    pub backup_folder: Option<String>,
    /// A locked copy on Plenty Connect too.
    pub backup_to_connect: bool,
    /// When the last backup was made (ms).
    pub backup_last: i64,
    /// The last backup's problem.
    pub backup_problem: Option<String>,
    /// How many backups stay in the folder (the person's choice), else Plenty Core's 7 or 4.
    pub backup_keep: Option<usize>,
    /// The first delete in the app has explained the bin.
    pub bin_explained: bool,
    /// Your person id on Plenty Connect, as last heard.
    pub person: Option<String>,
    /// When pass updates were last checked in the background (ms).
    pub passes_checked: i64,
}

impl Default for Own {
    fn default() -> Self {
        Own {
            welcomed: false,
            filter: String::new(),
            reminded: Vec::new(),
            since: 0,
            last_sync: 0,
            last_problem: None,
            sync_minutes: 15,
            sends: Sends::default(),
            backup_every: "OFF".into(),
            backup_folder: None,
            backup_to_connect: false,
            backup_last: 0,
            backup_problem: None,
            backup_keep: None,
            bin_explained: false,
            person: None,
            passes_checked: 0,
        }
    }
}

/// Everything Wallet keeps.
#[derive(Debug, Clone)]
pub struct Wallet {
    /// Every card.
    pub store: Store,
    /// Wallet's own settings (`plenty_wallet`).
    pub settings: Settings,
    /// The shared settings (look, accessibility, region, screenshots, the bin).
    pub shared: Shared,
    /// App lock.
    pub lock: Lock,
    /// The recycle bin, newest first.
    pub bin: Vec<BinEntry>,
    /// This phone's own.
    pub own: Own,
    /// 0.20.4's Plenty Connect details (`plenty_connect`), for the client to take over once; then empty.
    pub old_connect: BTreeMap<String, Value>,
    /// 0.20.4's restore marks (`plenty_connect_restore`), for the client to take over once; then empty.
    pub old_restore: BTreeMap<String, Value>,
    /// The last write failed (the phone is full): changes are kept here until one works.
    pub full: bool,
    files: Option<PathBuf>,
}

impl Default for Wallet {
    fn default() -> Self {
        Wallet::fresh(None)
    }
}

fn obj(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn plain(prefs: &BTreeMap<String, Pref>) -> Map<String, Value> {
    prefs.iter().map(|(k, v)| (k.clone(), v.plain())).collect()
}

/// A bin entry as it's kept (and in a backup's `bin.json`).
pub(crate) fn bin_json(b: &BinEntry) -> Value {
    json!({"id": b.id, "kind": b.kind, "title": b.title, "detail": b.detail, "at": b.at, "data": b.data})
}

/// Writes a file whole: a new file first, then put in place.
pub fn write_whole(path: &Path, bytes: &[u8]) -> bool {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, path).is_ok()
}

/// Wallet's settings as stored, from 0.20.4's `plenty_wallet` (phone-only keys left out: they're read apart).
fn settings_from_prefs(p: &Map<String, Value>) -> Settings {
    let m: Map<String, Value> = p
        .iter()
        .filter(|(k, _)| !wallet::settings::is_phone_only(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Settings::from_map(&m)
}

impl Wallet {
    /// A new phone: no cards, every setting at its default.
    pub fn fresh(files: Option<PathBuf>) -> Wallet {
        Wallet {
            store: Store::new(),
            settings: Settings::default(),
            shared: Shared::default(),
            lock: Lock::from_prefs(&Map::new()),
            bin: Vec::new(),
            own: Own::default(),
            old_connect: BTreeMap::new(),
            old_restore: BTreeMap::new(),
            full: false,
            files,
        }
    }

    /// The app's `files` folder.
    pub fn files(&self) -> Option<&Path> {
        self.files.as_deref()
    }

    /// A card's file (front, back or pass) by name, if it's there.
    pub fn file_path(&self, name: &str) -> Option<PathBuf> {
        if !wallet::store::safe_name(name) {
            return None;
        }
        let p = self.files.as_ref()?.join(FILES_DIR).join(name);
        p.exists().then_some(p)
    }

    /// A card's file's bytes.
    pub fn read_file(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.file_path(name)?).ok()
    }

    /// Whether a card's file is there.
    pub fn has_file(&self, name: &str) -> bool {
        self.file_path(name).is_some()
    }

    /// Opens what's kept in `files` (taking over from 0.20.4 the first time), or a fresh start.
    pub fn open(files: Option<&Path>, now_ms: i64) -> Wallet {
        let Some(dir) = files else {
            return Wallet::fresh(None);
        };
        let mut t = Wallet::fresh(Some(dir.to_path_buf()));
        let had_cards = dir.join(STORE_FILE).exists();
        t.store = std::fs::read_to_string(dir.join(STORE_FILE))
            .map(|s| Store::load(&s, now_ms))
            .unwrap_or_default();
        match std::fs::read_to_string(dir.join(APP_FILE))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        {
            Some(Value::Object(o)) => t.read_app(&o),
            _ => {
                if let Some(app_dir) = dir.parent() {
                    t.take_over(app_dir, had_cards);
                }
                t.save_app();
            }
        }
        t.store.ids_phone_only = t.settings.ids_phone_only;
        t
    }

    fn read_app(&mut self, o: &Map<String, Value>) {
        self.settings = Settings::from_map(&obj(o.get("settings")));
        self.shared = Shared::from_prefs(&obj(o.get("Prefs")));
        self.lock = Lock::from_prefs(&obj(o.get("lock")));
        self.bin = o
            .get("bin")
            .map(|b| takeover::read_bin(&b.to_string()).unwrap_or_default())
            .unwrap_or_default();
        let p = obj(o.get("phone"));
        let b = |k: &str, d: bool| p.get(k).and_then(Value::as_bool).unwrap_or(d);
        let i = |k: &str| p.get(k).and_then(Value::as_i64);
        let s = |k: &str| {
            p.get(k)
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        let list = |k: &str| -> Vec<String> {
            p.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        self.store.ids_made_local = list("ids_made_local");
        self.own = Own {
            welcomed: b("welcomed", false),
            filter: s("filter").unwrap_or_default(),
            reminded: list("reminded"),
            since: i("since").unwrap_or(0),
            last_sync: i("last_sync").unwrap_or(0),
            last_problem: s("last_problem"),
            sync_minutes: i("sync_minutes").unwrap_or(15),
            sends: Sends {
                cards: b("send_cards", true),
                settings: b("send_settings", true),
            },
            backup_every: s("backup_every").unwrap_or_else(|| "OFF".into()),
            backup_folder: s("backup_folder"),
            backup_to_connect: b("backup_to_connect", false),
            backup_last: i("backup_last").unwrap_or(0),
            backup_problem: s("backup_problem"),
            backup_keep: i("backup_keep").and_then(|n| usize::try_from(n).ok()),
            bin_explained: b("bin_explained", false),
            person: s("person"),
            passes_checked: i("passes_checked").unwrap_or(0),
        };
    }

    /// 0.20.4's settings, bin and Plenty Connect state, from its folder (`/data/data/org.plentysoftware.wallet`).
    pub fn take_over(&mut self, app_dir: &Path, had_cards: bool) {
        let left = takeover::read_left(app_dir, &OLD_FILES);
        let get = |n: &str| left.prefs.get(n).map(plain).unwrap_or_default();
        let prefs = get(takeover::MAIN_PREFS);
        let wallet_prefs = get(wallet::settings::FILE);
        self.shared = Shared::from_prefs(&prefs);
        // App lock carries over, so someone who had it on stays locked
        self.lock = Lock::from_prefs(&prefs);
        self.settings = settings_from_prefs(&wallet_prefs);
        // this phone's own: the chip, the ID cards made phone-only, the reminders that came
        self.own.filter = wallet_prefs
            .get("filter")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.store.ids_made_local = wallet_prefs
            .get("ids_made_local")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut reminded: Vec<String> = wallet_prefs
            .iter()
            .filter(|(_, v)| v.as_bool() == Some(true))
            .filter_map(|(k, _)| k.strip_prefix("reminded_").map(str::to_string))
            .collect();
        reminded.sort();
        self.own.reminded = reminded;
        // someone who used 0.20.4 has seen its first open
        self.own.welcomed = had_cards || !wallet_prefs.is_empty() || !prefs.is_empty();
        let app = get("plenty_connect_app");
        self.own.sync_minutes = app
            .get("sync_minutes")
            .and_then(Value::as_i64)
            .filter(|m| plenty_ui::settings::INTERVALS.contains(m))
            .unwrap_or(15);
        self.own.last_sync = app.get("last_sync").and_then(Value::as_i64).unwrap_or(0);
        self.own.last_problem = app
            .get("last_problem")
            .and_then(Value::as_str)
            .map(str::to_string);
        // 0.20.4 had one switch for the whole collection
        if app.get("send_wallet").and_then(Value::as_bool) == Some(false) {
            self.own.sends.cards = false;
            self.own.sends.settings = false;
        }
        self.own.since = get("plenty_connect_pull")
            .get(wallet::sync::COLLECTION)
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let backups = get("plenty_backups_here");
        self.own.backup_every = backups
            .get("every")
            .and_then(Value::as_str)
            .filter(|e| ["OFF", "DAILY", "WEEKLY"].contains(e))
            .unwrap_or("OFF")
            .to_string();
        self.own.backup_folder = backups
            .get("folder")
            .and_then(Value::as_str)
            .map(str::to_string);
        self.own.backup_to_connect = backups
            .get("to_connect")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.own.backup_last = backups.get("last").and_then(Value::as_i64).unwrap_or(0);
        self.old_connect = get("plenty_connect").into_iter().collect();
        self.old_restore = get("plenty_connect_restore").into_iter().collect();
        if let Some(Ok(b)) = &left.bin {
            self.bin = b
                .iter()
                .filter(|e| e.kind == wallet::store::BIN_KIND)
                .cloned()
                .collect();
        }
    }

    /// Writes the cards and their files' changes, then everything else. False when a write failed (the phone is
    /// full).
    pub fn save(&mut self) -> bool {
        let a = self.save_store();
        let b = self.save_app();
        a && b
    }

    /// Carries out the store's file changes (write, delete, into the bin, back from the bin).
    pub fn apply_file_ops(&mut self) -> bool {
        let ops = self.store.take_file_ops();
        let Some(dir) = self.files.clone() else {
            return true;
        };
        let files = dir.join(FILES_DIR);
        let bin = dir.join(BIN_DIR);
        let mut ok = true;
        for op in ops {
            match op {
                FileOp::Write(name, bytes) => {
                    if wallet::store::safe_name(&name) {
                        ok &= std::fs::create_dir_all(&files).is_ok()
                            && write_whole(&files.join(&name), &bytes);
                    }
                }
                FileOp::Delete(name) => {
                    if wallet::store::safe_name(&name) {
                        let _ = std::fs::remove_file(files.join(&name));
                    }
                }
                FileOp::ToBin(name) => {
                    if wallet::store::safe_name(&name) {
                        let _ = std::fs::create_dir_all(&bin);
                        if std::fs::rename(files.join(&name), bin.join(&name)).is_err() {
                            let _ = std::fs::copy(files.join(&name), bin.join(&name));
                            let _ = std::fs::remove_file(files.join(&name));
                        }
                    }
                }
                FileOp::FromBin(name) => {
                    if wallet::store::safe_name(&name) {
                        let _ = std::fs::create_dir_all(&files);
                        let _ = std::fs::rename(bin.join(&name), files.join(&name));
                    }
                }
            }
        }
        ok
    }

    /// Writes the cards (`wallet.json`), after their files.
    pub fn save_store(&mut self) -> bool {
        let files_ok = self.apply_file_ops();
        let Some(dir) = self.files.clone() else {
            return true;
        };
        let ok = write_whole(&dir.join(STORE_FILE), self.store.save_text().as_bytes());
        self.full = !(ok && files_ok);
        ok && files_ok
    }

    /// Writes everything else (`wallet-app.json`).
    pub fn save_app(&mut self) -> bool {
        let Some(dir) = self.files.clone() else {
            return true;
        };
        let own = &self.own;
        let phone = json!({
            "welcomed": own.welcomed,
            "filter": own.filter,
            "reminded": own.reminded,
            "ids_made_local": self.store.ids_made_local,
            "since": own.since,
            "last_sync": own.last_sync,
            "last_problem": own.last_problem,
            "sync_minutes": own.sync_minutes,
            "send_cards": own.sends.cards,
            "send_settings": own.sends.settings,
            "backup_every": own.backup_every,
            "backup_folder": own.backup_folder,
            "backup_to_connect": own.backup_to_connect,
            "backup_last": own.backup_last,
            "backup_problem": own.backup_problem,
            "backup_keep": own.backup_keep,
            "bin_explained": own.bin_explained,
            "person": own.person,
            "passes_checked": own.passes_checked,
        });
        let o = json!({
            "version": 1,
            "settings": Value::Object(self.settings.to_map()),
            "Prefs": Value::Object(self.shared.to_prefs()),
            "lock": Value::Object(self.lock.to_prefs()),
            "bin": self.bin.iter().map(bin_json).collect::<Vec<_>>(),
            "phone": phone,
        });
        let ok = write_whole(&dir.join(APP_FILE), o.to_string().as_bytes());
        if !ok {
            self.full = true;
        }
        ok
    }

    /// Puts an engine bin entry in the bin. With the bin off, the card's files go for good. Returns its id.
    pub fn to_bin(&mut self, e: wallet::store::BinEntry, now_ms: i64) -> Option<String> {
        if !self.shared.use_bin {
            self.forget_bin_files(&e.data);
            return None;
        }
        let id = format!("wallet-{now_ms}-{}", self.bin.len());
        self.bin.insert(
            0,
            BinEntry {
                id: id.clone(),
                kind: wallet::store::BIN_KIND.into(),
                title: e.name,
                detail: e.kind_words,
                at: now_ms,
                data: e.data,
            },
        );
        Some(id)
    }

    fn forget_bin_files(&self, data: &str) {
        let Some(dir) = self.files.as_ref() else {
            return;
        };
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(data) else {
            return;
        };
        for k in ["frontFile", "backFile", "passFile"] {
            if let Some(f) = o.get(k).and_then(Value::as_str) {
                if wallet::store::safe_name(f) {
                    let _ = std::fs::remove_file(dir.join(BIN_DIR).join(f));
                }
            }
        }
    }

    /// Empties out entries older than 30 days, and the bin's files no entry names.
    pub fn tidy_bin(&mut self, now_ms: i64) {
        let keep = wallet::store::BIN_DAYS * 24 * 60 * 60 * 1000;
        let old: Vec<String> = self
            .bin
            .iter()
            .filter(|b| now_ms - b.at >= keep)
            .map(|b| b.data.clone())
            .collect();
        for d in &old {
            self.forget_bin_files(d);
        }
        self.bin.retain(|b| now_ms - b.at < keep);
        if let Some(dir) = self.files.as_ref() {
            let names: Vec<String> = std::fs::read_dir(dir.join(BIN_DIR))
                .map(|r| {
                    r.filter_map(Result::ok)
                        .filter_map(|e| e.file_name().into_string().ok())
                        .collect()
                })
                .unwrap_or_default();
            let entries: Vec<String> = self.bin.iter().map(|b| b.data.clone()).collect();
            for f in Store::bin_files_to_tidy(&entries, &names) {
                if wallet::store::safe_name(&f) {
                    let _ = std::fs::remove_file(dir.join(BIN_DIR).join(f));
                }
            }
        }
    }

    /// Empty bin: every entry and its files.
    pub fn empty_bin(&mut self) {
        let all: Vec<String> = self.bin.iter().map(|b| b.data.clone()).collect();
        for d in &all {
            self.forget_bin_files(d);
        }
        self.bin.clear();
    }

    /// A binned card's file (front, back or pass) by name, if it's there.
    pub fn read_bin_file(&self, name: &str) -> Option<Vec<u8>> {
        if !wallet::store::safe_name(name) {
            return None;
        }
        std::fs::read(self.files.as_ref()?.join(BIN_DIR).join(name)).ok()
    }

    /// Puts a binned card's file from a backup into the bin's folder (one already there stays). True when it's
    /// there.
    pub fn put_bin_file(&self, name: &str, bytes: &[u8]) -> bool {
        if !wallet::store::safe_name(name) {
            return false;
        }
        let Some(dir) = self.files.as_ref().map(|d| d.join(BIN_DIR)) else {
            return false;
        };
        let path = dir.join(name);
        path.exists() || (std::fs::create_dir_all(&dir).is_ok() && write_whole(&path, bytes))
    }

    /// Brings a bin entry back whole, with its photos and pass; true when it was there.
    pub fn restore_from_bin(&mut self, id: &str, now_ms: i64) -> bool {
        let Some(pos) = self.bin.iter().position(|b| b.id == id) else {
            return false;
        };
        let e = self.bin.remove(pos);
        self.store.restore_from_bin(&e.data, now_ms)
    }

    /// Tidies away card files no card uses (over an hour old).
    pub fn tidy_files(&mut self, now_ms: i64) {
        let Some(dir) = self.files.as_ref().map(|d| d.join(FILES_DIR)) else {
            return;
        };
        let list: Vec<(String, i64)> = std::fs::read_dir(&dir)
            .map(|r| {
                r.filter_map(Result::ok)
                    .filter_map(|e| {
                        let name = e.file_name().into_string().ok()?;
                        let at = e
                            .metadata()
                            .ok()?
                            .modified()
                            .ok()?
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()?
                            .as_millis();
                        Some((name, i64::try_from(at).unwrap_or(0)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for f in self.store.files_to_tidy(&list, now_ms) {
            if wallet::store::safe_name(&f) {
                let _ = std::fs::remove_file(dir.join(f));
            }
        }
    }

    /// When a card's file last changed (ms), for a pass's `If-Modified-Since`.
    pub fn file_changed_at(&self, name: &str) -> Option<i64> {
        let at = std::fs::metadata(self.file_path(name)?)
            .ok()?
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_millis();
        i64::try_from(at).ok()
    }

    /// Format and the phone's zone, as the engine needs them.
    pub fn region(&self, phone: &dyn crate::phone::Phone) -> wallet::format::Region {
        let r = plenty_ui::region::Region::new(
            self.shared.region.clone(),
            &phone.country(),
            None,
            phone.phone_24(),
        );
        wallet::format::Region {
            tz: crate::phone::tz(phone),
            date_pattern: r.date_format(),
            use_24_hour: r.use_24_hour(),
            currency: r.currency(),
        }
    }

    /// A card's pass, read from its .pkpass (in the phone's language).
    pub fn pass_of(
        &self,
        c: &wallet::record::Card,
        language: &str,
        r: &wallet::format::Region,
    ) -> Option<wallet::pkpass::Pass> {
        if c.pass.is_empty() {
            return None;
        }
        wallet::pkpass::parse(&self.read_file(&c.pass)?, language, r).ok()
    }

    /// Whether a card is a flight (its pass says so).
    pub fn is_flight(&self, c: &wallet::record::Card, phone: &dyn crate::phone::Phone) -> bool {
        let r = self.region(phone);
        self.pass_of(c, &phone.language(), &r)
            .is_some_and(|p| p.is_flight())
    }

    /// Whether a reminder has come (0.20.4's `reminded_<key>`).
    pub fn reminded(&self, key: &str) -> bool {
        self.own.reminded.iter().any(|k| k == key)
    }

    /// A reminder came: it won't come again.
    pub fn set_reminded(&mut self, key: &str) {
        if !self.reminded(key) {
            self.own.reminded.push(key.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wallet::record::{Card, Incoming, ID};

    fn old_app() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        std::fs::create_dir_all(root.join("shared_prefs")).unwrap();
        std::fs::create_dir_all(root.join("files/wallet-files")).unwrap();
        std::fs::create_dir_all(root.join("files/wallet-bin")).unwrap();
        std::fs::write(
            root.join("shared_prefs/Prefs.xml"),
            "<map><boolean name=\"plenty_bold\" value=\"true\" /><boolean name=\"app_password_protection\" value=\"true\" /></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("shared_prefs/plenty_wallet.xml"),
            "<map><string name=\"sort\">name</string><string name=\"look\">list</string><boolean name=\"lock_ids\" value=\"true\" /><boolean name=\"ids_phone_only\" value=\"true\" /><string name=\"filter\">Fuel</string><set name=\"ids_made_local\"><string>id1</string></set><boolean name=\"reminded_expiry-c1-5\" value=\"true\" /><int name=\"flight_lead\" value=\"240\" /><string name=\"groups\">Shopping\nFuel</string></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("shared_prefs/plenty_connect_app.xml"),
            "<map><int name=\"sync_minutes\" value=\"60\" /><long name=\"last_sync\" value=\"5\" /><boolean name=\"send_wallet\" value=\"false\" /></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("shared_prefs/plenty_connect.xml"),
            "<map><string name=\"server\">abc</string></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("shared_prefs/plenty_connect_pull.xml"),
            "<map><long name=\"wallet\" value=\"77\" /></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("shared_prefs/plenty_backups_here.xml"),
            "<map><string name=\"every\">WEEKLY</string><string name=\"folder\">content://x/tree/primary%3AB</string></map>",
        )
        .unwrap();
        std::fs::write(
            root.join("files/wallet.json"),
            r#"[{"id":"c1","kind":"card","name":"FreshMart","number":"9300601482214","format":"EAN_13","front":"c1-front-1","rev":3,"dirty":false,"future":1},{"id":"id1","kind":"id","name":"Licence","local":true}]"#,
        )
        .unwrap();
        std::fs::write(root.join("files/wallet-files/c1-front-1"), b"jpeg").unwrap();
        std::fs::write(
            root.join("files/plenty_recycle_bin.json"),
            r#"[{"id":"b1","kind":"wallet","title":"Old card","at":1,"data":"{\"id\":\"x\",\"name\":\"Old card\"}"},{"id":"b2","kind":"note","at":2}]"#,
        )
        .unwrap();
        d
    }

    #[test]
    fn takes_over_0204_once_and_keeps_its_files() {
        let d = old_app();
        let files = d.path().join("files");
        let before = std::fs::read(files.join(STORE_FILE)).unwrap();
        let t = Wallet::open(Some(&files), 10);
        assert!(t.own.welcomed);
        assert!(t.shared.choices.bold);
        assert!(t.lock.on, "App lock carries over");
        assert_eq!(t.settings.sort, "name");
        assert_eq!(t.settings.look, "list");
        assert_eq!(t.settings.flight_lead, 240);
        assert_eq!(t.settings.groups, vec!["Shopping", "Fuel"]);
        assert!(t.settings.lock_ids && t.settings.ids_phone_only);
        assert!(t.store.ids_phone_only);
        assert_eq!(t.own.filter, "Fuel");
        assert_eq!(t.store.ids_made_local, vec!["id1"]);
        assert!(t.reminded("expiry-c1-5"));
        assert_eq!(t.own.sync_minutes, 60);
        assert!(!t.own.sends.cards && !t.own.sends.settings);
        assert_eq!(t.own.since, 77);
        assert_eq!(t.own.backup_every, "WEEKLY");
        assert!(t.own.backup_folder.is_some());
        assert_eq!(
            t.old_connect.get("server").and_then(Value::as_str),
            Some("abc")
        );
        assert_eq!(t.bin.len(), 1, "only Wallet's kind");
        assert_eq!(t.store.all().len(), 2);
        assert!(t.has_file("c1-front-1"));
        // 0.20.4's files stay where they were, untouched, and the new file is made
        assert!(d.path().join("shared_prefs/plenty_wallet.xml").exists());
        assert_eq!(std::fs::read(files.join(STORE_FILE)).unwrap(), before);
        assert!(files.join(APP_FILE).exists());
        // the second start reads the new file, and the join isn't taken over twice
        let again = Wallet::open(Some(&files), 20);
        assert_eq!(again.settings.sort, "name");
        assert_eq!(again.store.ids_made_local, vec!["id1"]);
        assert!(again.reminded("expiry-c1-5"));
        assert!(again.old_connect.is_empty());
    }

    #[test]
    fn a_new_phone_starts_fresh() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        let t = Wallet::open(Some(&files), 10);
        assert!(!t.own.welcomed);
        assert!(t.store.all().is_empty());
        assert!(t.settings.lock_ids, "ID cards are locked by default");
    }

    #[test]
    fn files_go_to_the_bin_and_come_back() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        let mut t = Wallet::open(Some(&files), 10);
        let mut c = Card::new("Gym", 1);
        c.id = "g1".into();
        let n = t.store.add_all(
            vec![Incoming {
                card: c,
                front: Some(b"front".to_vec()),
                back: None,
                pass: None,
            }],
            100,
        );
        assert_eq!(n, 1);
        assert!(t.save());
        let front = t.store.get("g1").unwrap().front.clone();
        assert!(t.has_file(&front));
        let exists = |n: &str| files.join(FILES_DIR).join(n).exists();
        let e = t.store.delete("g1", &exists).unwrap();
        let id = t.to_bin(e, 200).unwrap();
        assert!(t.save());
        assert!(!t.has_file(&front));
        assert!(files.join(BIN_DIR).join(&front).exists());
        let mut back = Wallet::open(Some(&files), 300);
        assert_eq!(back.bin.len(), 1);
        assert!(back.restore_from_bin(&id, 300));
        assert!(back.save());
        assert_eq!(back.store.get("g1").unwrap().front, front);
        assert!(back.has_file(&front));
    }

    #[test]
    fn the_bin_off_deletes_for_good_and_old_entries_go() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        std::fs::create_dir_all(&files).unwrap();
        let mut t = Wallet::open(Some(&files), 10);
        let mut c = Card::new("Licence", 1);
        c.kind = ID.into();
        t.store.put(c.clone());
        let e = t.store.delete(&c.id, &|_| false).unwrap();
        assert!(t.to_bin(e, 1).is_some());
        t.tidy_bin(1 + 31 * 86_400_000);
        assert!(t.bin.is_empty());
        t.shared.use_bin = false;
        let mut c2 = Card::new("Gym", 1);
        c2.id = "g2".into();
        t.store.put(c2);
        let e = t.store.delete("g2", &|_| false).unwrap();
        assert!(t.to_bin(e, 5).is_none());
    }
}
