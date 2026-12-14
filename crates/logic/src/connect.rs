//! One round with Plenty Connect (protocol v1, collection `wallet`, 0.20.4's `WalletSync.syncOnce`): your own cards
//! from an old install taken back (the caller runs Plenty Core's restore first); ID cards ready to leave the server
//! swept; each card's photos and pass up as files first, then the cards in batches of 200; everyone else's changes
//! down; the photos and passes the cards here don't have yet; and an ID card that came down complete, off the server
//! straight away. The network is reached only through [`Server`], with the kept state locked only between calls.
//!
//! What this app sends ([`wallet::sync::Sends`]): "Cards, passes and tickets" off sends and takes no cards; a
//! switch turned back on starts the next pull from the beginning.

use std::sync::{Mutex, MutexGuard};

use plenty_model::record::Record;
use serde_json::Value;
use wallet::record::Card;
use wallet::sync::{self as rules, Answer};

use crate::keep::Wallet;
use crate::phone::Phone;

/// The server, as a round needs it (plenty-sync's `Client` on the phone, a fake in tests).
pub trait Server {
    /// A signed call.
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String>;
    /// Sends a file (`/api/v1/files`); the answer has its `hash`.
    fn upload(&self, path: &str, bytes: &[u8], mime: &str) -> Result<Value, String>;
    /// Fetches a file.
    fn download(&self, path: &str) -> Result<Vec<u8>, String>;
    /// Your person id.
    fn person(&self) -> Option<String>;
}

fn lock(kept: &Mutex<Wallet>) -> MutexGuard<'_, Wallet> {
    kept.lock().unwrap_or_else(|e| e.into_inner())
}

/// The most pages one pull takes (0.20.4's `MAX_PAGES`).
pub const MAX_PAGES: usize = 50;

fn send_cards(server: &dyn Server, kept: &Mutex<Wallet>) -> Result<Option<String>, String> {
    let to_send: Vec<Card> = lock(kept).store.to_send();
    let mut turned_down: Vec<(Card, String, Option<String>)> = Vec::new();
    let mut restart = false;
    for batch in to_send.chunks(rules::BATCH) {
        let Some(body) = rules::bodies(batch).into_iter().next() else {
            continue;
        };
        let answer = server.call("POST", "/api/v1/sync", Some(&body))?;
        let results = answer
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut t = lock(kept);
        for (c, res) in batch.iter().zip(results.iter()) {
            match rules::read_answer(res, c) {
                Answer::Kept(rev) => t.store.mark_sent(&c.id, rev, c),
                Answer::Refused => {
                    t.store.refused(&c.id);
                    restart = true;
                }
                Answer::Conflict => {}
                Answer::Problem(code, msg) => turned_down.push((c.clone(), code, msg)),
            }
        }
    }
    if restart {
        lock(kept).own.since = 0;
    }
    Ok(rules::refusals(&turned_down))
}

