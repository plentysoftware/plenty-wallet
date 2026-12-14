//! One thing in your wallet (0.20.4's `WalletItem`): a loyalty or membership card, a pass or ticket (often from a
//! .pkpass), or an ID card. Every field 0.20.4 keeps, in its order, with its defaults; fields this version doesn't
//! know are kept as they came (Standard §17 rule 4), and the new balance `history` (handover §6.2) rides along.

use serde_json::{Map, Value};

use crate::barcode;
use crate::history::{self, Line};
use crate::json::{bool_of, bool_strict, int_of, long_of, str_of};

/// A loyalty or membership card.
pub const CARD: &str = "card";
/// A pass or ticket.
pub const PASS: &str = "pass";
/// An ID card (a licence, a Medicare card): never shared.
pub const ID: &str = "id";
/// The format of a card that's just a number (0.20.4's `NO_BARCODE`).
pub const NO_BARCODE: &str = "NONE";
/// Shared with nobody.
pub const PRIVATE: &str = "private";
/// The owner of a card the household shares.
pub const HOUSEHOLD: &str = "household";
/// A card's colour when it has none: the app colour, #5C3A21.
pub const DEFAULT_COLOUR: i32 = 0xFF5C_3A21_u32 as i32;
/// The colours offered for a card, green, blue and red first like the icon (0.20.4's twelve).
pub const COLOURS: [i32; 12] = [
    0xFF2F_7D4A_u32 as i32,
    0xFF1F_5FAF_u32 as i32,
    0xFFE2_513B_u32 as i32,
    0xFF7A_3E9D_u32 as i32,
    0xFFF5_B841_u32 as i32,
    0xFF2B_6A72_u32 as i32,
    0xFFB8_432F_u32 as i32,
    0xFF1E_3A5F_u32 as i32,
    0xFF3A_3330_u32 as i32,
    0xFFC0_265E_u32 as i32,
    0xFF5C_3A21_u32 as i32,
    0xFF6B_7F2A_u32 as i32,
];
/// The longest name (0.20.4's Save cuts it to this).
pub const MAX_NAME: usize = 80;
/// The longest note.
pub const MAX_NOTE: usize = 4000;

/// The keys 0.20.4 reads; anything else is kept as it came.
const KNOWN: [&str; 32] = [
    "id",
    "kind",
    "name",
    "number",
    "format",
    "shown",
    "colour",
    "group",
    "note",
    "balance",
    "unit",
    "from",
    "expiry",
    "starred",
    "archived",
    "front",
    "back",
    "pass",
    "when",
    "where",
    "made",
    "frontFile",
    "backFile",
    "passFile",
    "used",
    "uses",
    "share",
    "local",
    "owner",
    "rev",
    "dirty",
    "deleted",
];

/// A card, pass or ID card.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// Its id, the same on every phone and on Plenty Connect.
    pub id: String,
    /// [`CARD`], [`PASS`] or [`ID`].
    pub kind: String,
    /// Its name.
    pub name: String,
    /// What the barcode holds (the card number for most cards).
    pub number: String,
    /// A ZXing format name ("QR_CODE", "EAN_13"...), or [`NO_BARCODE`].
    pub format: String,
    /// The words shown under the barcode, when they're not the number.
    pub shown: String,
    /// Its colour, 0xAARRGGBB.
    pub colour: i32,
    /// Its group's name, or "".
    pub group: String,
    /// Notes.
    pub note: String,
    /// A balance as written ("1240", "25.50").
    pub balance: String,
    /// What the balance is in: "points", a currency code ("AUD"), or "".
    pub unit: String,
    /// Valid from (ms).
    pub from: Option<i64>,
    /// Expires (ms).
    pub expiry: Option<i64>,
    /// Starred: first in the list.
    pub starred: bool,
    /// Archived.
    pub archived: bool,
    /// The front photo's file on this phone.
    pub front: String,
    /// The back photo's file.
    pub back: String,
    /// The .pkpass file.
    pub pass: String,
    /// The front photo's hash on Plenty Connect.
    pub front_hash: String,
    /// The back photo's hash.
    pub back_hash: String,
    /// The .pkpass's hash.
    pub pass_hash: String,
    /// A pass's time (ms).
    pub when_at: Option<i64>,
    /// Where (a gate, a venue).
    pub where_: String,
    /// When it was made (ms).
    pub made: i64,
    /// When it was last opened (ms).
    pub used: i64,
    /// How many times it's been opened.
    pub uses: i64,
    /// Who it's shared with ("private", "household:view", "people:<id>=edit"...); an ID card is always private.
    pub share: String,
    /// Kept on this phone only.
    pub local: bool,
    /// "" for yours, or another person's id (or "household").
    pub owner: String,
    /// Its revision on Plenty Connect.
    pub rev: i64,
    /// Changed here and not yet sent.
    pub dirty: bool,
    /// Deleted here, waiting to tell the server.
    pub deleted: bool,
    /// Each Update balance (handover §6.2), oldest first.
    pub history: Vec<Line>,
    /// Fields this version doesn't know, kept as they came.
    pub extra: Map<String, Value>,
}

