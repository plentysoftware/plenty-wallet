//! Every change people make, each followed by [`after`]: saving, reminders planned again, the widget, tile and
//! shortcuts drawn again, and a sync soon.

use plenty_ui::settings::Value as SetValue;
use serde_json::Value;
use wallet::record::{Card, Incoming};
use wallet::views::{self, SaveCheck};

use crate::keep::Wallet;
use crate::phone::{jobs, Phone};

/// After any change: save, plan reminders again, draw the widget, tile and shortcuts again, sync soon (the sync job
/// also has a short round with your other devices).
pub fn after(phone: &dyn Phone, t: &mut Wallet) {
    t.save();
    crate::remind::replan(phone, t);
    crate::widgets::changed(phone, t);
    phone.run_job(jobs::SYNC, true);
}

/// Saving without the rest (a card opened: it moves up the list, nothing to send).
pub fn opened(phone: &dyn Phone, t: &mut Wallet, id: &str) {
    t.store.used(id, phone.now());
    t.save_store();
    crate::widgets::changed(phone, t);
}

fn change(phone: &dyn Phone, t: &mut Wallet, ids: &[String], f: impl Fn(&mut Card)) -> usize {
    let mut n = 0;
    for id in ids {
        if let Some(mut c) = t.store.get(id).cloned() {
            if !c.is_mine() && !views::can_edit(&c, t.own.person.as_deref()) {
                continue;
            }
            f(&mut c);
            t.store.put(c);
            n += 1;
        }
    }
    if n > 0 {
        after(phone, t);
    }
    n
}

/// Star or take the star off.
pub fn star(phone: &dyn Phone, t: &mut Wallet, ids: &[String], on: bool) -> usize {
    change(phone, t, ids, |c| c.starred = on)
}

/// Archive, or take out of the archive.
pub fn archive(phone: &dyn Phone, t: &mut Wallet, ids: &[String], on: bool) -> usize {
    change(phone, t, ids, |c| c.archived = on)
}

/// Move to a group ("" for no group).
pub fn move_to_group(phone: &dyn Phone, t: &mut Wallet, ids: &[String], group: &str) -> usize {
    let g = group.to_string();
    change(phone, t, ids, move |c| c.group = g.clone())
}

/// What a delete did: the bin's ids, for Undo, and whether the bin should explain itself (the first delete).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deleted {
    /// The bin entries made (Undo brings them back).
    pub bin_ids: Vec<String>,
    /// How many went.
    pub count: usize,
    /// The first delete in the app: explain the bin once.
    pub explain: bool,
}

/// Delete: straight to the bin, with Undo. A card someone else shared goes too (Remove from my wallet asks first,
/// on the screen).
pub fn delete(phone: &dyn Phone, t: &mut Wallet, ids: &[String]) -> Deleted {
    let now = phone.now();
    let mut d = Deleted::default();
    let dir = t.files().map(|f| f.join(crate::keep::FILES_DIR));
    let exists = |n: &str| dir.as_ref().is_some_and(|d| d.join(n).exists());
    for id in ids {
        if let Some(e) = t.store.delete(id, &exists) {
            d.count += 1;
            if let Some(b) = t.to_bin(e, now) {
                d.bin_ids.push(b);
            }
        }
    }
    if d.count > 0 {
        d.explain = !t.own.bin_explained && t.shared.use_bin;
        t.own.bin_explained = true;
        after(phone, t);
    }
    d
}

/// Undo a delete: the cards come back with their files.
pub fn undo_delete(phone: &dyn Phone, t: &mut Wallet, bin_ids: &[String]) -> usize {
    let now = phone.now();
    let n = bin_ids
        .iter()
        .filter(|b| t.restore_from_bin(b, now))
        .count();
    if n > 0 {
        after(phone, t);
    }
    n
}

/// Bring it back (the bin page).
pub fn restore(phone: &dyn Phone, t: &mut Wallet, bin_id: &str) -> bool {
    let ok = t.restore_from_bin(bin_id, phone.now());
    if ok {
        after(phone, t);
    }
    ok
}

/// What the form brings to a save.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    /// The card as the form has it (its id kept when editing).
    pub card: Card,
    /// A new front photo (bytes), or `Some(empty)` to take it off.
    pub front: Option<Vec<u8>>,
    /// A new back photo.
    pub back: Option<Vec<u8>>,
    /// A .pkpass that came with it (a new card from a pass).
    pub pass: Option<Vec<u8>>,
    /// Editing a card already here.
    pub editing: bool,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            card: Card::new("", 0),
            front: None,
            back: None,
            pass: None,
            editing: false,
        }
    }
}

