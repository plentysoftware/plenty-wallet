//! Other ways to sync (0.20.4's `WalletSyncSource`): your cards kept in step with your other devices (paired by
//! QR code, over Wi-Fi) or through a folder, with their files named by their SHA-256 the way Plenty Connect names
//! them; and taking your own cards back from an old install (0.20.4's `WalletRestore`). Kotlin and Rust phones
//! pair both ways: the same records, the same ids.
//!
//! Left out (never sent, and never deleted on the other device either): ID cards while "Keep ID cards on this
//! phone only" is on, cards set to "This phone only", and cards other people share with you.

use serde_json::{Map, Value};

use crate::json::str_of;
use crate::record::{new_id, Card, PRIVATE};
use crate::store::{BinEntry, Store};
use crate::sync::Sends;

/// The card's own id in a record.
pub const UID: &str = "uid";
/// A photo or pass is never bigger than this (30 MB).
pub const MAX_FILE: u64 = 30 * 1024 * 1024;

/// A file's hash: 43 characters of base64url (an SHA-256).
pub fn is_hash(s: &str) -> bool {
    s.len() == 43
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A card as the other device gets it: what Plenty Connect keeps, each file named by what's in it (`hash_of`, by
/// file name, else the hash the server gave it), and its own id.
pub fn record(c: &Card, hash_of: &dyn Fn(&str) -> Option<String>) -> Map<String, Value> {
    let mut o = c.server_data();
    let h = |local: &str, server: &str| {
        if local.is_empty() {
            None
        } else {
            hash_of(local)
        }
        .unwrap_or_else(|| server.to_string())
    };
    o.insert("front".into(), Value::from(h(&c.front, &c.front_hash)));
    o.insert("back".into(), Value::from(h(&c.back, &c.back_hash)));
    o.insert("pass".into(), Value::from(h(&c.pass, &c.pass_hash)));
    o.insert(UID.into(), Value::from(c.id.as_str()));
    o
}

/// Every record of yours, by id, that may go.
pub fn records(
    s: &Store,
    sends: &Sends,
    hash_of: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, Map<String, Value>)> {
    s.all()
        .into_iter()
        .filter(|c| sends.allows(c, s.ids_phone_only))
        .map(|c| (c.id.clone(), record(c, hash_of)))
        .collect()
}

/// Whether a record may go or come (by the card here when there is one, else by what the record says).
pub fn include(s: &Store, sends: &Sends, local_id: &str, data: &Map<String, Value>) -> bool {
    match s.all_raw().iter().find(|c| c.id == local_id) {
        Some(c) => sends.allows(c, s.ids_phone_only),
        None => sends.allows_data(data, s.ids_phone_only),
    }
}

/// A card from the other device, written here; its id here (the same as there). Someone else's card, or one kept
/// on this phone, is never changed from another device. A file that's the same as the one here is kept; another
/// waits for the other device's copy.
pub fn write(
    s: &mut Store,
    local_id: Option<&str>,
    data: &Map<String, Value>,
    hash_of: &dyn Fn(&str) -> Option<String>,
    now: i64,
) -> Option<String> {
    let uid = Some(str_of(data, UID))
        .filter(|u| !u.trim().is_empty() && crate::json::len_utf16(u) <= 120 && !u.contains('/'));
    let here = local_id
        .or(uid.as_deref())
        .and_then(|id| s.all_raw().iter().find(|c| c.id == id && !c.deleted))
        .cloned();
    if here.as_ref().is_some_and(|h| !h.is_mine() || h.local) {
        return None;
    }
    let id = match &here {
        Some(h) => h.id.clone(),
        None => uid.filter(|u| s.raw(u).is_none()).unwrap_or_else(new_id),
    };
    let incoming = Card::from_json(data, Some(&id), now);
    let slot = |local: &str, local_hash: &str, wanted: &str| -> (String, String) {
        if wanted.is_empty() {
            (String::new(), String::new())
        } else if !local.is_empty() && hash_of(local).as_deref() == Some(wanted) {
            (local.to_string(), local_hash.to_string())
        } else {
            (String::new(), wanted.to_string())
        }
    };
    let (hf, hfh, hb, hbh, hp, hph) = match &here {
        Some(h) => (
            h.front.as_str(),
            h.front_hash.as_str(),
            h.back.as_str(),
            h.back_hash.as_str(),
            h.pass.as_str(),
            h.pass_hash.as_str(),
        ),
        None => ("", "", "", "", "", ""),
    };
    let (front, front_hash) = slot(hf, hfh, &incoming.front_hash);
    let (back, back_hash) = slot(hb, hbh, &incoming.back_hash);
    let (pass, pass_hash) = slot(hp, hph, &incoming.pass_hash);
    let mut c = incoming;
    c.front = front.clone();
    c.back = back.clone();
    c.pass = pass.clone();
    c.front_hash = front_hash;
    c.back_hash = back_hash;
    c.pass_hash = pass_hash;
    c.owner.clear();
    c.share = here
        .as_ref()
        .map(|h| h.share.clone())
        .unwrap_or_else(|| PRIVATE.into());
    c.local = false;
    c.used = here.as_ref().map(|h| h.used).unwrap_or(0);
    c.uses = here.as_ref().map(|h| h.uses).unwrap_or(0);
    c.rev = here.as_ref().map(|h| h.rev).unwrap_or(0);
    // the extra fields from elsewhere ride along (Card::from_json kept them)
    s.put(c);
    if let Some(h) = here {
        for (old, now_name) in [(h.front, front), (h.back, back), (h.pass, pass)] {
            if !old.is_empty() && old != now_name {
                s.drop_file(&old);
            }
        }
    }
    Some(id)
}

/// Deleted on the other device: only your own, kept on your account, goes to the bin here.
pub fn delete(s: &mut Store, local_id: &str, exists: &dyn Fn(&str) -> bool) -> Option<BinEntry> {
    let c = s.get(local_id)?;
    if c.is_mine() && !c.local {
        s.delete(local_id, exists)
    } else {
        None
    }
}

/// The files a record names: (hash, type).
pub fn files(data: &Map<String, Value>) -> Vec<(String, &'static str)> {
    [
        ("front", "image/jpeg"),
        ("back", "image/jpeg"),
        ("pass", "application/vnd.apple.pkpass"),
    ]
    .into_iter()
    .filter_map(|(k, t)| Some(str_of(data, k)).filter(|h| is_hash(h)).map(|h| (h, t)))
    .collect()
}

/// The file here with this hash, from cards that may go only.
pub fn open_file(
    s: &Store,
    sends: &Sends,
    hash: &str,
    hash_of: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    s.all()
        .into_iter()
        .filter(|c| sends.allows(c, s.ids_phone_only))
        .flat_map(|c| [c.front.clone(), c.back.clone(), c.pass.clone()])
        .find(|n| !n.is_empty() && hash_of(n).as_deref() == Some(hash))
}

/// A file from the other device: taken by every card waiting for it, unless it's too big to be a photo or pass.
pub fn save_file(s: &mut Store, hash: &str, bytes: &[u8], now: i64) -> bool {
    if bytes.len() as u64 > MAX_FILE {
        return false;
    }
    s.synced_file(hash, bytes, now)
}

// ---------------------------------------------------------------- taking your cards back from an old install

/// Your own cards coming back from an old install or phone (0.20.4's `WalletRestore`): a card an old install sent
/// as `<its prefix>.<id>` is taken over onto this install's name: renamed if it's here already, made from the
/// server's copy if not; never deleted or made twice.
#[derive(Debug, Default)]
pub struct Restore {
    /// New ids that were a card already here, and the id it had.
    renamed: Vec<(String, String)>,
}

impl Restore {
    /// A fresh restore.
    pub fn new() -> Restore {
        Restore::default()
    }

    /// Takes one change over; the local part of its new id, or nothing when it's left alone. `prefix`: this
    /// install's.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        &mut self,
        s: &mut Store,
        prefix: &str,
        id: &str,
        rev: i64,
        share: &str,
        data: &Map<String, Value>,
        now: i64,
    ) -> Option<String> {
        let tail = if id.chars().count() > 13 && id.chars().nth(12) == Some('.') {
            id.chars().skip(13).collect::<String>()
        } else {
            id.to_string()
        };
        if id.starts_with(prefix) {
            if s.raw(id).is_none() {
                s.restored(id, rev, share, data, now);
            }
            return Some(tail);
        }
        let local = if s.raw(&format!("{prefix}{tail}")).is_some() {
            new_id()
        } else {
            tail
        };
        let new = format!("{prefix}{local}");
        if s.raw(id).is_some() {
            if !s.rekey(id, &new) {
                return None;
            }
            self.renamed.push((new, id.to_string()));
            return Some(local);
        }
        let incoming = Card::from_json(data, Some(id), now);
        let same = s.all().iter().any(|c| {
            c.is_mine()
                && c.kind == incoming.kind
                && c.name == incoming.name
                && c.number == incoming.number
        });
        if same {
            return None;
        }
        s.restored(&new, rev, share, data, now);
        Some(local)
    }

    /// The server said no to a move: the card goes back to its old name, or a card made goes again.
    pub fn discard(&mut self, s: &mut Store, prefix: &str, local_id: &str) {
        let new = format!("{prefix}{local_id}");
        match self.renamed.iter().position(|(n, _)| *n == new) {
            Some(i) => {
                let (n, old) = self.renamed.remove(i);
                s.rekey(&n, &old);
            }
            None => s.forget_restored(&new),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::ID;
    use serde_json::json;

    const H1: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const H2: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";

    fn hash_of(name: &str) -> Option<String> {
        match name {
            "f1" => Some(H1.into()),
            "f2" => Some(H2.into()),
            _ => None,
        }
    }

    fn card(id: &str) -> Card {
        let mut c = Card::new("Gym", 0);
        c.id = id.into();
        c
    }

    #[test]
    fn records_go_with_their_files_by_hash() {
        let mut s = Store::new();
        let mut a = card("a");
        a.front = "f1".into();
        a.back_hash = "server".into();
        s.put(a);
        let mut id = card("i");
        id.kind = ID.into();
        s.put(id);
        let mut l = card("l");
        l.local = true;
        s.put(l);
        let sends = Sends::default();
        let r = records(&s, &sends, &hash_of);
        assert_eq!(r.len(), 2);
        let a = &r.iter().find(|(k, _)| k == "a").unwrap().1;
        assert_eq!(
            (a["front"].as_str(), a["back"].as_str(), a["uid"].as_str()),
            (Some(H1), Some("server"), Some("a"))
        );
        s.ids_phone_only = true;
        assert_eq!(records(&s, &sends, &hash_of).len(), 1);
        assert!(!include(&s, &sends, "i", &Map::new()));
        assert!(!include(
            &s,
            &sends,
            "new",
            json!({"kind": "id"}).as_object().unwrap()
        ));
        assert!(include(
            &s,
            &sends,
            "new",
            json!({"kind": "card"}).as_object().unwrap()
        ));
        assert_eq!(files(&a.clone()), [(H1.to_string(), "image/jpeg")]);
        assert_eq!(open_file(&s, &sends, H1, &hash_of).as_deref(), Some("f1"));
        assert_eq!(open_file(&s, &sends, H2, &hash_of), None);
    }

    #[test]
    fn written_from_the_other_device() {
        let mut s = Store::new();
        let mut a = card("a");
        a.front = "f1".into();
        a.uses = 7;
        a.share = "household".into();
        s.put(a);
        let data = json!({"kind": "card", "name": "Gym 2", "front": H1, "back": H2, "uid": "a", "future": 1});
        let id = write(&mut s, None, data.as_object().unwrap(), &hash_of, 0).unwrap();
        assert_eq!(id, "a");
        let c = s.get("a").unwrap();
        assert_eq!(
            (
                c.name.as_str(),
                c.front.as_str(),
                c.back.as_str(),
                c.back_hash.as_str(),
                c.uses,
                c.share.as_str()
            ),
            ("Gym 2", "f1", "", H2, 7, "household")
        );
        assert_eq!(c.extra.get("future"), Some(&json!(1)));
        // a new card keeps its id; a bad uid gets a new one
        assert_eq!(
            write(
                &mut s,
                None,
                json!({"name": "N", "uid": "n"}).as_object().unwrap(),
                &hash_of,
                0
            )
            .as_deref(),
            Some("n")
        );
        let other = write(
            &mut s,
            None,
            json!({"name": "M", "uid": "x/y"}).as_object().unwrap(),
            &hash_of,
            0,
        )
        .unwrap();
        assert_eq!(other.len(), 36);
        // someone else's, or kept on this phone: never changed
        let mut t = card("t");
        t.owner = "sarah".into();
        s.put(t);
        assert!(write(
            &mut s,
            Some("t"),
            json!({"name": "X"}).as_object().unwrap(),
            &hash_of,
            0
        )
        .is_none());
        assert!(delete(&mut s, "t", &|_| true).is_none());
        assert!(delete(&mut s, "a", &|_| true).is_some());
        assert!(save_file(&mut s, H2, b"B", 0) || s.get("a").is_none());
        assert!(!save_file(&mut s, H2, &vec![0; (MAX_FILE + 1) as usize], 0));
    }

    #[test]
    fn taking_cards_back() {
        let mut s = Store::new();
        let mut r = Restore::new();
        let p = "newphone0001.";
        let data = json!({"kind": "card", "name": "Gym", "number": "1"});
        let d = data.as_object().unwrap();
        // its own name already
        assert_eq!(
            r.restore(&mut s, p, "newphone0001.abc", 2, "private", d, 0)
                .as_deref(),
            Some("abc")
        );
        assert!(s.get("newphone0001.abc").is_some());
        // an old phone's card, pulled before: renamed
        s.put(card("oldphone0001.xyz"));
        assert_eq!(
            r.restore(&mut s, p, "oldphone0001.xyz", 3, "private", d, 0)
                .as_deref(),
            Some("xyz")
        );
        assert!(s.get("newphone0001.xyz").is_some());
        r.discard(&mut s, p, "xyz");
        assert!(s.get("oldphone0001.xyz").is_some());
        // the same card already here under another name: left alone
        assert_eq!(
            r.restore(&mut s, p, "oldphone0002.qqq", 1, "private", d, 0),
            None
        );
        // a new one: made, then discarded
        let other = json!({"kind": "card", "name": "Pool"});
        assert_eq!(
            r.restore(
                &mut s,
                p,
                "oldphone0002.www",
                1,
                "private",
                other.as_object().unwrap(),
                0
            )
            .as_deref(),
            Some("www")
        );
        assert!(s.get("newphone0001.www").is_some());
        r.discard(&mut s, p, "www");
        assert!(s.get("newphone0001.www").is_none());
        assert!(is_hash(H1) && !is_hash("short"));
    }
}