impl Card {
    /// A new card with 0.20.4's defaults.
    pub fn new(name: &str, made: i64) -> Card {
        Card {
            id: new_id(),
            kind: CARD.into(),
            name: name.into(),
            number: String::new(),
            format: NO_BARCODE.into(),
            shown: String::new(),
            colour: DEFAULT_COLOUR,
            group: String::new(),
            note: String::new(),
            balance: String::new(),
            unit: String::new(),
            from: None,
            expiry: None,
            starred: false,
            archived: false,
            front: String::new(),
            back: String::new(),
            pass: String::new(),
            front_hash: String::new(),
            back_hash: String::new(),
            pass_hash: String::new(),
            when_at: None,
            where_: String::new(),
            made,
            used: 0,
            uses: 0,
            share: PRIVATE.into(),
            local: false,
            owner: String::new(),
            rev: 0,
            dirty: true,
            deleted: false,
            history: Vec::new(),
            extra: Map::new(),
        }
    }

    /// An ID card.
    pub fn is_id(&self) -> bool {
        self.kind == ID
    }

    /// A pass or ticket.
    pub fn is_pass(&self) -> bool {
        self.kind == PASS
    }

    /// Yours (not someone else's shared with you).
    pub fn is_mine(&self) -> bool {
        self.owner.is_empty()
    }

    /// Shared with the household or chosen people.
    pub fn shared(&self) -> bool {
        self.share.starts_with("household") || self.share.starts_with("people:")
    }

    /// It has a barcode to draw.
    pub fn has_barcode(&self) -> bool {
        self.format != NO_BARCODE && !self.number.is_empty()
    }

    /// What's printed under the barcode.
    pub fn caption(&self) -> &str {
        if self.shown.is_empty() {
            &self.number
        } else {
            &self.shown
        }
    }

    /// A card that holds money (a gift card): its balance is in a currency.
    pub fn is_money(&self) -> bool {
        crate::balance::is_currency(&self.unit)
    }

    /// The balance as a number, or nothing.
    pub fn balance_value(&self) -> Option<crate::balance::Dec> {
        crate::balance::parse(&self.balance)
    }

    /// The share as it's kept: an ID card is always private.
    pub fn kept_share(&self) -> &str {
        if self.is_id() {
            PRIVATE
        } else {
            &self.share
        }
    }

    /// What Plenty Connect keeps (0.20.4's `serverData`: files by their hashes, a date taken off sent as null so
    /// the server doesn't keep the old one), then `history` when there is one and fields from elsewhere.
    pub fn server_data(&self) -> Map<String, Value> {
        let mut o = self.known_data();
        for (k, v) in &self.extra {
            o.entry(k.clone()).or_insert_with(|| v.clone());
        }
        o
    }