/// What a save says back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// Saved; the card's id.
    Done(String),
    /// "Give it a name first".
    NeedsName,
    /// The number can't be drawn as that barcode: offer Use Code 128.
    CantDraw,
    /// It's already in the wallet.
    AlreadyThere,
}

/// Saves the form (New card or Edit card).
pub fn save_form(phone: &dyn Phone, t: &mut Wallet, f: Form) -> Saved {
    let now = phone.now();
    match views::save_check(&f.card) {
        SaveCheck::NeedsName(_) => return Saved::NeedsName,
        SaveCheck::CantDraw(..) => return Saved::CantDraw,
        SaveCheck::Ok => {}
    }
    let mut c = views::tidy_for_save(&f.card);
    if !f.editing {
        let n = t.store.add_all(
            vec![Incoming {
                card: c.clone(),
                front: f.front.filter(|b| !b.is_empty()),
                back: f.back.filter(|b| !b.is_empty()),
                pass: f.pass,
            }],
            now,
        );
        if n == 0 {
            return Saved::AlreadyThere;
        }
        let id = t
            .store
            .all_raw()
            .last()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        after(phone, t);
        return Saved::Done(id);
    }
    let Some(old) = t.store.get(&c.id).cloned() else {
        return Saved::NeedsName;
    };
    for (what, new) in [("front", f.front), ("back", f.back)] {
        let Some(bytes) = new else { continue };
        let old_name = if what == "front" {
            &old.front
        } else {
            &old.back
        };
        let name = if bytes.is_empty() {
            String::new()
        } else {
            t.store.save_file(&c.id, what, bytes, now)
        };
        if what == "front" {
            c.front = name;
            c.front_hash.clear();
        } else {
            c.back = name;
            c.back_hash.clear();
        }
        let old_name = old_name.clone();
        t.store.put(c.clone());
        t.store.drop_file(&old_name);
    }
    // the balance changed in the form: kept in the history too
    if c.is_money() && old.balance != c.balance && !old.balance.is_empty() {
        let new_balance = c.balance.clone();
        c.balance = old.balance.clone();
        c.history = old.history.clone();
        wallet::history::set_balance(&mut c, &new_balance, now);
    }
    t.store.put(c.clone());
    after(phone, t);
    Saved::Done(c.id)
}

/// Update balance: what's left now (worked out from what was spent on the screen).
pub fn update_balance(phone: &dyn Phone, t: &mut Wallet, id: &str, left: &str) -> bool {
    let Some(mut c) = t.store.get(id).cloned() else {
        return false;
    };
    let Some(v) = wallet::balance::parse(left) else {
        return false;
    };
    let now_text = wallet::balance::write(v, c.is_money());
    wallet::history::set_balance(&mut c, &now_text, phone.now());
    t.store.put(c);
    after(phone, t);
    true
}

/// Take a balance history line off (it was a mistake): the balance stays as it is.
pub fn take_off_line(phone: &dyn Phone, t: &mut Wallet, id: &str, index: usize) -> bool {
    let Some(mut c) = t.store.get(id).cloned() else {
        return false;
    };
    if !wallet::history::take_off(&mut c, index) {
        return false;
    }
    t.store.put(c);
    after(phone, t);
    true
}

/// Where it's kept and who sees it (Who sees it).
pub fn set_place(phone: &dyn Phone, t: &mut Wallet, id: &str, share: &str, local: bool) {
    t.store.set_place(id, share, local);
    after(phone, t);
}

/// Cards from a file, a share or a scan: added beside what's here. How many were added.
pub fn add(phone: &dyn Phone, t: &mut Wallet, incoming: Vec<Incoming>) -> usize {
    let n = t.store.add_all(incoming, phone.now());
    if n > 0 {
        after(phone, t);
    }
    n
}

/// A group's change from Settings › Groups. New group: its name, or nothing when blank.
pub fn new_group(phone: &dyn Phone, t: &mut Wallet, name: &str) -> Option<String> {
    let g = t.settings.new_group(name)?;
    after(phone, t);
    Some(g)
}

/// Rename a group: the cards in it move too.
pub fn rename_group(phone: &dyn Phone, t: &mut Wallet, old: &str, name: &str) -> Option<String> {
    let g = t.settings.rename_group(old, name)?;
    views::regroup(&mut t.store, old, &g);
    if t.own.filter == old {
        t.own.filter = g.clone();
    }
    after(phone, t);
    Some(g)
}

/// Remove a group: its cards stay, just without a group.
pub fn remove_group(phone: &dyn Phone, t: &mut Wallet, g: &str) {
    t.settings.remove_group(g);
    views::regroup(&mut t.store, g, "");
    if t.own.filter == g {
        t.own.filter.clear();
    }
    after(phone, t);
}

