//! Sync with another device and Sync through a folder for Wallet (0.20.4's `WalletSyncSource`), through Plenty
//! Core's runner (`plenty_sync::phone::runner`): your cards with their photos and passes, named by their SHA-256,
//! kept the same on your own devices without a server. A card keeps one id everywhere (its own), so Kotlin and Rust
//! phones pair both ways.
//!
//! Left out both ways (never sent, never deleted on the other device): ID cards while "Keep ID cards on this phone
//! only" is on, cards set to "This phone only", cards other people share with you, and everything while "Cards,
//! passes and tickets" is off under What this app sends.

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, MutexGuard};

use plenty_sync::phone::core::{FileRef, Records, Store as SyncStore};
use serde_json::{Map, Value};

use crate::keep::Wallet;

/// The app's key, as other phones know it.
pub const APP: &str = "wallet";
/// The background job that syncs with your other devices and the folder.
pub const JOB: &str = crate::phone::jobs::OTHER;

/// Wallet's records for the runner.
pub struct WalletRecords<'a> {
    /// What's kept.
    pub kept: &'a Mutex<Wallet>,
    /// Now (ms).
    pub now: i64,
    /// File hashes worked out in this sync (file name to hash).
    hashes: Mutex<HashMap<String, String>>,
    /// Something changed here.
    pub changed: Mutex<bool>,
}

impl<'a> WalletRecords<'a> {
    /// Wallet's records now.
    pub fn new(kept: &'a Mutex<Wallet>, now: i64) -> WalletRecords<'a> {
        WalletRecords {
            kept,
            now,
            hashes: Mutex::new(HashMap::new()),
            changed: Mutex::new(false),
        }
    }

    fn t(&self) -> MutexGuard<'_, Wallet> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn hash_in(&self, t: &Wallet, name: &str) -> Option<String> {
        let mut h = self.hashes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = h.get(name) {
            return Some(x.clone());
        }
        let x = plenty_sync::files::sha256_file(&t.file_path(name)?).ok()?;
        h.insert(name.to_string(), x.clone());
        Some(x)
    }

    fn mark(&self) {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Whether anything changed here.
    pub fn did_change(&self) -> bool {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SyncStore for WalletRecords<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        if collection != wallet::sync::COLLECTION {
            return Ok(Vec::new());
        }
        let t = self.t();
        let hash_of = |n: &str| self.hash_in(&t, n);
        Ok(wallet::phone::records(&t.store, &t.own.sends, &hash_of))
    }

    fn include(&self, _collection: &str, local: &str, data: &Map<String, Value>) -> bool {
        let t = self.t();
        wallet::phone::include(&t.store, &t.own.sends, local, data)
    }

    fn shared_id_of(&self, _c: &str, local: &str, _data: &Map<String, Value>) -> Option<String> {
        Some(local.to_string())
    }

    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        if collection != wallet::sync::COLLECTION {
            return Ok(None);
        }
        let mut t = self.t();
        if !t.own.sends.allows_data(data, t.store.ids_phone_only) {
            return Ok(None);
        }
        let files = t.files().map(|f| f.join(crate::keep::FILES_DIR));
        let hash_of = |n: &str| -> Option<String> {
            let p = files.as_ref()?.join(n);
            plenty_sync::files::sha256_file(&p).ok()
        };
        let id = wallet::phone::write(&mut t.store, local, data, &hash_of, self.now);
        if id.is_some() {
            self.mark();
            if !t.save() {
                return Err("Wallet couldn't save that card.".into());
            }
        }
        Ok(id)
    }

    fn delete(&self, collection: &str, local: &str) -> Result<(), String> {
        if collection != wallet::sync::COLLECTION {
            return Ok(());
        }
        let mut t = self.t();
        let dir = t.files().map(|f| f.join(crate::keep::FILES_DIR));
        let exists = |n: &str| dir.as_ref().is_some_and(|d| d.join(n).exists());
        if let Some(e) = wallet::phone::delete(&mut t.store, local, &exists) {
            t.to_bin(e, self.now);
            self.mark();
            t.save();
        }
        Ok(())
    }

    fn files(&self, _collection: &str, data: &Map<String, Value>) -> Vec<FileRef> {
        wallet::phone::files(data)
            .into_iter()
            .map(|(hash, t)| FileRef {
                hash,
                size: -1,
                name: t.to_string(),
            })
            .collect()
    }

    fn open_file(&self, _collection: &str, file: &FileRef) -> Option<Box<dyn Read>> {
        let t = self.t();
        let hash_of = |n: &str| self.hash_in(&t, n);
        let name = wallet::phone::open_file(&t.store, &t.own.sends, &file.hash, &hash_of)?;
        let f = std::fs::File::open(t.file_path(&name)?).ok()?;
        Some(Box::new(f))
    }

