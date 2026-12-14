//! Your wallet on this phone (0.20.4's `WalletStore`): every card in the order they were added, each change marked
//! for Plenty Connect, deleting into the bin with its files, and every rule 0.20.4's sync keeps (ID cards private
//! and, with "Keep ID cards on this phone only", made phone-only once their files are here; cards kept on this
//! phone untouched by the server; changes not yet sent winning). Files stay outside the engine: the store names
//! them and says what to write, move and delete ([`FileOp`]).

use serde_json::{Map, Value};

use crate::record::{Card, Incoming, PRIVATE};

/// The bin's kind for Wallet's entries (kept, so old entries can be brought back).
pub const BIN_KIND: &str = "wallet";
/// How long the bin keeps a card (days).
pub const BIN_DAYS: i64 = 30;
/// A file no card uses is tidied away once it's this old (ms): one being saved right now is left alone.
pub const TIDY_AFTER_MS: i64 = 60 * 60 * 1000;

/// Something to do to the files beside the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOp {
    /// Write a new file in `wallet-files/`.
    Write(String, Vec<u8>),
    /// Delete a file from `wallet-files/`.
    Delete(String),
    /// Move a file from `wallet-files/` into `wallet-bin/`.
    ToBin(String),
    /// Move a file back from `wallet-bin/` into `wallet-files/`.
    FromBin(String),
}

/// A card going into the shared bin (kind [`BIN_KIND`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinEntry {
    /// Its name.
    pub name: String,
    /// Its kind in words ("Card", "Pass or ticket", "ID card").
    pub kind_words: String,
    /// The card as JSON, its files named as they are in `wallet-bin/`.
    pub data: String,
}

/// The cards on this phone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Store {
    items: Vec<Card>,
    /// "Keep ID cards on this phone only" (`ids_phone_only`).
    pub ids_phone_only: bool,
    /// The ID cards that setting made phone-only (`ids_made_local`, this phone's own).
    pub ids_made_local: Vec<String>,
    ops: Vec<FileOp>,
}