/// What changing one of Wallet's settings needs first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// Done.
    Nothing,
    /// Turning Lock ID cards off: the fingerprint, face or phone PIN first ([`set_unlocked`]).
    Unlock,
    /// Turning Keep ID cards on this phone only on: today's confirm first ([`set_unlocked`]).
    Confirm,
}

fn json_of(v: &SetValue) -> Value {
    match v {
        SetValue::Bool(b) => Value::Bool(*b),
        SetValue::Int(i) => Value::from(*i),
        SetValue::Text(s) => Value::String(s.clone()),
    }
}

/// Sets one of Wallet's own settings from a page. The two ID card settings may need an unlock or a confirm first.
pub fn set_setting(phone: &dyn Phone, t: &mut Wallet, key: &str, v: &SetValue) -> Needs {
    if key == wallet::settings::LOCK_IDS {
        if let SetValue::Bool(on) = v {
            if t.settings.lock_change_needs_unlock(*on) {
                return Needs::Unlock;
            }
        }
    }
    if key == wallet::settings::IDS_PHONE_ONLY {
        if let SetValue::Bool(on) = v {
            if t.settings.phone_only_change_needs_confirm(*on) {
                return Needs::Confirm;
            }
        }
    }
    set_unlocked(phone, t, key, v);
    Needs::Nothing
}

/// Sets a setting once any unlock or confirm is done.
pub fn set_unlocked(phone: &dyn Phone, t: &mut Wallet, key: &str, v: &SetValue) {
    let mut m = t.settings.to_map();
    m.insert(key.to_string(), json_of(v));
    let before = t.settings.ids_phone_only;
    t.settings = wallet::settings::Settings::from_map(&m);
    if before != t.settings.ids_phone_only {
        t.store.apply_ids_phone_only(t.settings.ids_phone_only);
    }
    after(phone, t);
}

/// Settings that came from a file, Transfer between devices or another device: the ID card settings can only turn
/// on.
pub fn apply_settings_file(phone: &dyn Phone, t: &mut Wallet, m: &serde_json::Map<String, Value>) {
    let before = t.settings.ids_phone_only;
    t.settings.apply_file(m);
    if before != t.settings.ids_phone_only {
        t.store.apply_ids_phone_only(t.settings.ids_phone_only);
    }
    after(phone, t);
}

/// Reset all settings: every default again, but never the cards or the ID card settings.
pub fn reset_settings(phone: &dyn Phone, t: &mut Wallet) {
    t.settings = t.settings.reset();
    t.shared = plenty_ui::shared::Shared::default();
    after(phone, t);
}

/// The chosen chip, this phone's own.
pub fn set_filter(t: &mut Wallet, filter: &str) {
    t.own.filter = filter.to_string();
    t.save_app();
}

