//! Wallet's settings (0.20.4's `WalletPrefs`): every key, its default and range, the choices each page offers, the
//! two ID card settings that a file can turn on but never off, the keys that are this phone's own and never leave
//! it, and Reset. Kept in Plenty Core's store under the same file name, `plenty_wallet`.

use serde_json::{Map, Value};

use crate::format::{money_whole, Region};
use crate::json::len_utf16;
use crate::words::{count, fill, w};

/// The settings file's name (shared prefs `plenty_wallet`).
pub const FILE: &str = "plenty_wallet";
/// "Lock ID cards".
pub const LOCK_IDS: &str = "lock_ids";
/// "Keep ID cards on this phone only".
pub const IDS_PHONE_ONLY: &str = "ids_phone_only";
/// The settings a file can only turn on (to `true`), never off.
pub const PROTECTED: [&str; 2] = [LOCK_IDS, IDS_PHONE_ONLY];
/// This phone's own, never in a settings file, a backup or sync: the group being shown, the ID cards this phone
/// made phone-only, and which reminders have come (`reminded_<key>`).
pub const PHONE_ONLY: [&str; 3] = ["filter", "ids_made_local", "reminded_*"];
/// The settings the on-the-day pass reminders are set from (a change sets the alarm again).
pub const PASS_REMINDER_KEYS: [&str; 3] = ["pass_reminders", "flight_lead", "event_lead"];
/// "Order": Most used first, A to Z, Newest first.
pub const SORTS: [&str; 3] = ["used", "name", "added"];
/// "Look": Stacked like a wallet, A list.
pub const LOOKS: [&str; 2] = ["stack", "list"];
/// "Pass updates": Never, On Wi-Fi, Any connection.
pub const PASS_UPDATES: [&str; 3] = ["off", "wifi", "any"];
/// The groups to start with.
pub const DEFAULT_GROUPS: &str = "Shopping\nTickets\nID\nFuel";
/// The longest group name typed (New group, Rename).
pub const GROUP_NAME_MAX: usize = 30;
/// "Before a flight" choices (minutes).
pub const FLIGHT_LEADS: [i64; 4] = [60, 120, 180, 240];
/// "Before anything else" choices (minutes).
pub const EVENT_LEADS: [i64; 4] = [30, 60, 120, 180];
/// "Before a card runs out" choices (days; 0 is never).
pub const EXPIRY_DAYS: [i64; 4] = [0, 7, 14, 30];
/// "Running low at" choices (whole amounts in Format's money).
pub const GIFT_LOWS: [i64; 4] = [5, 10, 20, 50];
/// What's kept where on this phone (for What's stored).
pub const STORED: [&str; 4] = [
    "shared_prefs/plenty_wallet.xml",
    "files/wallet.json",
    "files/wallet-files/",
    "files/wallet-bin/",
];

/// A value of a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    /// A switch.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A choice or text.
    Text(&'static str),
}

/// Every setting you can change with its default, in 0.20.4's order (`WalletPrefs.DEFAULTS`).
pub const DEFAULTS: [(&str, Val); 14] = [
    ("brightness", Val::Bool(true)),
    ("screen_on", Val::Bool(true)),
    (IDS_PHONE_ONLY, Val::Bool(false)),
    (LOCK_IDS, Val::Bool(true)),
    ("sort", Val::Text("used")),
    ("look", Val::Text("stack")),
    ("groups", Val::Text(DEFAULT_GROUPS)),
    ("pass_reminders", Val::Bool(true)),
    ("expiry_days", Val::Int(14)),
    ("pass_updates", Val::Text("any")),
    ("flight_lead", Val::Int(180)),
    ("event_lead", Val::Int(120)),
    ("gift_reminders", Val::Bool(false)),
    ("gift_low", Val::Int(10)),
];

/// The range a number setting is held to when it's read.
pub fn range(key: &str) -> Option<(i64, i64)> {
    match key {
        "expiry_days" => Some((0, 365)),
        "flight_lead" | "event_lead" => Some((0, 24 * 60)),
        "gift_low" => Some((0, 100_000)),
        _ => None,
    }
}

/// Whether a key is this phone's own.
pub fn is_phone_only(key: &str) -> bool {
    PHONE_ONLY.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => key.starts_with(prefix),
        None => *p == key,
    })
}

/// Whether a text value is allowed for a key (0.20.4's rules for a settings file).
pub fn text_ok(key: &str, v: &str) -> bool {
    match key {
        "sort" => SORTS.contains(&v),
        "look" => LOOKS.contains(&v),
        "pass_updates" => PASS_UPDATES.contains(&v),
        "groups" => len_utf16(v) <= 4000 && v.split('\n').all(|g| len_utf16(g) <= 100),
        _ => true,
    }
}