    /// [`Card::server_data`] without fields from elsewhere (what files carry).
    fn known_data(&self) -> Map<String, Value> {
        let mut o = Map::new();
        o.insert("kind".into(), Value::from(self.kind.as_str()));
        o.insert("name".into(), Value::from(self.name.as_str()));
        o.insert("number".into(), Value::from(self.number.as_str()));
        o.insert("format".into(), Value::from(self.format.as_str()));
        o.insert("shown".into(), Value::from(self.shown.as_str()));
        o.insert("colour".into(), Value::from(hex(self.colour)));
        o.insert("group".into(), Value::from(self.group.as_str()));
        o.insert("note".into(), Value::from(self.note.as_str()));
        o.insert("balance".into(), Value::from(self.balance.as_str()));
        o.insert("unit".into(), Value::from(self.unit.as_str()));
        o.insert("from".into(), opt(self.from));
        o.insert("expiry".into(), opt(self.expiry));
        o.insert("starred".into(), Value::from(self.starred));
        o.insert("archived".into(), Value::from(self.archived));
        o.insert("front".into(), Value::from(self.front_hash.as_str()));
        o.insert("back".into(), Value::from(self.back_hash.as_str()));
        o.insert("pass".into(), Value::from(self.pass_hash.as_str()));
        o.insert("when".into(), opt(self.when_at));
        o.insert("where".into(), Value::from(self.where_.as_str()));
        o.insert("made".into(), Value::from(self.made));
        if !self.history.is_empty() {
            o.insert("history".into(), history::to_json(&self.history));
        }
        o
    }

    /// Everything, for the list file (0.20.4's `toJson`): the id, the server's shape, then what only this phone
    /// knows; `with_sync` adds owner, rev, dirty and deleted.
    pub fn to_json(&self, with_sync: bool) -> Map<String, Value> {
        self.write(with_sync, true)
    }

    /// [`Card::to_json`] for files that leave the phone: no fields from elsewhere.
    pub fn to_file_json(&self, with_sync: bool) -> Map<String, Value> {
        self.write(with_sync, false)
    }

    fn write(&self, with_sync: bool, with_extra: bool) -> Map<String, Value> {
        let mut o = Map::new();
        o.insert("id".into(), Value::from(self.id.as_str()));
        let data = if with_extra {
            self.server_data()
        } else {
            self.known_data()
        };
        o.extend(data);
        o.insert("frontFile".into(), Value::from(self.front.as_str()));
        o.insert("backFile".into(), Value::from(self.back.as_str()));
        o.insert("passFile".into(), Value::from(self.pass.as_str()));
        o.insert("used".into(), Value::from(self.used));
        o.insert("uses".into(), Value::from(self.uses));
        o.insert("share".into(), Value::from(self.share.as_str()));
        o.insert("local".into(), Value::from(self.local));
        if with_sync {
            o.insert("owner".into(), Value::from(self.owner.as_str()));
            o.insert("rev".into(), Value::from(self.rev));
            o.insert("dirty".into(), Value::from(self.dirty));
            o.insert("deleted".into(), Value::from(self.deleted));
        }
        o
    }