fn pull(server: &dyn Server, kept: &Mutex<Wallet>, now: i64) -> Result<(), String> {
    let me = server.person();
    for _ in 0..MAX_PAGES {
        let since = lock(kept).own.since;
        let answer = server.call(
            "GET",
            &format!(
                "/api/v1/sync?c={}&since={since}&limit=1000",
                rules::COLLECTION
            ),
            None,
        )?;
        let changes = answer
            .get("changes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut t = lock(kept);
        let sends = t.own.sends;
        let phone_only = t.store.ids_phone_only;
        let dir = t.files().map(|f| f.join(crate::keep::FILES_DIR));
        let exists = |n: &str| dir.as_ref().is_some_and(|d| d.join(n).exists());
        let mut binned = Vec::new();
        for ch in &changes {
            let Some(p) = rules::read_change(ch, me.as_deref()) else {
                continue;
            };
            if let Some(d) = &p.data {
                if !sends.allows_data(d, phone_only) {
                    continue;
                }
            }
            if let Some(e) = t.store.from_server(
                &p.id,
                p.rev,
                p.deleted,
                &p.owner,
                p.data.as_ref(),
                &p.share,
                now,
                &exists,
            ) {
                binned.push(e);
            }
        }
        for e in binned {
            t.to_bin(e, now);
        }
        let until = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
        t.own.since = until;
        let more = answer.get("more").and_then(Value::as_bool) == Some(true) && until > since;
        t.save();
        if !more {
            return Ok(());
        }
    }
    Ok(())
}

/// One whole round. Returns the cards the server turned down, in words (the rest still went). The caller notes
/// when it finished; reminders and the widget follow.
pub fn round(
    phone: &dyn Phone,
    server: &dyn Server,
    kept: &Mutex<Wallet>,
) -> Result<Option<String>, String> {
    let now = phone.now();
    {
        let mut t = lock(kept);
        t.own.person = server.person();
        if !t.own.sends.cards {
            return Ok(None);
        }
        // Keep ID cards on this phone only: ID cards whose files are all here come off the server in this round
        t.store.sweep_ids_phone_only();
    }
    // 1. files first, so each card can name them (never for a card kept on this phone)
    let ups = lock(kept).store.files_to_upload();
    for (id, what, local) in ups {
        let Some(bytes) = lock(kept).read_file(&local) else {
            continue;
        };
        let answer = server.upload("/api/v1/files", &bytes, rules::mime(what))?;
        let hash = answer
            .get("hash")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(h) = hash {
            let mut t = lock(kept);
            match what {
                "front" => t.store.set_hashes(&id, Some(h), None, None),
                "back" => t.store.set_hashes(&id, None, Some(h), None),
                _ => t.store.set_hashes(&id, None, None, Some(h)),
            }
        }
    }
    // 2. the cards
    let mut problem = send_cards(server, kept)?;
    // 3. from your other devices and the household
    pull(server, kept, now)?;
    // 4. the photos and passes the cards here don't have yet
    let downs = lock(kept).store.files_to_download();
    for (id, what, hash) in downs {
        if !wallet::phone::is_hash(&hash) {
            continue;
        }
        if let Ok(bytes) = server.download(&format!("/api/v1/files/{hash}")) {
            if bytes.len() as u64 <= wallet::phone::MAX_FILE {
                lock(kept).store.got_file(&id, what, bytes, now);
            }
        }
    }
    // an ID card that came down complete: off the server straight away
    let swept = lock(kept).store.sweep_ids_phone_only();
    if swept {
        problem = send_cards(server, kept)?.or(problem);
    }
    let mut t = lock(kept);
    t.save();
    Ok(problem)
}

/// Left the server (Leave, or Leave the server for every app): your cards stay as your own, sent again on joining.
pub fn left(t: &mut Wallet) {
    t.store.forget_server();
    t.own.since = 0;
    t.own.person = None;
    t.own.last_sync = 0;
    t.own.last_problem = None;
    t.save();
}

/// A switch under What this app sends: one turned back on starts the next pull from the beginning.
pub fn set_sends(t: &mut Wallet, kind: &str, on: bool) {
    let Some(k) = rules::SendKind::ALL.into_iter().find(|k| k.key() == kind) else {
        return;
    };
    let was = t.own.sends.is_on(k);
    t.own.sends.set(k, on);
    if on && !was {
        t.own.since = 0;
    }
    t.save_app();
}

/// Your cards from an old install of Wallet or an old phone, taken back once (plenty-sync's `restore`, 0.20.4's
/// `WalletRestore`): each moves to this install's name and is never doubled.
pub struct Restorer<'a> {
    /// What's kept.
    pub kept: &'a Mutex<Wallet>,
    /// This install's record id start.
    pub prefix: String,
    /// The engine's restore (which cards were renamed).
    pub restore: Mutex<wallet::phone::Restore>,
    /// Now (ms).
    pub now: i64,
}