/// Wallet's settings, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Full brightness while a barcode shows.
    pub brightness: bool,
    /// Keep the screen on while a card is open.
    pub screen_on: bool,
    /// Keep ID cards on this phone only.
    pub ids_phone_only: bool,
    /// Lock ID cards.
    pub lock_ids: bool,
    /// "used", "name" or "added".
    pub sort: String,
    /// "stack" or "list".
    pub look: String,
    /// Your groups, in the order made.
    pub groups: Vec<String>,
    /// On the day of a pass.
    pub pass_reminders: bool,
    /// Days before a card runs out (0: never).
    pub expiry_days: i64,
    /// "any", "wifi" or "off".
    pub pass_updates: String,
    /// Minutes before a flight.
    pub flight_lead: i64,
    /// Minutes before anything else.
    pub event_lead: i64,
    /// Gift card balance reminders.
    pub gift_reminders: bool,
    /// Running low at (whole amount).
    pub gift_low: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings::from_map(&Map::new())
    }
}

fn groups_of(text: &str) -> Vec<String> {
    text.split('\n')
        .filter(|g| !g.trim().is_empty())
        .map(str::to_string)
        .collect()
}

impl Settings {
    /// From stored values (`key → JSON value`), each read as 0.20.4's getters did: a choice it doesn't know is the
    /// default, a number held to its range.
    pub fn from_map(m: &Map<String, Value>) -> Settings {
        let b = |k: &str, d: bool| m.get(k).and_then(Value::as_bool).unwrap_or(d);
        let i = |k: &str, d: i64| {
            let v = m.get(k).and_then(Value::as_i64).unwrap_or(d);
            match range(k) {
                Some((lo, hi)) => v.clamp(lo, hi),
                None => v,
            }
        };
        let choice = |k: &str, allowed: &[&str], d: &str| {
            m.get(k)
                .and_then(Value::as_str)
                .filter(|v| allowed.contains(v))
                .unwrap_or(d)
                .to_string()
        };
        Settings {
            brightness: b("brightness", true),
            screen_on: b("screen_on", true),
            ids_phone_only: b(IDS_PHONE_ONLY, false),
            lock_ids: b(LOCK_IDS, true),
            sort: choice("sort", &SORTS, "used"),
            look: choice("look", &LOOKS, "stack"),
            groups: groups_of(
                m.get("groups")
                    .and_then(Value::as_str)
                    .unwrap_or(DEFAULT_GROUPS),
            ),
            pass_reminders: b("pass_reminders", true),
            expiry_days: i("expiry_days", 14),
            pass_updates: choice("pass_updates", &PASS_UPDATES, "any"),
            flight_lead: i("flight_lead", 180),
            event_lead: i("event_lead", 120),
            gift_reminders: b("gift_reminders", false),
            gift_low: i("gift_low", 10),
        }
    }

    /// Every setting as stored (`groups` newline-separated), in [`DEFAULTS`]' order.
    pub fn to_map(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("brightness".into(), Value::from(self.brightness));
        m.insert("screen_on".into(), Value::from(self.screen_on));
        m.insert(IDS_PHONE_ONLY.into(), Value::from(self.ids_phone_only));
        m.insert(LOCK_IDS.into(), Value::from(self.lock_ids));
        m.insert("sort".into(), Value::from(self.sort.as_str()));
        m.insert("look".into(), Value::from(self.look.as_str()));
        m.insert("groups".into(), Value::from(self.groups.join("\n")));
        m.insert("pass_reminders".into(), Value::from(self.pass_reminders));
        m.insert("expiry_days".into(), Value::from(self.expiry_days));
        m.insert(
            "pass_updates".into(),
            Value::from(self.pass_updates.as_str()),
        );
        m.insert("flight_lead".into(), Value::from(self.flight_lead));
        m.insert("event_lead".into(), Value::from(self.event_lead));
        m.insert("gift_reminders".into(), Value::from(self.gift_reminders));
        m.insert("gift_low".into(), Value::from(self.gift_low));
        m
    }

