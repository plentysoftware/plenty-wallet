//! Plenty Connect for Wallet (0.20.4's `WalletSync`, protocol v1 unchanged): collection `wallet`, each card by its
//! own id, its photos and pass as files named by their hashes. This builds the changes to send and reads what
//! comes back, so Plenty Core's sync only carries them. An ID card is always sent `private`; a card kept on this
//! phone is sent only as a delete (to take a copy the server had off it).
//!
//! "What this app sends" (the family's pattern): one switch per kind of thing, all on. Off means that kind is
//! neither sent nor taken, on Plenty Connect, Sync with another device and a sync folder alike. Cards kept on this
//! phone, and ID cards while "Keep ID cards on this phone only" is on, never go, whatever the switches.

use serde_json::{Map, Value};

use crate::json::{content, long_of, str_of};
use crate::record::{Card, ID, PRIVATE};
use crate::words::{count, fill, w};

/// The Plenty Connect collection.
pub const COLLECTION: &str = "wallet";
/// The app's name for its backups on Plenty Connect.
pub const BACKUP_APP: &str = "wallet";
/// How many changes go in one request (0.20.4's 200).
pub const BATCH: usize = 200;
/// A sync is skipped when the last was under a minute ago (unless asked for).
pub const EVERY_MS: i64 = 60 * 1000;
/// A file's type when it goes up.
pub fn mime(what: &str) -> &'static str {
    if what == "pass" {
        "application/vnd.apple.pkpass"
    } else {
        "image/jpeg"
    }
}

/// One of the switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendKind {
    /// Cards, passes and tickets (ID cards too, unless they're kept on this phone).
    Cards,
    /// Wallet's settings.
    Settings,
}

impl SendKind {
    /// Both, in the page's order.
    pub const ALL: [SendKind; 2] = [SendKind::Cards, SendKind::Settings];

    /// Its key, for keeping the switch.
    pub fn key(self) -> &'static str {
        match self {
            SendKind::Cards => "cards",
            SendKind::Settings => "settings",
        }
    }

    /// Its words on the page.
    pub fn words(self) -> String {
        w(match self {
            SendKind::Cards => "w_sync_kind",
            SendKind::Settings => "w_sends_settings",
        })
    }
}

/// The switches. All on by default (and on takeover).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sends {
    /// Cards, passes and tickets.
    pub cards: bool,
    /// Wallet's settings.
    pub settings: bool,
}

impl Default for Sends {
    fn default() -> Self {
        Sends {
            cards: true,
            settings: true,
        }
    }
}

impl Sends {
    /// Whether a switch is on.
    pub fn is_on(&self, k: SendKind) -> bool {
        match k {
            SendKind::Cards => self.cards,
            SendKind::Settings => self.settings,
        }
    }

    /// Turns a switch on or off.
    pub fn set(&mut self, k: SendKind, on: bool) {
        match k {
            SendKind::Cards => self.cards = on,
            SendKind::Settings => self.settings = on,
        }
    }

    /// Nothing at all goes.
    pub fn none(&self) -> bool {
        SendKind::ALL.iter().all(|k| !self.is_on(*k))
    }

    /// Whether a card may go to your other devices (0.20.4's `WalletSyncSource.allowed`): yours, not kept on this
    /// phone, not an ID card while they're kept here, and the switch on.
    pub fn allows(&self, c: &Card, ids_phone_only: bool) -> bool {
        self.cards && c.is_mine() && !c.local && !(c.is_id() && ids_phone_only)
    }

    /// Whether a record from elsewhere may be taken (an ID card not while they're kept here).
    pub fn allows_data(&self, data: &Map<String, Value>, ids_phone_only: bool) -> bool {
        self.cards && !(ids_phone_only && str_of(data, "kind") == ID)
    }
}

/// A card's change for `POST /api/v1/sync` (0.20.4's): `{c, id, base, share?, deleted, data?}`. Only the owner
/// says who it's shared with; a card kept on this phone goes as a delete.
pub fn change(c: &Card) -> Value {
    let mut o = Map::new();
    o.insert("c".into(), Value::from(COLLECTION));
    o.insert("id".into(), Value::from(c.id.as_str()));
    o.insert("base".into(), Value::from(c.rev));
    if c.is_mine() {
        o.insert("share".into(), Value::from(c.kept_share()));
    }
    o.insert("deleted".into(), Value::from(c.deleted || c.local));
    if !c.deleted && !c.local {
        o.insert("data".into(), Value::Object(c.server_data()));
    }
    Value::Object(o)
}

/// The requests for these changes: `{"lastWins": true, "changes": […]}`, [`BATCH`] at a time.
pub fn bodies(cards: &[Card]) -> Vec<Value> {
    cards
        .chunks(BATCH)
        .map(|batch| {
            let mut o = Map::new();
            o.insert("lastWins".into(), Value::from(true));
            o.insert(
                "changes".into(),
                Value::Array(batch.iter().map(change).collect()),
            );
            Value::Object(o)
        })
        .collect()
}