impl plenty_model::source::RestoreApp for Restorer<'_> {
    fn restore_collections(&self) -> Vec<String> {
        vec![rules::COLLECTION.into()]
    }

    fn is_here(&self, record: &Record, _local_id: &str) -> bool {
        lock(self.kept).store.raw(&record.id).is_some()
    }

    fn restore(&self, record: &Record) -> Option<String> {
        let d = record.data.as_object()?;
        let mut t = lock(self.kept);
        let mut r = self.restore.lock().unwrap_or_else(|e| e.into_inner());
        r.restore(
            &mut t.store,
            &self.prefix,
            &record.id,
            record.rev,
            &record.share,
            d,
            self.now,
        )
    }

    fn moved(&self, _collection: &str, _id: &str, _rev: i64) {}

    fn discard(&self, _record: &Record, local_id: &str) {
        let mut t = lock(self.kept);
        let mut r = self.restore.lock().unwrap_or_else(|e| e.into_inner());
        r.discard(&mut t.store, &self.prefix, local_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use serde_json::json;
    use std::cell::RefCell;
    use wallet::record::ID;

    struct FakeServer {
        sent: RefCell<Vec<Value>>,
        uploads: RefCell<usize>,
        pulls: RefCell<Vec<Value>>,
    }

    impl Server for FakeServer {
        fn call(&self, method: &str, _path: &str, body: Option<&Value>) -> Result<Value, String> {
            if method == "GET" {
                let mut p = self.pulls.borrow_mut();
                return Ok(if p.is_empty() {
                    json!({"changes": [], "until": 9, "more": false})
                } else {
                    p.remove(0)
                });
            }
            let b = body.cloned().unwrap_or(Value::Null);
            let n = b["changes"].as_array().map_or(0, Vec::len);
            self.sent.borrow_mut().push(b);
            Ok(
                json!({"results": (0..n).map(|i| json!({"ok": true, "rev": 10 + i})).collect::<Vec<_>>()}),
            )
        }
        fn upload(&self, _path: &str, _bytes: &[u8], _mime: &str) -> Result<Value, String> {
            *self.uploads.borrow_mut() += 1;
            Ok(json!({"hash": "h".repeat(43)}))
        }
        fn download(&self, _path: &str) -> Result<Vec<u8>, String> {
            Ok(b"picture".to_vec())
        }
        fn person(&self) -> Option<String> {
            Some("me".into())
        }
    }

    fn server(pulls: Vec<Value>) -> FakeServer {
        FakeServer {
            sent: RefCell::new(Vec::new()),
            uploads: RefCell::new(0),
            pulls: RefCell::new(pulls),
        }
    }

    #[test]
    fn a_round_sends_ids_private_and_takes_the_households() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut c = Card::new("FreshMart", 1);
        c.id = "c1".into();
        c.share = "household:view".into();
        t.store.put(c);
        let mut id = Card::new("Licence", 1);
        id.id = "i1".into();
        id.kind = ID.into();
        id.share = "household:edit".into();
        t.store.put(id);
        let kept = Mutex::new(t);
        let theirs = json!({"changes": [{"id": "x1", "rev": 4, "owner": "mum", "share": "household:view", "data": {"kind": "card", "name": "Library", "front": "f".repeat(43)}}], "until": 20, "more": false});
        let s = server(vec![theirs]);
        let problem = round(&p, &s, &kept).unwrap();
        assert!(problem.is_none());
        let sent = s.sent.borrow();
        let changes = sent[0]["changes"].as_array().unwrap();
        let idc = changes.iter().find(|c| c["id"] == "i1").unwrap();
        assert_eq!(idc["share"], "private", "ID cards are never shared");
        let t = kept.lock().unwrap();
        assert!(!t.store.get("c1").unwrap().dirty);
        let lib = t.store.get("x1").unwrap();
        assert_eq!(lib.owner, "mum");
        assert!(!lib.front.is_empty(), "its photo came down");
        assert_eq!(t.own.since, 20);
    }

    #[test]
    fn nothing_when_cards_are_turned_off_and_a_switch_back_on_starts_again() {
        let p = Fake::new();
        let mut t = Wallet::default();
        t.store.put(Card::new("Gym", 1));
        t.own.since = 50;
        set_sends(&mut t, "cards", false);
        let kept = Mutex::new(t);
        let s = server(Vec::new());
        round(&p, &s, &kept).unwrap();
        assert!(s.sent.borrow().is_empty());
        let mut t = kept.lock().unwrap();
        set_sends(&mut t, "cards", true);
        assert_eq!(t.own.since, 0);
        left(&mut t);
        assert!(t.store.all().iter().all(|c| c.rev == 0 && c.dirty));
    }
}