    /// Settings from a file, Transfer between devices or your other device, laid over these: keys it doesn't know
    /// and this phone's own are left out, a value of the wrong kind or a choice it doesn't allow is left out, and
    /// Lock ID cards and Keep ID cards on this phone only can be turned on, never off. Whether any of the pass
    /// reminder settings changed (the alarm is set again).
    pub fn apply_file(&mut self, incoming: &Map<String, Value>) -> bool {
        let mut m = self.to_map();
        let before = self.clone();
        for (k, v) in incoming {
            if is_phone_only(k) {
                continue;
            }
            let Some((_, d)) = DEFAULTS.iter().find(|(key, _)| key == k) else {
                continue;
            };
            let ok = match d {
                Val::Bool(_) => v.is_boolean(),
                Val::Int(_) => v.is_i64(),
                Val::Text(_) => v.as_str().is_some_and(|s| text_ok(k, s)),
            };
            if !ok {
                continue;
            }
            if PROTECTED.contains(&k.as_str()) && v.as_bool() != Some(true) {
                continue;
            }
            m.insert(k.clone(), v.clone());
        }
        *self = Settings::from_map(&m);
        before.pass_reminders != self.pass_reminders
            || before.flight_lead != self.flight_lead
            || before.event_lead != self.event_lead
    }

    /// Reset all settings: every default again, except the two ID card settings (and never the cards).
    pub fn reset(&self) -> Settings {
        Settings {
            lock_ids: self.lock_ids,
            ids_phone_only: self.ids_phone_only,
            ..Settings::default()
        }
    }

    /// New group: the name typed, trimmed and cut to 30, added to the end if it's new. The name, or nothing when
    /// it was blank.
    pub fn new_group(&mut self, typed: &str) -> Option<String> {
        let g = crate::json::take_utf16(typed.trim(), GROUP_NAME_MAX);
        if g.is_empty() {
            return None;
        }
        if !self.groups.contains(&g) {
            self.groups.push(g.clone());
        }
        Some(g)
    }

    /// Rename a group (0.20.4's): in its place, or added when the old one wasn't in your list; never twice. The
    /// new name, or nothing when it's blank or the same.
    pub fn rename_group(&mut self, old: &str, typed: &str) -> Option<String> {
        let g = crate::json::take_utf16(typed.trim(), GROUP_NAME_MAX);
        if g.is_empty() || g == old {
            return None;
        }
        let mut list: Vec<String> = self
            .groups
            .iter()
            .map(|x| if x == old { g.clone() } else { x.clone() })
            .collect();
        if !list.contains(&g) {
            list.push(g.clone());
        }
        let mut seen = Vec::new();
        list.retain(|x| {
            let new = !seen.contains(x);
            seen.push(x.clone());
            new
        });
        self.groups = list;
        Some(g)
    }

    /// Remove the group (its cards stay, without a group: the store does that).
    pub fn remove_group(&mut self, g: &str) {
        self.groups.retain(|x| x != g);
    }

    /// Turning Lock ID cards off asks for the fingerprint, face or phone PIN first; on just turns it on.
    pub fn lock_change_needs_unlock(&self, on: bool) -> bool {
        !on && self.lock_ids
    }

    /// Turning phone-only on shows the confirm ("Keep them here"); off doesn't.
    pub fn phone_only_change_needs_confirm(&self, on: bool) -> bool {
        on && !self.ids_phone_only
    }

    /// The ID line under the ID card settings.
    pub fn id_line(&self) -> String {
        w(if self.ids_phone_only {
            "w_id_private_phone"
        } else {
            "w_id_private"
        })
    }
}

/// A row on one of Wallet's own pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Its key.
    pub key: &'static str,
    /// Its name.
    pub title: String,
    /// The ⓘ words, if any.
    pub info: Option<String>,
    /// A switch, or the choices (value as stored, words).
    pub choices: Option<Vec<(Val, String)>>,
    /// Shown now (a lead time only while its reminder is on).
    pub visible: bool,
}

fn row(
    key: &'static str,
    title: &str,
    info: Option<&str>,
    choices: Option<Vec<(Val, String)>>,
) -> Row {
    Row {
        key,
        title: w(title),
        info: info.map(w),
        choices,
        visible: true,
    }
}

/// "4 hours before" / "30 minutes before".
pub fn lead_words(minutes: i64) -> String {
    if minutes % 60 == 0 {
        count("w_hours_before", minutes / 60)
    } else {
        fill("w_minutes_before", &[&minutes.to_string()])
    }
}