/// What happened to one sent change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Kept at this revision: [`crate::store::Store::mark_sent`].
    Kept(i64),
    /// Someone else's card, turned down: [`crate::store::Store::refused`], and the pull starts again.
    Refused,
    /// Changed elsewhere first: it stays waiting.
    Conflict,
    /// Yours, turned down: the server's code and words (it stays waiting and is tried again).
    Problem(String, Option<String>),
}

/// Reads the answer to one change (`results[n]`).
pub fn read_answer(r: &Value, sent: &Card) -> Answer {
    let o = r.as_object().cloned().unwrap_or_default();
    let s = |k: &str| o.get(k).and_then(content);
    if s("ok").as_deref() == Some("true") {
        return Answer::Kept(long_of(&o, "rev").unwrap_or(sent.rev));
    }
    if !sent.is_mine() {
        return Answer::Refused;
    }
    if s("conflict").as_deref() == Some("true") {
        return Answer::Conflict;
    }
    let code = s("error")
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| "unknown".into());
    Answer::Problem(code, s("message"))
}

/// What the server says when it turns a card down, in plain words; nothing for a code that needs no words.
pub fn refusal(code: &str, message: Option<&str>) -> Option<String> {
    match code {
        "" => None,
        "too-big" => Some(w("w_sync_too_big")),
        "full" => Some(w("w_sync_full")),
        "private-only" => Some(w("w_sync_private_only")),
        "taken" => Some(w("w_sync_taken")),
        "conflict" | "not-allowed" | "forbidden" => None,
        _ => Some(
            message
                .map(str::trim)
                .filter(|m| !m.is_empty() && crate::json::len_utf16(m) <= 300)
                .map(|m| fill("w_sync_refused_said", &[m]))
                .unwrap_or_else(|| w("w_sync_refused")),
        ),
    }
}

/// The words the Plenty Connect page shows for the cards turned down in one sync: the first one's name and
/// reason, and how many more.
pub fn refusals(turned_down: &[(Card, String, Option<String>)]) -> Option<String> {
    let said: Vec<(&Card, String)> = turned_down
        .iter()
        .filter_map(|(c, code, msg)| refusal(code, msg.as_deref()).map(|why| (c, why)))
        .collect();
    let (card, why) = said.first()?;
    let name = card.name.trim();
    let name = if name.is_empty() {
        card.kind_words()
    } else {
        name.to_string()
    };
    let first = fill("w_sync_card_said", &[&name, why]);
    let more = said.len() - 1;
    Some(if more > 0 {
        format!("{first} {}", count("w_sync_more", more as i64))
    } else {
        first
    })
}

/// One change from `GET /api/v1/sync`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pulled {
    /// The card's id.
    pub id: String,
    /// Its revision.
    pub rev: i64,
    /// Deleted there.
    pub deleted: bool,
    /// "" when it's yours, otherwise whose it is.
    pub owner: String,
    /// The card's data, if any.
    pub data: Option<Map<String, Value>>,
    /// Who it's shared with.
    pub share: String,
}