/// A pass the person checked by hand, or the background found newer: the card and its pass file replaced.
pub fn pass_updated(phone: &dyn Phone, t: &mut Wallet, id: &str, card: Card, pass: Vec<u8>) {
    let now = phone.now();
    let old = t.store.get(id).map(|c| c.pass.clone()).unwrap_or_default();
    let name = t.store.save_file(id, "pass", pass, now);
    let mut c = card;
    c.pass = name;
    c.pass_hash.clear();
    t.store.put(c);
    t.store.drop_file(&old);
    after(phone, t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    fn wallet_with(names: &[&str]) -> Wallet {
        let mut t = Wallet::default();
        for (i, n) in names.iter().enumerate() {
            let mut c = Card::new(n, 1);
            c.id = format!("c{i}");
            t.store.put(c);
        }
        t
    }

    #[test]
    fn star_archive_group_and_delete_with_undo() {
        let p = Fake::new();
        let mut t = wallet_with(&["FreshMart", "Gym"]);
        let ids = vec!["c0".to_string(), "c1".to_string()];
        assert_eq!(star(&p, &mut t, &ids, true), 2);
        assert!(t.store.get("c0").unwrap().starred);
        assert_eq!(archive(&p, &mut t, &ids[..1], true), 1);
        assert!(t.store.get("c0").unwrap().archived);
        assert_eq!(move_to_group(&p, &mut t, &ids[1..], "Fuel"), 1);
        assert_eq!(t.store.get("c1").unwrap().group, "Fuel");
        let d = delete(&p, &mut t, &ids);
        assert_eq!(d.count, 2);
        assert!(d.explain, "the first delete explains the bin");
        assert!(t.store.all().is_empty());
        assert_eq!(t.bin.len(), 2);
        assert_eq!(undo_delete(&p, &mut t, &d.bin_ids), 2);
        assert_eq!(t.store.all().len(), 2);
        assert!(t.bin.is_empty());
        let d2 = delete(&p, &mut t, &ids[..1]);
        assert!(!d2.explain, "only once");
        assert!(p.jobs().contains(&"sync".to_string()));
    }

    #[test]
    fn the_form_checks_and_saves() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut c = Card::new("  ", 1);
        let f = |c: &Card| Form {
            card: c.clone(),
            ..Form::default()
        };
        assert_eq!(save_form(&p, &mut t, f(&c)), Saved::NeedsName);
        c.name = "FreshMart".into();
        c.number = "12345".into();
        c.format = "EAN_13".into();
        assert_eq!(save_form(&p, &mut t, f(&c)), Saved::CantDraw);
        c.format = "CODE_128".into();
        let Saved::Done(id) = save_form(&p, &mut t, f(&c)) else {
            panic!()
        };
        assert_eq!(t.store.get(&id).unwrap().name, "FreshMart");
        assert_eq!(save_form(&p, &mut t, f(&c)), Saved::AlreadyThere);
        let mut e = t.store.get(&id).unwrap().clone();
        e.note = "Front desk".into();
        assert!(matches!(
            save_form(
                &p,
                &mut t,
                Form {
                    card: e,
                    editing: true,
                    ..Form::default()
                }
            ),
            Saved::Done(_)
        ));
        assert_eq!(t.store.get(&id).unwrap().note, "Front desk");
    }

    #[test]
    fn gift_cards_keep_their_history() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut c = Card::new("Gift", 1);
        c.id = "g".into();
        c.unit = "AUD".into();
        c.balance = "50".into();
        t.store.put(c);
        assert!(update_balance(&p, &mut t, "g", "27.50"));
        let g = t.store.get("g").unwrap();
        assert_eq!(g.balance, "27.50");
        assert!(!g.history.is_empty());
        let n = g.history.len();
        assert!(take_off_line(&p, &mut t, "g", n - 1));
        let g = t.store.get("g").unwrap();
        assert_eq!(g.balance, "27.50", "the balance stays");
        assert_eq!(g.history.len(), n - 1);
    }

    #[test]
    fn id_card_settings_are_protected() {
        let p = Fake::new();
        let mut t = Wallet::default();
        assert_eq!(
            set_setting(&p, &mut t, "lock_ids", &SetValue::Bool(false)),
            Needs::Unlock
        );
        assert!(t.settings.lock_ids);
        assert_eq!(
            set_setting(&p, &mut t, "ids_phone_only", &SetValue::Bool(true)),
            Needs::Confirm
        );
        assert!(!t.settings.ids_phone_only);
        set_unlocked(&p, &mut t, "ids_phone_only", &SetValue::Bool(true));
        assert!(t.settings.ids_phone_only && t.store.ids_phone_only);
        // a file can't turn them off
        let mut m = serde_json::Map::new();
        m.insert("ids_phone_only".into(), Value::Bool(false));
        m.insert("lock_ids".into(), Value::Bool(false));
        m.insert("sort".into(), Value::from("name"));
        apply_settings_file(&p, &mut t, &m);
        assert!(t.settings.ids_phone_only && t.settings.lock_ids);
        assert_eq!(t.settings.sort, "name");
        reset_settings(&p, &mut t);
        assert_eq!(t.settings.sort, "used");
        assert!(
            t.settings.ids_phone_only,
            "Reset keeps the ID card settings"
        );
        assert_eq!(
            set_setting(&p, &mut t, "look", &SetValue::Text("list".into())),
            Needs::Nothing
        );
        assert_eq!(t.settings.look, "list");
    }

    #[test]
    fn groups_rename_and_remove_with_their_cards() {
        let p = Fake::new();
        let mut t = wallet_with(&["Servo"]);
        move_to_group(&p, &mut t, &["c0".into()], "Fuel");
        set_filter(&mut t, "Fuel");
        assert_eq!(
            rename_group(&p, &mut t, "Fuel", "Petrol").as_deref(),
            Some("Petrol")
        );
        assert_eq!(t.store.get("c0").unwrap().group, "Petrol");
        assert_eq!(t.own.filter, "Petrol");
        remove_group(&p, &mut t, "Petrol");
        assert_eq!(t.store.get("c0").unwrap().group, "");
        assert_eq!(t.own.filter, "");
        assert_eq!(new_group(&p, &mut t, "  ").as_deref(), None);
        assert_eq!(new_group(&p, &mut t, "Gyms").as_deref(), Some("Gyms"));
        assert!(t.settings.groups.contains(&"Gyms".to_string()));
    }
}