/// Settings › Showing a card: At the till (Full brightness, Keep the screen on), Your cards (Look, Order).
pub fn showing_rows() -> Vec<(String, Vec<Row>)> {
    vec![
        (
            w("w_s_at_the_till"),
            vec![
                row(
                    "brightness",
                    "w_brightness",
                    Some("w_brightness_info"),
                    None,
                ),
                row("screen_on", "w_screen_on", Some("w_screen_on_info"), None),
            ],
        ),
        (
            w("w_s_your_cards"),
            vec![
                row(
                    "look",
                    "w_look",
                    Some("w_look_info"),
                    Some(vec![
                        (Val::Text("stack"), w("w_look_stack")),
                        (Val::Text("list"), w("w_look_list")),
                    ]),
                ),
                row(
                    "sort",
                    "w_sort",
                    None,
                    Some(vec![
                        (Val::Text("used"), w("w_sort_used")),
                        (Val::Text("name"), w("w_sort_name")),
                        (Val::Text("added"), w("w_sort_added")),
                    ]),
                ),
            ],
        ),
    ]
}

/// Settings › Notifications: Passes and tickets, Cards, Gift cards, with the amounts in Format's money.
pub fn notification_rows(s: &Settings, r: &Region) -> Vec<(String, Vec<Row>)> {
    let mut flight = row(
        "flight_lead",
        "w_lead_flight",
        Some("w_lead_flight_info"),
        Some(
            FLIGHT_LEADS
                .iter()
                .map(|m| (Val::Int(*m), lead_words(*m)))
                .collect(),
        ),
    );
    flight.visible = s.pass_reminders;
    let mut event = row(
        "event_lead",
        "w_lead_event",
        Some("w_lead_event_info"),
        Some(
            EVENT_LEADS
                .iter()
                .map(|m| (Val::Int(*m), lead_words(*m)))
                .collect(),
        ),
    );
    event.visible = s.pass_reminders;
    let expiry_words = [
        "w_never",
        "w_week_before",
        "w_two_weeks_before",
        "w_month_before",
    ];
    let mut low = row(
        "gift_low",
        "w_gift_low",
        Some("w_gift_low_info"),
        Some(
            GIFT_LOWS
                .iter()
                .map(|v| (Val::Int(*v), fill("w_gift_low_at", &[&money_whole(*v, r)])))
                .collect(),
        ),
    );
    low.visible = s.gift_reminders;
    vec![
        (
            w("w_s_passes"),
            vec![
                row(
                    "pass_reminders",
                    "w_remind_passes",
                    Some("w_remind_passes_info"),
                    None,
                ),
                flight,
                event,
            ],
        ),
        (
            w("w_s_cards"),
            vec![row(
                "expiry_days",
                "w_remind_expiry_row",
                Some("w_remind_expiry_info"),
                Some(
                    EXPIRY_DAYS
                        .iter()
                        .zip(expiry_words)
                        .map(|(d, k)| (Val::Int(*d), w(k)))
                        .collect(),
                ),
            )],
        ),
        (
            w("w_s_gift_cards"),
            vec![
                row(
                    "gift_reminders",
                    "w_remind_gift",
                    Some("w_remind_gift_info"),
                    None,
                ),
                low,
            ],
        ),
    ]
}

/// Settings › Pass updates: the choice, with Check now and the note beside it on the page.
pub fn pass_update_rows() -> Vec<Row> {
    vec![row(
        "pass_updates",
        "w_p_updates",
        Some("w_updates_info"),
        Some(vec![
            (Val::Text("any"), w("w_updates_any")),
            (Val::Text("wifi"), w("w_updates_wifi")),
            (Val::Text("off"), w("w_updates_off")),
        ]),
    )]
}