    /// From the list file or a backup ([`Card::to_json`]), or from the server ([`Card::server_data`], with `id`
    /// given), as 0.20.4 read them: a kind it doesn't know is a card, a missing name is "Card", any spelling of a
    /// format, an ID card is always private. `now` stands in for a missing `made`.
    pub fn from_json(o: &Map<String, Value>, id: Option<&str>, now: i64) -> Card {
        let kind = match str_of(o, "kind").as_str() {
            k @ (CARD | PASS | ID) => k.to_string(),
            _ => CARD.to_string(),
        };
        let id = match id {
            Some(i) => i.to_string(),
            None => Some(str_of(o, "id"))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(new_id),
        };
        let name = Some(str_of(o, "name"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Card".into());
        let format = barcode::normalise(
            &Some(str_of(o, "format"))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| NO_BARCODE.into()),
        );
        let share = if kind == ID {
            PRIVATE.to_string()
        } else {
            Some(str_of(o, "share"))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if bool_of(o, "shared") {
                        HOUSEHOLD.into()
                    } else {
                        PRIVATE.into()
                    }
                })
        };
        let extra = o
            .iter()
            .filter(|(k, _)| !KNOWN.contains(&k.as_str()) && *k != "history" && *k != "shared")
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        Card {
            id,
            kind,
            name,
            number: str_of(o, "number"),
            format,
            shown: str_of(o, "shown"),
            colour: parse_colour(&str_of(o, "colour")).unwrap_or(DEFAULT_COLOUR),
            group: str_of(o, "group"),
            note: str_of(o, "note"),
            balance: str_of(o, "balance"),
            unit: str_of(o, "unit"),
            from: long_of(o, "from"),
            expiry: long_of(o, "expiry"),
            starred: bool_of(o, "starred"),
            archived: bool_of(o, "archived"),
            front: str_of(o, "frontFile"),
            back: str_of(o, "backFile"),
            pass: str_of(o, "passFile"),
            front_hash: str_of(o, "front"),
            back_hash: str_of(o, "back"),
            pass_hash: str_of(o, "pass"),
            when_at: long_of(o, "when"),
            where_: str_of(o, "where"),
            made: long_of(o, "made").unwrap_or(now),
            used: long_of(o, "used").unwrap_or(0),
            uses: int_of(o, "uses").unwrap_or(0),
            share,
            local: bool_of(o, "local"),
            owner: str_of(o, "owner"),
            rev: long_of(o, "rev").unwrap_or(0),
            dirty: bool_strict(o, "dirty").unwrap_or(true),
            deleted: bool_of(o, "deleted"),
            history: o.get("history").map(history::from_json).unwrap_or_default(),
            extra,
        }
    }

    /// The kind in words ("Card", "Pass or ticket", "ID card").
    pub fn kind_words(&self) -> String {
        crate::words::w(match self.kind.as_str() {
            PASS => "w_kind_pass",
            ID => "w_kind_id",
            _ => "w_kind_card",
        })
    }
}

fn opt(v: Option<i64>) -> Value {
    v.map(Value::from).unwrap_or(Value::Null)
}

/// "#RRGGBB" (0.20.4's `hex`: the colour without its alpha).
pub fn hex(c: i32) -> String {
    format!("#{:06X}", c & 0x00FF_FFFF)
}

/// "#RRGGBB" (alpha made full) or "#AARRGGBB", the "#" optional; anything else is nothing.
pub fn parse_colour(s: &str) -> Option<i32> {
    let t = s.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    let n = crate::json::len_utf16(t);
    if n != 6 && n != 8 {
        return None;
    }
    // Kotlin's toLongOrNull(16): an optional sign, then hex digits
    let v = i64::from_str_radix(t, 16).ok()?;
    if n == 6 {
        Some((0xFF00_0000_i64 | v) as i32)
    } else {
        Some(v as i32)
    }
}

/// The colour 0.20.4 gave a card from another app with none: one of [`COLOURS`] by the name's Java hash.
pub fn colour_for(name: &str) -> i32 {
    let i = crate::json::floor_mod(crate::json::java_hash(name), COLOURS.len());
    COLOURS.get(i).copied().unwrap_or(DEFAULT_COLOUR)
}

/// A fresh id, shaped like 0.20.4's (a random UUID, version 4).
pub fn new_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut words = [0u64; 2];
    for w in &mut words {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(N.fetch_add(1, Ordering::Relaxed));
        if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write_u128(t.as_nanos());
        }
        *w = h.finish();
    }
    let [a, b] = words;
    let a = (a & 0xFFFF_FFFF_FFFF_0FFF) | 0x0000_0000_0000_4000;
    let b = (b & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xFFFF,
        a & 0xFFFF,
        b >> 48,
        b & 0xFFFF_FFFF_FFFF
    )
}

/// A card coming in from a file, with its pictures and pass (the store saves them).
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    /// The card.
    pub card: Card,
    /// The front photo.
    pub front: Option<Vec<u8>>,
    /// The back photo.
    pub back: Option<Vec<u8>>,
    /// The .pkpass.
    pub pass: Option<Vec<u8>>,
}

impl Incoming {
    /// A card with no files.
    pub fn bare(card: Card) -> Incoming {
        Incoming {
            card,
            front: None,
            back: None,
            pass: None,
        }
    }
}