/// Base 36, as Java's `Long.toString(n, 36)`.
fn base36(n: i64) -> String {
    let neg = n < 0;
    let mut v = n.unsigned_abs();
    if v == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while v > 0 {
        let d = u8::try_from(v % 36).unwrap_or(0);
        out.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        v /= 36;
    }
    if neg {
        out.push(b'-');
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// A file name is safe: one name, no folders.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && name != "." && name != ".."
}

impl Store {
    /// An empty wallet.
    pub fn new() -> Store {
        Store::default()
    }

    /// The list file (`files/wallet.json`, a JSON array of cards); a broken file is an empty wallet, a card that
    /// can't be read is left out.
    pub fn load(text: &str, now: i64) -> Store {
        let mut s = Store::new();
        if let Ok(Value::Array(a)) = serde_json::from_str::<Value>(text) {
            for e in a {
                if let Some(o) = e.as_object() {
                    let c = Card::from_json(o, None, now);
                    s.set(c);
                }
            }
        }
        s
    }

    /// The list file, as 0.20.4 wrote it (kotlinx's compact JSON).
    pub fn save_text(&self) -> String {
        let list: Vec<Value> = self
            .items
            .iter()
            .map(|c| Value::Object(c.to_json(true)))
            .collect();
        serde_json::to_string(&Value::Array(list)).unwrap_or_else(|_| "[]".into())
    }

    /// The file changes waiting, in order (taken: each is given once).
    pub fn take_file_ops(&mut self) -> Vec<FileOp> {
        std::mem::take(&mut self.ops)
    }

    fn set(&mut self, c: Card) {
        match self.items.iter_mut().find(|i| i.id == c.id) {
            Some(i) => *i = c,
            None => self.items.push(c),
        }
    }

    fn remove(&mut self, id: &str) {
        self.items.retain(|i| i.id != id);
    }

    /// Every card, deleted ones too, in the order added.
    pub fn all_raw(&self) -> &[Card] {
        &self.items
    }

    /// A card, deleted or not.
    pub fn raw(&self, id: &str) -> Option<&Card> {
        self.items.iter().find(|i| i.id == id)
    }

    /// A card you can see.
    pub fn get(&self, id: &str) -> Option<&Card> {
        self.raw(id).filter(|c| !c.deleted)
    }

    /// Everything you can see, most used first: starred above the rest, then by uses, last opened, name.
    pub fn all(&self) -> Vec<&Card> {
        let mut v: Vec<&Card> = self.items.iter().filter(|c| !c.deleted).collect();
        v.sort_by(|a, b| {
            b.starred
                .cmp(&a.starred)
                .then(b.uses.cmp(&a.uses))
                .then(b.used.cmp(&a.used))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        v
    }

    /// The groups: yours in the order you made them (the `groups` setting), then any a card has.
    pub fn groups(&self, setting: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let used = self
            .all()
            .into_iter()
            .map(|c| c.group.clone())
            .filter(|g| !g.is_empty());
        for g in setting.iter().cloned().chain(used) {
            if !out.contains(&g) {
                out.push(g);
            }
        }
        out
    }

    /// Every photo and pass the card names on the server is on the phone too.
    fn all_files_here(c: &Card) -> bool {
        [
            (&c.front, &c.front_hash),
            (&c.back, &c.back_hash),
            (&c.pass, &c.pass_hash),
        ]
        .iter()
        .all(|(local, hash)| hash.is_empty() || !local.is_empty())
    }

    /// Saves a card you changed (0.20.4's `put`): marked to send, never deleted, an ID card always private. With
    /// "Keep ID cards on this phone only", an ID card of yours becomes phone-only once its files are all here; a
    /// card kept on this phone loses its server hashes (its files go up again if it's shared later).
    pub fn put(&mut self, given: Card) {
        let forced = self.ids_phone_only
            && given.is_id()
            && given.is_mine()
            && !given.local
            && Store::all_files_here(&given);
        if forced && !self.ids_made_local.contains(&given.id) {
            self.ids_made_local.push(given.id.clone());
        }
        let mut c = given;
        if forced {
            c.local = true;
        }
        if c.local {
            c.front_hash.clear();
            c.back_hash.clear();
            c.pass_hash.clear();
        }
        c.dirty = true;
        c.deleted = false;
        if c.is_id() {
            c.share = PRIVATE.into();
        }
        self.set(c);
    }

    /// You opened it: it moves up the list. (Not a change to send.)
    pub fn used(&mut self, id: &str, now: i64) {
        if let Some(c) = self.items.iter_mut().find(|i| i.id == id) {
            c.used = now;
            c.uses += 1;
        }
    }

    /// The name for a new picture or pass of `id` (0.20.4's `<id>-<what>-<time in base 36>`).
    pub fn file_name(id: &str, what: &str, now: i64) -> String {
        format!("{id}-{what}-{}", base36(now))
    }

    /// Saves a picture or pass for `id` and gives its name.
    pub fn save_file(&mut self, id: &str, what: &str, bytes: Vec<u8>, now: i64) -> String {
        let name = Store::file_name(id, what, now);
        self.ops.push(FileOp::Write(name.clone(), bytes));
        name
    }

    /// A file nothing points at any more: deleted.
    pub fn drop_file(&mut self, name: &str) {
        if name.is_empty() {
            return;
        }
        let used = self
            .items
            .iter()
            .any(|i| i.front == name || i.back == name || i.pass == name);
        if !used && safe_name(name) {
            self.ops.push(FileOp::Delete(name.to_string()));
        }
    }

    /// Cards from a file, added beside what's here (0.20.4's `addAll`): the same card twice (same name, number and
    /// kind, and a pass only if the one here has one) is skipped; an id already here gets a new one. How many
    /// were added.
    pub fn add_all(&mut self, incoming: Vec<Incoming>, now: i64) -> usize {
        let mut n = 0;
        for inc in incoming {
            let base = inc.card;
            let same = self.all().iter().any(|i| {
                i.name == base.name
                    && i.number == base.number
                    && i.kind == base.kind
                    && (base.pass.is_empty() || !i.pass.is_empty())
            });
            if same {
                continue;
            }
            let id = if self.raw(&base.id).is_none() {
                base.id.clone()
            } else {
                crate::record::new_id()
            };
            let mut c = base;
            c.id = id.clone();
            c.front = inc
                .front
                .map(|b| self.save_file(&id, "front", b, now))
                .unwrap_or_default();
            c.back = inc
                .back
                .map(|b| self.save_file(&id, "back", b, now))
                .unwrap_or_default();
            c.pass = inc
                .pass
                .map(|b| self.save_file(&id, "pass", b, now))
                .unwrap_or_default();
            c.front_hash.clear();
            c.back_hash.clear();
            c.pass_hash.clear();
            c.owner.clear();
            c.rev = 0;
            c.dirty = true;
            c.deleted = false;
            self.set(c);
            n += 1;
        }
        n
    }

    /// The bin's copy of a card: its files moved into the bin when they're there (`exists`), named in the copy.
    fn bin_entry(&mut self, c: &Card, exists: &dyn Fn(&str) -> bool) -> BinEntry {
        let mut o: Map<String, Value> = c.to_json(false);
        for (k, f) in [
            ("frontFile", &c.front),
            ("backFile", &c.back),
            ("passFile", &c.pass),
        ] {
            if !f.is_empty() && safe_name(f) && exists(f) {
                self.ops.push(FileOp::ToBin(f.clone()));
                o.insert(k.into(), Value::from(f.as_str()));
            } else {
                o.insert(k.into(), Value::from(""));
            }
        }
        BinEntry {
            name: c.name.clone(),
            kind_words: c.kind_words(),
            data: Value::Object(o).to_string(),
        }
    }

    /// Delete: into the bin for 30 days with its files. One the server has (and yours) waits to tell it.
    pub fn delete(&mut self, id: &str, exists: &dyn Fn(&str) -> bool) -> Option<BinEntry> {
        let c = self.get(id)?.clone();
        let entry = self.bin_entry(&c, exists);
        if c.rev == 0 || !c.is_mine() {
            self.remove(id);
        } else {
            let mut t = c;
            t.dirty = true;
            t.deleted = true;
            t.front.clear();
            t.back.clear();
            t.pass.clear();
            self.set(t);
        }
        Some(entry)
    }

    /// Into the bin and off this phone without telling the server (it's gone there already).
    fn move_to_bin_only(&mut self, c: &Card, exists: &dyn Fn(&str) -> bool) -> BinEntry {
        let mut kept = c.clone();
        kept.rev = 0;
        kept.front_hash.clear();
        kept.back_hash.clear();
        kept.pass_hash.clear();
        let entry = self.bin_entry(&kept, exists);
        self.remove(&c.id);
        entry
    }

    /// Bring it back from the bin: its files come back too, and it's yours and new to the server.
    pub fn restore_from_bin(&mut self, data: &str, now: i64) -> bool {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(data) else {
            return false;
        };
        let mut c = Card::from_json(&o, None, now);
        for f in [&c.front, &c.back, &c.pass] {
            if !f.is_empty() && safe_name(f) {
                self.ops.push(FileOp::FromBin(f.clone()));
            }
        }
        c.rev = 0;
        c.owner.clear();
        c.front_hash.clear();
        c.back_hash.clear();
        c.pass_hash.clear();
        self.put(c);
        true
    }

    /// The bin's files no entry names any more (`entries`: the data of the bin's Wallet entries).
    pub fn bin_files_to_tidy(entries: &[String], bin_files: &[String]) -> Vec<String> {
        let wanted: Vec<String> = entries
            .iter()
            .filter_map(|d| serde_json::from_str::<Value>(d).ok())
            .flat_map(|v| {
                ["frontFile", "backFile", "passFile"]
                    .iter()
                    .filter_map(|k| v.get(*k).and_then(crate::json::content))
                    .collect::<Vec<_>>()
            })
            .collect();
        bin_files
            .iter()
            .filter(|f| !wanted.contains(f))
            .cloned()
            .collect()
    }

    /// The card files no card uses, older than an hour (`files`: name and when it was last changed, ms).
    pub fn files_to_tidy(&self, files: &[(String, i64)], now: i64) -> Vec<String> {
        files
            .iter()
            .filter(|(n, at)| {
                now - at > TIDY_AFTER_MS
                    && !self
                        .items
                        .iter()
                        .any(|i| i.front == *n || i.back == *n || i.pass == *n)
            })
            .map(|(n, _)| n.clone())
            .collect()
    }

    // ---------------------------------------------------------------- Plenty Connect

    /// The hashes the server gave a card's files.
    pub fn set_hashes(
        &mut self,
        id: &str,
        front: Option<String>,
        back: Option<String>,
        pass: Option<String>,
    ) {
        if let Some(c) = self.items.iter_mut().find(|i| i.id == id) {
            if let Some(f) = front {
                c.front_hash = f;
            }
            if let Some(b) = back {
                c.back_hash = b;
            }
            if let Some(p) = pass {
                c.pass_hash = p;
            }
        }
    }

    /// The server kept a change at `rev`. A delete is done; a card changed again while on its way is sent again.
    pub fn mark_sent(&mut self, id: &str, rev: i64, sent_while: &Card) {
        let Some(now) = self.raw(id).cloned() else {
            return;
        };
        if now.deleted {
            self.remove(id);
            return;
        }
        let same = {
            let mut a = now.clone();
            let mut b = sent_while.clone();
            a.rev = 0;
            b.rev = 0;
            a.dirty = true;
            b.dirty = true;
            a == b
        };
        let mut c = now;
        c.rev = rev;
        if same {
            c.dirty = false;
        }
        self.set(c);
    }

    /// A card from your other phones or the household, or a change to one (0.20.4's `fromServer`). An ID card of
    /// yours taken off the server by another phone goes to the bin here (the entry is given back); a card kept on
    /// this phone is never touched; a change waiting here wins; files the server still names are kept.
    #[allow(clippy::too_many_arguments)]
    pub fn from_server(
        &mut self,
        id: &str,
        rev: i64,
        deleted: bool,
        owner: &str,
        data: Option<&Map<String, Value>>,
        share: &str,
        now: i64,
        exists: &dyn Fn(&str) -> bool,
    ) -> Option<BinEntry> {
        let gone = deleted || data.is_none();
        let here = self.raw(id).cloned();
        if let Some(h) = &here {
            if gone && h.is_id() && h.is_mine() && !h.local && !h.dirty && !h.deleted {
                return Some(self.move_to_bin_only(h, exists));
            }
            if h.local {
                return None;
            }
        }
        let Some(data) = data.filter(|_| !deleted) else {
            if let Some(h) = here {
                for f in [&h.front, &h.back, &h.pass] {
                    if !f.is_empty() && safe_name(f) {
                        self.ops.push(FileOp::Delete(f.clone()));
                    }
                }
                self.remove(id);
            }
            return None;
        };
        if let Some(h) = &here {
            if h.dirty && !h.deleted {
                let mut c = h.clone();
                c.rev = rev.max(h.rev);
                self.set(c);
                return None;
            }
        }
        let incoming = Card::from_json(data, Some(id), now);
        let keep = |local: &str, local_hash: &str, hash: &str| {
            if !local.is_empty() && local_hash == hash && !hash.is_empty() {
                local.to_string()
            } else {
                String::new()
            }
        };
        let (front, back, pass) = match &here {
            Some(h) => (
                keep(&h.front, &h.front_hash, &incoming.front_hash),
                keep(&h.back, &h.back_hash, &incoming.back_hash),
                keep(&h.pass, &h.pass_hash, &incoming.pass_hash),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        if let Some(h) = &here {
            for (old, kept) in [(&h.front, &front), (&h.back, &back), (&h.pass, &pass)] {
                if !old.is_empty() && old != kept && safe_name(old) {
                    self.ops.push(FileOp::Delete(old.clone()));
                }
            }
        }
        let mut c = incoming;
        c.front = front;
        c.back = back;
        c.pass = pass;
        c.owner = owner.into();
        c.share = share.into();
        c.local = false;
        c.used = here.as_ref().map(|h| h.used).unwrap_or(0);
        c.uses = here.as_ref().map(|h| h.uses).unwrap_or(0);
        c.rev = rev;
        c.dirty = false;
        self.set(c);
        None
    }

    /// A card of yours taken back from an old install or phone, made from the server's copy (its files come down
    /// in the sync). Never over a card already here.
    pub fn restored(
        &mut self,
        id: &str,
        rev: i64,
        share: &str,
        data: &Map<String, Value>,
        now: i64,
    ) {
        if self.raw(id).is_some() {
            return;
        }
        let mut c = Card::from_json(data, Some(id), now);
        c.front.clear();
        c.back.clear();
        c.pass.clear();
        c.owner.clear();
        c.share = if c.is_id() {
            PRIVATE.into()
        } else {
            share.into()
        };
        c.local = false;
        c.rev = rev;
        c.dirty = false;
        c.deleted = false;
        self.items.push(c);
    }

    /// A card renamed on the server (taken over by this install): the same card, files and uses kept, in its place.
    pub fn rekey(&mut self, from: &str, to: &str) -> bool {
        if self.raw(from).is_none() || self.raw(to).is_some() {
            return false;
        }
        if let Some(c) = self.items.iter_mut().find(|i| i.id == from) {
            c.id = to.into();
        }
        true
    }

    /// A card [`Store::restored`] made, taken off again (the server said no to the move), if nothing's changed it.
    pub fn forget_restored(&mut self, id: &str) {
        let Some(c) = self.raw(id).cloned() else {
            return;
        };
        if c.dirty || !c.is_mine() {
            return;
        }
        for f in [&c.front, &c.back, &c.pass] {
            if !f.is_empty() && safe_name(f) {
                self.ops.push(FileOp::Delete(f.clone()));
            }
        }
        self.remove(id);
    }

    /// A file fetched from the server for a card's `what` ("front", "back" or "pass").
    pub fn got_file(&mut self, id: &str, what: &str, bytes: Vec<u8>, now: i64) {
        if self.raw(id).is_none() {
            return;
        }
        let name = self.save_file(id, what, bytes, now);
        if let Some(c) = self.items.iter_mut().find(|i| i.id == id) {
            match what {
                "front" => c.front = name,
                "back" => c.back = name,
                _ => c.pass = name,
            }
        }
    }

    /// A photo or pass from your other phone or a sync folder, for every card of yours waiting for the file with
    /// this hash; its hash is cleared so Plenty Connect gets a copy at the next sync. Whether a card took it.
    pub fn synced_file(&mut self, hash: &str, bytes: &[u8], now: i64) -> bool {
        let waiting: Vec<(String, &'static str)> = self
            .items
            .iter()
            .filter(|i| !i.deleted)
            .flat_map(|i| {
                let mut w = Vec::new();
                if i.front.is_empty() && i.front_hash == hash {
                    w.push((i.id.clone(), "front"));
                }
                if i.back.is_empty() && i.back_hash == hash {
                    w.push((i.id.clone(), "back"));
                }
                if i.pass.is_empty() && i.pass_hash == hash {
                    w.push((i.id.clone(), "pass"));
                }
                w
            })
            .collect();
        if waiting.is_empty() {
            return false;
        }
        for (id, what) in waiting {
            let name = self.save_file(&id, what, bytes.to_vec(), now);
            if let Some(c) = self.items.iter_mut().find(|i| i.id == id) {
                match what {
                    "front" => {
                        c.front = name;
                        c.front_hash.clear();
                    }
                    "back" => {
                        c.back = name;
                        c.back_hash.clear();
                    }
                    _ => {
                        c.pass = name;
                        c.pass_hash.clear();
                    }
                }
                c.dirty = true;
            }
        }
        true
    }

    fn ids_still_on_server(&self) -> Vec<Card> {
        self.items
            .iter()
            .filter(|c| c.is_id() && c.is_mine() && !c.local && !c.deleted)
            .cloned()
            .collect()
    }

    /// "Keep ID cards on this phone only" turned on or off. On: every ID card of yours becomes phone-only (the next
    /// sync takes it off the server). Off: the ones the setting made phone-only go back on your account; one you
    /// set to this phone yourself stays.
    pub fn apply_ids_phone_only(&mut self, on: bool) {
        self.ids_phone_only = on;
        if on {
            for c in self.ids_still_on_server() {
                self.put(c);
            }
        } else {
            let made = std::mem::take(&mut self.ids_made_local);
            let back: Vec<Card> = self
                .items
                .iter()
                .filter(|c| made.contains(&c.id) && c.local && !c.deleted)
                .cloned()
                .collect();
            for mut c in back {
                c.local = false;
                self.put(c);
            }
        }
    }

    /// With phone-only on: an ID card of yours that came from the server is made phone-only once its files are all
    /// here. Whether any changed.
    pub fn sweep_ids_phone_only(&mut self) -> bool {
        if !self.ids_phone_only {
            return false;
        }
        let ready: Vec<Card> = self
            .ids_still_on_server()
            .into_iter()
            .filter(Store::all_files_here)
            .collect();
        let any = !ready.is_empty();
        for c in ready {
            self.put(c);
        }
        any
    }

    /// Where a card of yours is kept and who it's shared with (an ID card, or one on this phone, is private).
    pub fn set_place(&mut self, id: &str, share: &str, local: bool) {
        let Some(mut c) = self.get(id).cloned() else {
            return;
        };
        c.share = if c.is_id() || local {
            PRIVATE.into()
        } else {
            share.into()
        };
        c.local = local;
        self.put(c);
    }

    /// A change to someone else's card was turned down (view only): the server's copy comes back.
    pub fn refused(&mut self, id: &str) {
        if let Some(c) = self.items.iter_mut().find(|i| i.id == id) {
            c.dirty = false;
        }
    }

    /// Left Plenty Connect: others' cards and deletes go, yours are new to a server again.
    pub fn forget_server(&mut self) {
        self.items.retain(|c| !c.deleted && c.is_mine());
        for c in &mut self.items {
            c.rev = 0;
            c.dirty = true;
            c.front_hash.clear();
            c.back_hash.clear();
            c.pass_hash.clear();
        }
    }

    /// The changes to send: every card changed here, except one kept on this phone the server never had.
    pub fn to_send(&self) -> Vec<Card> {
        self.items
            .iter()
            .filter(|c| c.dirty && !(c.local && c.rev == 0))
            .cloned()
            .collect()
    }

    /// The files to upload first (card id, "front"/"back"/"pass", file name): changed cards, not deleted and not
    /// kept on this phone, whose file has no hash yet.
    pub fn files_to_upload(&self) -> Vec<(String, &'static str, String)> {
        self.items
            .iter()
            .filter(|c| c.dirty && !c.deleted && !c.local)
            .flat_map(|c| {
                [
                    ("front", &c.front, &c.front_hash),
                    ("back", &c.back, &c.back_hash),
                    ("pass", &c.pass, &c.pass_hash),
                ]
                .into_iter()
                .filter(|(_, local, hash)| !local.is_empty() && hash.is_empty())
                .map(|(w, local, _)| (c.id.clone(), w, local.clone()))
                .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The files to fetch (card id, "front"/"back"/"pass", hash): named by the server, not on the phone yet.
    pub fn files_to_download(&self) -> Vec<(String, &'static str, String)> {
        self.all()
            .into_iter()
            .flat_map(|c| {
                [
                    ("front", &c.front, &c.front_hash),
                    ("back", &c.back, &c.back_hash),
                    ("pass", &c.pass, &c.pass_hash),
                ]
                .into_iter()
                .filter(|(_, local, hash)| local.is_empty() && !hash.is_empty())
                .map(|(w, _, hash)| (c.id.clone(), w, hash.clone()))
                .collect::<Vec<_>>()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{ID, PASS};
    use serde_json::json;

    fn card(id: &str, name: &str) -> Card {
        let mut c = Card::new(name, 0);
        c.id = id.into();
        c
    }

    fn yes(_: &str) -> bool {
        true
    }

    #[test]
    fn order_and_groups() {
        let mut s = Store::new();
        let mut a = card("a", "beta");
        a.uses = 2;
        let mut b = card("b", "Alpha");
        b.starred = true;
        let mut c = card("c", "alpha2");
        c.uses = 2;
        c.used = 9;
        c.group = "Fuel".into();
        for x in [a, b, c] {
            s.put(x);
        }
        let names: Vec<&str> = s.all().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "alpha2", "beta"]);
        assert_eq!(
            s.groups(&["Shopping".into(), "Tickets".into()]),
            ["Shopping", "Tickets", "Fuel"]
        );
        s.used("a", 50);
        assert_eq!(s.get("a").unwrap().uses, 3);
        assert_eq!(s.all()[1].name, "beta");
    }

    #[test]
    fn put_rules() {
        let mut s = Store::new();
        let mut id = card("i", "Licence");
        id.kind = ID.into();
        id.share = "household".into();
        id.dirty = false;
        s.put(id.clone());
        let got = s.get("i").unwrap();
        assert_eq!(
            (got.share.as_str(), got.dirty, got.local),
            (PRIVATE, true, false)
        );
        // phone-only on: made local, remembered; waits while a photo is still to come
        s.ids_phone_only = true;
        let mut waiting = id.clone();
        waiting.id = "w".into();
        waiting.front_hash = "h".into();
        s.put(waiting);
        assert!(!s.get("w").unwrap().local);
        s.put(id);
        assert!(s.get("i").unwrap().local);
        assert_eq!(s.ids_made_local, ["i"]);
        let mut kept = card("k", "Kept");
        kept.local = true;
        kept.front_hash = "h".into();
        s.put(kept);
        assert_eq!(s.get("k").unwrap().front_hash, "");
    }

    #[test]
    fn list_file_round_trip() {
        let mut s = Store::new();
        s.put(card("a", "A"));
        let t = s.save_text();
        let back = Store::load(&t, 0);
        assert_eq!(back.save_text(), t);
        assert!(Store::load("not json", 0).all().is_empty());
        assert_eq!(Store::load("[1, {\"id\": \"x\"}]", 0).all().len(), 1);
    }

    #[test]
    fn adding_from_files() {
        let mut s = Store::new();
        let mut a = card("a", "Gym");
        a.number = "1".into();
        let n = s.add_all(
            vec![Incoming {
                card: a.clone(),
                front: Some(b"F".to_vec()),
                back: None,
                pass: None,
            }],
            1000,
        );
        assert_eq!(n, 1);
        let ops = s.take_file_ops();
        assert_eq!(ops, [FileOp::Write("a-front-rs".into(), b"F".to_vec())]);
        assert_eq!(s.get("a").unwrap().front, "a-front-rs");
        // the same again: skipped; the same id with another card: a new id
        assert_eq!(s.add_all(vec![Incoming::bare(a.clone())], 0), 0);
        let mut other = a.clone();
        other.name = "Pool".into();
        other.rev = 5;
        other.owner = "x".into();
        assert_eq!(s.add_all(vec![Incoming::bare(other)], 0), 1);
        let pool = s.all().into_iter().find(|c| c.name == "Pool").unwrap();
        assert_ne!(pool.id, "a");
        assert_eq!((pool.rev, pool.owner.as_str()), (0, ""));
        // a pass: the same card without its pass here isn't the same
        let mut p = a.clone();
        p.pass = "x".into();
        assert_eq!(s.add_all(vec![Incoming::bare(p)], 0), 1);
        assert_eq!(base36(1000), "rs");
        assert_eq!(base36(0), "0");
    }

    #[test]
    fn delete_bin_and_back() {
        let mut s = Store::new();
        let mut a = card("a", "Gym");
        a.front = "a-front-1".into();
        a.back = "gone".into();
        s.put(a);
        s.take_file_ops();
        let exists = |f: &str| f != "gone";
        let e = s.delete("a", &exists).unwrap();
        assert_eq!((e.name.as_str(), e.kind_words.as_str()), ("Gym", "Card"));
        assert!(s.raw("a").is_none());
        assert_eq!(s.take_file_ops(), [FileOp::ToBin("a-front-1".into())]);
        let v: Value = serde_json::from_str(&e.data).unwrap();
        assert_eq!(
            (v["frontFile"].as_str(), v["backFile"].as_str()),
            (Some("a-front-1"), Some(""))
        );
        assert!(s.restore_from_bin(&e.data, 0));
        assert_eq!(s.take_file_ops(), [FileOp::FromBin("a-front-1".into())]);
        assert_eq!(s.get("a").unwrap().front, "a-front-1");
        assert!(!s.restore_from_bin("nope", 0));
        // on the server: a delete waits to be sent
        let mut b = card("b", "Synced");
        b.rev = 3;
        s.put(b);
        s.delete("b", &yes);
        let t = s.raw("b").unwrap();
        assert!(t.deleted && t.dirty);
        assert!(s.get("b").is_none());
        assert_eq!(s.to_send().len(), 2);
        assert_eq!(
            Store::bin_files_to_tidy(
                std::slice::from_ref(&e.data),
                &["a-front-1".into(), "old".into()]
            ),
            ["old"]
        );
        assert_eq!(
            s.files_to_tidy(
                &[
                    ("a-front-1".into(), 0),
                    ("stray".into(), 0),
                    ("new".into(), 9_999_999)
                ],
                10_000_000
            ),
            ["stray"]
        );
    }

    #[test]
    fn from_the_server() {
        let mut s = Store::new();
        let data = json!({"kind": "card", "name": "Shared", "front": "h1", "colour": "#1F5FAF"});
        s.from_server(
            "x",
            4,
            false,
            "sarah",
            data.as_object(),
            "household",
            0,
            &yes,
        );
        let c = s.get("x").unwrap();
        assert_eq!(
            (
                c.owner.as_str(),
                c.share.as_str(),
                c.rev,
                c.dirty,
                c.front_hash.as_str()
            ),
            ("sarah", "household", 4, false, "h1")
        );
        assert_eq!(s.files_to_download(), [("x".into(), "front", "h1".into())]);
        s.got_file("x", "front", b"F".to_vec(), 36);
        assert_eq!(s.get("x").unwrap().front, "x-front-10");
        // the same file again: kept; another: the old one deleted
        s.take_file_ops();
        s.from_server(
            "x",
            5,
            false,
            "sarah",
            data.as_object(),
            "household",
            0,
            &yes,
        );
        assert_eq!(s.get("x").unwrap().front, "x-front-10");
        let data2 = json!({"kind": "card", "name": "Shared", "front": "h2"});
        s.from_server(
            "x",
            6,
            false,
            "sarah",
            data2.as_object(),
            "household",
            0,
            &yes,
        );
        assert_eq!(s.take_file_ops(), [FileOp::Delete("x-front-10".into())]);
        // a change waiting here wins
        let mut mine = s.get("x").unwrap().clone();
        mine.note = "mine".into();
        s.put(mine);
        s.from_server(
            "x",
            9,
            false,
            "sarah",
            data.as_object(),
            "household",
            0,
            &yes,
        );
        assert_eq!(
            (s.get("x").unwrap().note.as_str(), s.get("x").unwrap().rev),
            ("mine", 9)
        );
        // kept on this phone: untouched
        let mut l = card("l", "Local");
        l.local = true;
        s.put(l);
        s.from_server("l", 1, true, "", None, PRIVATE, 0, &yes);
        assert!(s.get("l").is_some());
        // deleted there
        s.from_server("x", 10, true, "", None, PRIVATE, 0, &yes);
        assert!(s.raw("x").is_none());
        // an ID card of yours taken off by another phone: to the bin here
        let mut id = card("i", "Licence");
        id.kind = ID.into();
        id.rev = 2;
        s.put(id);
        let sent = s.get("i").unwrap().clone();
        s.mark_sent("i", 2, &sent);
        let e = s.from_server("i", 3, true, "", None, PRIVATE, 0, &yes);
        assert_eq!(e.map(|e| e.name), Some("Licence".into()));
        assert!(s.raw("i").is_none());
    }

    #[test]
    fn sending() {
        let mut s = Store::new();
        let mut a = card("a", "A");
        a.front = "f".into();
        s.put(a);
        assert_eq!(s.files_to_upload(), [("a".into(), "front", "f".into())]);
        s.set_hashes("a", Some("hf".into()), None, None);
        assert!(s.files_to_upload().is_empty());
        let sent = s.get("a").unwrap().clone();
        s.mark_sent("a", 1, &sent);
        assert!(!s.get("a").unwrap().dirty);
        // changed while on its way: sent again
        let mut b = s.get("a").unwrap().clone();
        let sent = b.clone();
        b.note = "x".into();
        s.put(b);
        s.mark_sent("a", 2, &sent);
        assert!(s.get("a").unwrap().dirty);
        assert_eq!(s.get("a").unwrap().rev, 2);
        // local and never sent: stays out
        let mut l = card("l", "L");
        l.local = true;
        s.put(l);
        assert!(s.to_send().iter().all(|c| c.id != "l"));
        s.refused("a");
        assert!(!s.get("a").unwrap().dirty);
        s.set_place("a", "household", false);
        assert_eq!(s.get("a").unwrap().share, "household");
        s.set_place("a", "household", true);
        assert_eq!(s.get("a").unwrap().share, PRIVATE);
    }

    #[test]
    fn ids_phone_only_both_ways() {
        let mut s = Store::new();
        let mut id = card("i", "Licence");
        id.kind = ID.into();
        let mut own = id.clone();
        own.id = "own".into();
        own.local = true;
        s.put(id);
        s.put(own);
        s.apply_ids_phone_only(true);
        assert!(s.get("i").unwrap().local);
        assert_eq!(s.ids_made_local, ["i"]);
        s.apply_ids_phone_only(false);
        assert!(!s.get("i").unwrap().local);
        assert!(s.get("own").unwrap().local);
        assert!(s.ids_made_local.is_empty());
        // one from the server, its photo not here yet: waits, then swept
        s.apply_ids_phone_only(true);
        s.from_server(
            "srv",
            1,
            false,
            "",
            json!({"kind": "id", "name": "Medicare", "front": "h"}).as_object(),
            PRIVATE,
            0,
            &yes,
        );
        assert!(!s.sweep_ids_phone_only());
        assert!(s.synced_file("h", b"F", 0));
        assert!(s.sweep_ids_phone_only());
        assert!(s.get("srv").unwrap().local);
        assert!(!s.synced_file("nothing", b"x", 0));
    }

    #[test]
    fn restore_rekey_forget() {
        let mut s = Store::new();
        let data = json!({"kind": "id", "name": "Licence"});
        s.restored("p.1", 3, "household", data.as_object().unwrap(), 0);
        assert_eq!(s.get("p.1").unwrap().share, PRIVATE);
        s.restored("p.1", 4, "household", data.as_object().unwrap(), 0);
        assert_eq!(s.get("p.1").unwrap().rev, 3);
        assert!(s.rekey("p.1", "q.1"));
        assert!(!s.rekey("p.1", "q.2"));
        s.forget_restored("q.1");
        assert!(s.raw("q.1").is_none());
        let mut p = card("t", "Ticket");
        p.kind = PASS.into();
        p.rev = 2;
        s.put(p);
        s.forget_server();
        assert_eq!(
            (s.get("t").unwrap().rev, s.get("t").unwrap().dirty),
            (0, true)
        );
    }
}