/// Reads one change from the server (`{id, rev, share, owner, deleted, data}`); `me`: this person's id. A card
/// is yours when it has no owner or the owner is you.
pub fn read_change(ch: &Value, me: Option<&str>) -> Option<Pulled> {
    let o = ch.as_object()?;
    let id = Some(str_of(o, "id")).filter(|s| !s.is_empty())?;
    let owner = str_of(o, "owner");
    let owner = match me {
        None => String::new(),
        Some(m) if owner == m => String::new(),
        Some(_) => owner,
    };
    Some(Pulled {
        id,
        rev: long_of(o, "rev").unwrap_or(0),
        deleted: o.get("deleted").and_then(Value::as_bool) == Some(true),
        owner,
        data: o.get("data").and_then(Value::as_object).cloned(),
        share: Some(str_of(o, "share"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| PRIVATE.into()),
    })
}

/// "Stays on this phone, never sent: …" for the What this app sends page, from the settings that never leave
/// (the `phone_only` list) and the cards kept here.
pub fn stays_note() -> String {
    let parts = [
        w("w_stays_local_cards"),
        w("w_stays_ids"),
        w("w_stays_filter"),
        w("w_stays_reminded"),
    ];
    fill("w_stays_title", &[&parts.join(", ")])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn card(id: &str) -> Card {
        let mut c = Card::new("FreshMart", 5);
        c.id = id.into();
        c
    }

    #[test]
    fn changes_as_0_20_4_sent_them() {
        let mut c = card("a");
        c.rev = 3;
        c.share = "household".into();
        let ch = change(&c);
        assert_eq!(ch["c"], "wallet");
        assert_eq!(
            (
                ch["base"].as_i64(),
                ch["share"].as_str(),
                ch["deleted"].as_bool()
            ),
            (Some(3), Some("household"), Some(false))
        );
        assert_eq!(ch["data"]["name"], "FreshMart");
        assert_eq!(ch["data"]["from"], Value::Null);
        c.kind = ID.into();
        assert_eq!(change(&c)["share"], "private");
        c.local = true;
        let ch = change(&c);
        assert_eq!(ch["deleted"], true);
        assert!(ch.get("data").is_none());
        let mut theirs = card("t");
        theirs.owner = "sarah".into();
        assert!(change(&theirs).get("share").is_none());
        let many: Vec<Card> = (0..450).map(|i| card(&i.to_string())).collect();
        let b = bodies(&many);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0]["changes"].as_array().unwrap().len(), 200);
        assert_eq!(b[2]["changes"].as_array().unwrap().len(), 50);
        assert_eq!(b[0]["lastWins"], true);
        assert_eq!(
            (mime("pass"), mime("front")),
            ("application/vnd.apple.pkpass", "image/jpeg")
        );
    }

    #[test]
    fn answers() {
        let mine = card("a");
        let mut theirs = card("t");
        theirs.owner = "sarah".into();
        assert_eq!(
            read_answer(&json!({"ok": true, "rev": 9}), &mine),
            Answer::Kept(9)
        );
        assert_eq!(read_answer(&json!({"ok": true}), &mine), Answer::Kept(0));
        assert_eq!(
            read_answer(&json!({"error": "view-only"}), &theirs),
            Answer::Refused
        );
        assert_eq!(
            read_answer(&json!({"conflict": true}), &mine),
            Answer::Conflict
        );
        assert_eq!(
            read_answer(&json!({"error": "full", "message": "Full"}), &mine),
            Answer::Problem("full".into(), Some("Full".into()))
        );
        assert_eq!(
            read_answer(&json!({}), &mine),
            Answer::Problem("unknown".into(), None)
        );
    }

    #[test]
    fn problems_in_words() {
        assert!(refusal("too-big", None)
            .unwrap()
            .starts_with("A card's photo or pass is too big"));
        assert!(refusal("forbidden", None).is_none());
        assert_eq!(refusal("odd", Some("  Nope  ")).unwrap(), "Your Plenty Connect server didn't take a card (it said “Nope”). The card stays on this phone and is tried again at the next sync.");
        assert!(refusal("odd", Some(&"x".repeat(301)))
            .unwrap()
            .starts_with("Your Plenty Connect server didn't take a card. "));
        let mut blank = card("b");
        blank.name = " ".into();
        let list = vec![
            (card("a"), "conflict".to_string(), None),
            (blank, "full".to_string(), None),
            (card("c"), "taken".to_string(), None),
            (card("d"), "taken".to_string(), None),
        ];
        let s = refusals(&list).unwrap();
        assert!(
            s.starts_with("Card: Your space on Plenty Connect is full"),
            "{s}"
        );
        assert!(s.ends_with("2 more cards weren't saved there either."));
        assert_eq!(refusals(&list[..1]), None);
    }

    #[test]
    fn pulled_changes() {
        let p = read_change(&json!({"id": "x", "rev": 4, "owner": "me", "share": "household", "data": {"name": "A"}}), Some("me")).unwrap();
        assert_eq!(
            (p.owner.as_str(), p.rev, p.share.as_str(), p.deleted),
            ("", 4, "household", false)
        );
        let p = read_change(
            &json!({"id": "x", "owner": "sarah", "deleted": true}),
            Some("me"),
        )
        .unwrap();
        assert_eq!(
            (
                p.owner.as_str(),
                p.share.as_str(),
                p.deleted,
                p.data.is_none()
            ),
            ("sarah", "private", true, true)
        );
        assert_eq!(
            read_change(&json!({"id": "x", "owner": "sarah"}), None)
                .unwrap()
                .owner,
            ""
        );
        assert!(read_change(&json!({"rev": 1}), None).is_none());
        assert!(read_change(&json!(1), None).is_none());
    }

    #[test]
    fn switches() {
        let mut s = Sends::default();
        let mut id = card("i");
        id.kind = ID.into();
        assert!(s.allows(&card("a"), false) && s.allows(&id, false));
        assert!(!s.allows(&id, true));
        let mut l = card("l");
        l.local = true;
        assert!(!s.allows(&l, false));
        let mut t = card("t");
        t.owner = "sarah".into();
        assert!(!s.allows(&t, false));
        assert!(!s.allows_data(json!({"kind": "id"}).as_object().unwrap(), true));
        assert!(s.allows_data(json!({"kind": "id"}).as_object().unwrap(), false));
        s.set(SendKind::Cards, false);
        assert!(!s.allows(&card("a"), false) && !s.allows_data(&Map::new(), false));
        s.set(SendKind::Settings, false);
        assert!(s.none());
        assert_eq!(SendKind::ALL.map(SendKind::key), ["cards", "settings"]);
        assert_eq!(
            SendKind::ALL.map(SendKind::words),
            ["Cards, passes and tickets", "Wallet's settings"]
        );
        assert!(stays_note()
            .starts_with("Stays on this phone, never sent: cards set to This phone only, "));
    }
}