/// A card going out to a file, with its pictures and pass read from the phone.
pub type Outgoing = Incoming;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn o(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn colours_as_0_20_4() {
        assert_eq!(hex(DEFAULT_COLOUR), "#5C3A21");
        assert_eq!(parse_colour("#2F7D4A"), Some(COLOURS[0]));
        assert_eq!(parse_colour("802F7D4A"), Some(0x802F_7D4A_u32 as i32));
        assert_eq!(parse_colour(" #1f5faf "), Some(COLOURS[1]));
        assert_eq!(parse_colour("#12345"), None);
        assert_eq!(parse_colour("zzzzzz"), None);
        assert_eq!(parse_colour(""), None);
        assert!(COLOURS.contains(&colour_for("FreshMart Rewards")));
        assert_eq!(
            colour_for("Hello"),
            COLOURS[crate::json::floor_mod(69_609_650, 12)]
        );
    }

    #[test]
    fn ids_look_like_uuids() {
        let a = new_id();
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert_ne!(a, new_id());
    }

    #[test]
    fn read_as_0_20_4_read_it() {
        let c = Card::from_json(
            &o(
                json!({"kind": "loyalty", "format": "PKBarcodeFormatQR", "number": "1", "uses": "2", "shared": true}),
            ),
            None,
            99,
        );
        assert_eq!(
            (c.kind.as_str(), c.name.as_str(), c.format.as_str()),
            (CARD, "Card", "QR_CODE")
        );
        assert_eq!(
            (c.made, c.uses, c.share.as_str(), c.dirty),
            (99, 2, HOUSEHOLD, true)
        );
        let id = Card::from_json(
            &o(json!({"kind": "id", "share": "household", "dirty": false})),
            Some("x"),
            0,
        );
        assert_eq!(
            (id.id.as_str(), id.share.as_str(), id.dirty),
            ("x", PRIVATE, false)
        );
        assert!(Card::from_json(&o(json!({})), None, 0).format == NO_BARCODE);
    }

    #[test]
    fn unknown_fields_and_history_kept() {
        let c = Card::from_json(
            &o(
                json!({"name": "Gift", "balance": "27.50", "unit": "AUD", "future": {"a": 1},
                      "history": [{"at": 5, "was": "50.00", "now": "27.50"}]}),
            ),
            None,
            0,
        );
        assert_eq!(c.extra.get("future"), Some(&json!({"a": 1})));
        assert_eq!(c.history.len(), 1);
        let s = c.server_data();
        assert_eq!(s.get("future"), Some(&json!({"a": 1})));
        assert_eq!(
            s.get("history"),
            Some(&json!([{"at": 5, "was": "50.00", "now": "27.50"}]))
        );
        assert!(c.to_file_json(false).get("future").is_none());
        assert!(c.to_file_json(false).get("history").is_some());
        assert!(c.is_money() && c.balance_value().is_some());
    }

    #[test]
    fn written_in_0_20_4s_order() {
        let mut c = Card::new("A", 7);
        c.id = "i".into();
        let keys: Vec<String> = c.to_json(true).keys().cloned().collect();
        assert_eq!(
            keys,
            [
                "id",
                "kind",
                "name",
                "number",
                "format",
                "shown",
                "colour",
                "group",
                "note",
                "balance",
                "unit",
                "from",
                "expiry",
                "starred",
                "archived",
                "front",
                "back",
                "pass",
                "when",
                "where",
                "made",
                "frontFile",
                "backFile",
                "passFile",
                "used",
                "uses",
                "share",
                "local",
                "owner",
                "rev",
                "dirty",
                "deleted"
            ]
        );
        assert_eq!(c.server_data().get("from"), Some(&Value::Null));
        assert_eq!(c.to_json(false).len(), 28);
    }

    #[test]
    fn facts() {
        let mut c = Card::new("A", 0);
        assert!(!c.has_barcode());
        c.number = "123".into();
        c.format = "CODE_128".into();
        assert!(c.has_barcode());
        assert_eq!(c.caption(), "123");
        c.shown = "1 2 3".into();
        assert_eq!(c.caption(), "1 2 3");
        c.share = "people:sarah=edit".into();
        assert!(c.shared());
        c.kind = ID.into();
        assert_eq!(c.kept_share(), PRIVATE);
        assert_eq!(c.kind_words(), "ID card");
    }
}