/// Settings › Privacy and security › ID cards: Lock ID cards, Keep ID cards on this phone only (and the ID line,
/// [`Settings::id_line`]).
pub fn id_rows() -> Vec<Row> {
    vec![
        row(LOCK_IDS, "w_lock_ids", Some("w_lock_ids_info"), None),
        row(
            IDS_PHONE_ONLY,
            "w_ids_phone_only",
            Some("w_ids_phone_only_info"),
            None,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn m(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn defaults_as_0_20_4() {
        let s = Settings::default();
        assert!(s.brightness && s.screen_on && s.lock_ids && s.pass_reminders);
        assert!(!s.ids_phone_only && !s.gift_reminders);
        assert_eq!(
            (s.sort.as_str(), s.look.as_str(), s.pass_updates.as_str()),
            ("used", "stack", "any")
        );
        assert_eq!(s.groups, ["Shopping", "Tickets", "ID", "Fuel"]);
        assert_eq!(
            (s.expiry_days, s.flight_lead, s.event_lead, s.gift_low),
            (14, 180, 120, 10)
        );
        assert_eq!(Settings::from_map(&s.to_map()), s);
        let keys: Vec<&str> = DEFAULTS.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            s.to_map().keys().map(String::as_str).collect::<Vec<_>>()
        );
    }

    #[test]
    fn read_leniently() {
        let s = Settings::from_map(&m(
            json!({"sort": "random", "expiry_days": 999, "flight_lead": -5, "gift_low": 1_000_000, "groups": "A\n\n  \nB", "look": 3}),
        ));
        assert_eq!(
            (
                s.sort.as_str(),
                s.expiry_days,
                s.flight_lead,
                s.gift_low,
                s.look.as_str()
            ),
            ("used", 365, 0, 100_000, "stack")
        );
        assert_eq!(s.groups, ["A", "B"]);
    }

    #[test]
    fn a_settings_file_can_only_turn_the_id_settings_on() {
        let mut s = Settings::default();
        let changed = s.apply_file(&m(json!({"lock_ids": false, "ids_phone_only": true, "sort": "name", "look": "grid", "filter": "Fuel",
                                            "reminded_x": true, "unknown": 1, "flight_lead": "60", "event_lead": 60, "groups": "x".repeat(101)})));
        assert!(changed);
        assert!(s.lock_ids && s.ids_phone_only);
        assert_eq!(
            (
                s.sort.as_str(),
                s.look.as_str(),
                s.flight_lead,
                s.event_lead
            ),
            ("name", "stack", 180, 60)
        );
        assert_eq!(s.groups.len(), 4);
        assert!(!s.apply_file(&m(json!({"ids_phone_only": false, "brightness": false}))));
        assert!(s.ids_phone_only && !s.brightness);
        let r = s.reset();
        assert!(r.ids_phone_only && r.brightness && r.sort == "used");
        assert!(
            is_phone_only("reminded_pass-1-2") && is_phone_only("filter") && !is_phone_only("sort")
        );
    }

    #[test]
    fn groups() {
        let mut s = Settings::default();
        assert_eq!(s.new_group("  Gym  ").as_deref(), Some("Gym"));
        assert_eq!(s.new_group("Gym").as_deref(), Some("Gym"));
        assert_eq!(s.new_group(" "), None);
        assert_eq!(s.groups.len(), 5);
        assert_eq!(s.new_group(&"x".repeat(40)).unwrap().len(), 30);
        assert_eq!(s.rename_group("Fuel", "Petrol").as_deref(), Some("Petrol"));
        assert_eq!(s.groups[3], "Petrol");
        assert_eq!(
            s.rename_group("Petrol", "Shopping").as_deref(),
            Some("Shopping")
        );
        assert_eq!(s.groups.iter().filter(|g| *g == "Shopping").count(), 1);
        assert_eq!(s.rename_group("Gym", "Gym"), None);
        assert_eq!(s.rename_group("Elsewhere", "Club").as_deref(), Some("Club"));
        assert_eq!(s.groups.last().map(String::as_str), Some("Club"));
        s.remove_group("Club");
        assert!(!s.groups.contains(&"Club".to_string()));
    }

    #[test]
    fn id_settings_and_pages() {
        let mut s = Settings::default();
        assert!(s.lock_change_needs_unlock(false) && !s.lock_change_needs_unlock(true));
        assert!(
            s.phone_only_change_needs_confirm(true) && !s.phone_only_change_needs_confirm(false)
        );
        assert!(s
            .id_line()
            .contains("save to your server and your other devices"));
        s.ids_phone_only = true;
        assert!(s.id_line().contains("they stay on this phone"));
        assert_eq!(lead_words(180), "3 hours before");
        assert_eq!(lead_words(60), "1 hour before");
        assert_eq!(lead_words(30), "30 minutes before");
        let r = Region::default();
        let n = notification_rows(&s, &r);
        assert_eq!(n[0].0, "Passes and tickets");
        assert!(n[0].1[1].visible && !n[2].1[1].visible);
        assert_eq!(n[2].1[1].choices.as_ref().unwrap()[1].1, "$10 or less");
        assert_eq!(
            n[1].1[0].choices.as_ref().unwrap()[2],
            (Val::Int(14), "Two weeks before".to_string())
        );
        assert_eq!(
            showing_rows()[1].1[0].choices.as_ref().unwrap()[0].1,
            "Stacked like a wallet"
        );
        assert_eq!(
            pass_update_rows()[0].choices.as_ref().unwrap()[0].1,
            "Any connection"
        );
        assert_eq!(id_rows()[1].title, "Keep ID cards on this phone only");
    }
}