    fn save_file(&self, _collection: &str, file: &FileRef, path: &std::path::Path) -> bool {
        let Ok(meta) = std::fs::metadata(path) else {
            return false;
        };
        if meta.len() > wallet::phone::MAX_FILE {
            return false;
        }
        let Ok(bytes) = std::fs::read(path) else {
            return false;
        };
        let mut t = self.t();
        let ok = wallet::phone::save_file(&mut t.store, &file.hash, &bytes, self.now);
        if ok {
            self.mark();
            t.save();
        }
        ok
    }
}

/// Wallet's side of one sync with your other devices and the folder (Plenty Core's runner), for a background job
/// or Sync now, away from the screen. Afterwards, if anything changed here: saved, reminders planned again, the
/// widget, and Plenty Connect told.
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    phone: &dyn crate::phone::Phone,
    kept: &Mutex<Wallet>,
    keep: &plenty_sync::phone::keep::Keep,
    nearby: &dyn plenty_sync::phone::runner::Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn plenty_sync::phone::folder::Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    joined: bool,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    use plenty_sync::phone::runner::{self, App};
    let now = phone.now();
    let store = WalletRecords::new(kept, now);
    let app = App {
        app: APP,
        name,
        collections: vec![wallet::sync::COLLECTION.to_string()],
        store: &store,
        phone: true,
        folder: true,
        files: true,
    };
    let clock = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(now))
            .unwrap_or(now)
    };
    let ran = runner::run(
        keep,
        &app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        &clock,
    );
    if ran.changed > 0 || store.did_change() {
        let mut t = kept.lock().unwrap_or_else(|e| e.into_inner());
        t.save();
        crate::remind::replan(phone, &t);
        crate::widgets::changed(phone, &t);
        drop(t);
        if joined {
            phone.run_job(crate::phone::jobs::SYNC, true);
        }
    }
    phone.log(&format!(
        "other sync: {} changed{}",
        ran.changed,
        if ran.problem.is_some() {
            ", a problem"
        } else {
            ""
        }
    ));
    ran
}

/// The next background round, at the next whole interval on the clock (so paired devices meet), if anything is
/// set up.
pub fn schedule(
    phone: &dyn crate::phone::Phone,
    keep: &plenty_sync::phone::keep::Keep,
    minutes: i64,
) {
    if keep.is_set_up(phone.now()) {
        let ms = plenty_sync::phone::runner::delay_to_slot(phone.now(), minutes.max(15));
        phone.run_later(JOB, ms / 1000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wallet::record::{Card, Incoming, ID};

    fn wallet_in(dir: &std::path::Path) -> Wallet {
        let files = dir.join("files");
        std::fs::create_dir_all(&files).unwrap();
        Wallet::open(Some(&files), 1)
    }

    #[test]
    fn cards_and_their_files_go_to_the_other_device() {
        let a_dir = tempfile::tempdir().unwrap();
        let b_dir = tempfile::tempdir().unwrap();
        let mut a = wallet_in(a_dir.path());
        let mut c = Card::new("FreshMart", 1);
        c.id = "c1".into();
        a.store.add_all(
            vec![Incoming {
                card: c,
                front: Some(b"front photo".to_vec()),
                back: None,
                pass: None,
            }],
            5,
        );
        let mut id = Card::new("Licence", 1);
        id.kind = ID.into();
        a.store.put(id);
        a.settings.ids_phone_only = true;
        a.store.ids_phone_only = true;
        a.save();
        let a = Mutex::new(a);
        let b = Mutex::new(wallet_in(b_dir.path()));
        let ra = WalletRecords::new(&a, 10);
        let rb = WalletRecords::new(&b, 10);
        let recs = ra.records("wallet").unwrap();
        assert_eq!(recs.len(), 1, "the phone-only ID card stays out");
        let (id, data) = &recs[0];
        assert_eq!(id, "c1");
        let files = ra.files("wallet", data);
        assert_eq!(files.len(), 1);
        // the other device takes the card, then its photo
        assert_eq!(
            rb.write("wallet", None, data).unwrap().as_deref(),
            Some("c1")
        );
        let mut r = ra.open_file("wallet", &files[0]).unwrap();
        let mut bytes = Vec::new();
        r.read_to_end(&mut bytes).unwrap();
        let tmp = b_dir.path().join("incoming");
        std::fs::write(&tmp, &bytes).unwrap();
        assert!(rb.save_file("wallet", &files[0], &tmp));
        assert!(rb.did_change());
        let bt = b.lock().unwrap();
        let card = bt.store.get("c1").unwrap();
        assert!(bt.has_file(&card.front));
        drop(bt);
        // deleted on the other device: into the bin here
        rb.delete("wallet", "c1").unwrap();
        let bt = b.lock().unwrap();
        assert!(bt.store.get("c1").is_none());
        assert_eq!(bt.bin.len(), 1);
    }
}
