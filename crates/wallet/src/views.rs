//! What each screen shows (0.20.4's `MainActivity`, `CardActivity`, `CardFace`, `QuickCard`, the widget and the
//! shortcuts, with the handover's changes): the chips, search, the order, Coming up, the empty words, a card's
//! face, facts and menu, who can change a shared card, and the card for the tile, the widget and the shortcuts.

use crate::calendar;
use crate::format::{self, Region};
use crate::record::Card;
use crate::remind;
use crate::settings::Settings;
use crate::store::Store;
use crate::words::{fill, w};

/// The Archived chip's value (0.20.4's, a value no group can have).
pub const ARCHIVED: &str = "\u{0}archived";
/// Coming up: passes from six hours ago…
pub const COMING_FROM_MS: i64 = 6 * 3_600_000;
/// …to two days ahead.
pub const COMING_TO_MS: i64 = 2 * 86_400_000;
/// The widget's slots.
pub const WIDGET_SLOTS: usize = 4;
/// The icon shortcuts to cards.
pub const SHORTCUT_CARDS: usize = 4;
/// The "Add a card" shortcut's id (handover §6.3).
pub const SHORTCUT_ADD: &str = "add";

/// A card's shortcut id (kept, so pinned shortcuts carry over).
pub fn shortcut_id(c: &Card) -> String {
    format!("card-{}", c.id)
}

/// Search (0.20.4's): name, note, group, where, and the number unless it's an ID card's, any case.
pub fn matches(c: &Card, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let has = |s: &str| s.to_lowercase().contains(&q);
    has(&c.name)
        || has(&c.note)
        || has(&c.group)
        || has(&c.where_)
        || (!c.is_id() && has(c.caption()))
}

/// Cards (already most used first, starred on top) in the chosen order: A to Z or Newest first, starred first.
pub fn sorted<'a>(cards: Vec<&'a Card>, sort: &str) -> Vec<&'a Card> {
    let mut v = cards;
    match sort {
        "name" => v.sort_by(|a, b| {
            b.starred
                .cmp(&a.starred)
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        "added" => v.sort_by(|a, b| b.starred.cmp(&a.starred).then(b.made.cmp(&a.made))),
        _ => {}
    }
    v
}

/// The order's words ("Most used first").
pub fn sort_words(sort: &str) -> String {
    w(match sort {
        "name" => "w_sort_name",
        "added" => "w_sort_added",
        _ => "w_sort_used",
    })
}

/// The chips: All, each group the cards have (in the list's order), then Archived when anything is archived.
/// None at all when there's nothing to choose between.
pub fn chips(cards: &[&Card]) -> Vec<(String, String)> {
    let mut groups: Vec<String> = Vec::new();
    for c in cards.iter().filter(|c| !c.archived && !c.group.is_empty()) {
        if !groups.contains(&c.group) {
            groups.push(c.group.clone());
        }
    }
    let archived = cards.iter().any(|c| c.archived);
    if groups.is_empty() && !archived {
        return Vec::new();
    }
    let mut out = vec![(String::new(), w("w_all"))];
    out.extend(groups.into_iter().map(|g| (g.clone(), g)));
    if archived {
        out.push((ARCHIVED.into(), w("w_archived")));
    }
    out
}

/// The chosen chip (`filter`, this phone's own), back to All when its group or the archive is gone.
pub fn fixed_filter(filter: &str, cards: &[&Card]) -> String {
    let ok = if filter.is_empty() {
        true
    } else if filter == ARCHIVED {
        cards.iter().any(|c| c.archived)
    } else {
        cards.iter().any(|c| !c.archived && c.group == filter)
    };
    if ok {
        filter.to_string()
    } else {
        String::new()
    }
}

/// What the main screen shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Main<'a> {
    /// The chips (empty: none shown).
    pub chips: Vec<(String, String)>,
    /// The chip chosen.
    pub filter: String,
    /// Coming up, soonest first.
    pub coming_up: Vec<&'a Card>,
    /// The cards' label ("Cards" or "Archived") and the order's words on the right.
    pub label: (String, String),
    /// The cards, in order.
    pub cards: Vec<&'a Card>,
    /// Shown as a list (the look, or while searching), else stacked.
    pub as_list: bool,
    /// The wallet is empty: title, line and the one button (no search, chips or sort while empty).
    pub empty_wallet: Option<(String, String, String)>,
    /// Nothing to show here: "Nothing matches that." (a search) or "Nothing here yet." (a group or Archived).
    pub nothing: Option<String>,
}

/// The main screen for these settings, chip and search.
pub fn main<'a>(store: &'a Store, s: &Settings, filter: &str, query: &str, now: i64) -> Main<'a> {
    let all = store.all();
    let filter = fixed_filter(filter, &all);
    let archived_view = filter == ARCHIVED;
    let chips = chips(&all);
    let label = (
        w(if archived_view {
            "w_archived"
        } else {
            "w_cards"
        }),
        sort_words(&s.sort),
    );
    let as_list = s.look == "list" || !query.trim().is_empty();
    if all.is_empty() {
        return Main {
            chips: Vec::new(),
            filter,
            coming_up: Vec::new(),
            label,
            cards: Vec::new(),
            as_list,
            empty_wallet: Some((w("w_empty_title"), w("w_empty_hint"), w("w_add_first"))),
            nothing: None,
        };
    }
    let shown: Vec<&Card> = all
        .iter()
        .copied()
        .filter(|c| {
            matches(c, query)
                && c.archived == archived_view
                && (filter.is_empty() || archived_view || c.group == filter)
        })
        .collect();
    let shown = sorted(shown, &s.sort);
    let mut coming_up: Vec<&Card> = if archived_view {
        Vec::new()
    } else {
        shown
            .iter()
            .copied()
            .filter(|c| {
                c.when_at
                    .is_some_and(|at| at > now - COMING_FROM_MS && at < now + COMING_TO_MS)
            })
            .collect()
    };
    coming_up.sort_by_key(|c| c.when_at);
    let cards: Vec<&Card> = shown
        .iter()
        .copied()
        .filter(|c| !coming_up.iter().any(|u| u.id == c.id))
        .collect();
    let nothing = shown.is_empty().then(|| {
        w(if query.trim().is_empty() {
            "w_nothing_here"
        } else {
            "w_none_match"
        })
    });
    Main {
        chips,
        filter,
        coming_up,
        label,
        cards,
        as_list,
        empty_wallet: None,
        nothing,
    }
}

/// A card's badge: up to two letters ("FM"), "•" when there's nothing to use.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| w.chars().next().is_some_and(char::is_alphanumeric))
        .collect();
    match words.as_slice() {
        [] => "•".into(),
        [one] => crate::json::take_utf16(one, 2).to_uppercase(),
        [a, b, ..] => format!(
            "{}{}",
            a.chars().next().unwrap_or(' '),
            b.chars().next().unwrap_or(' ')
        )
        .to_uppercase(),
    }
}

/// The one fact on a card in the list: "Locked" (or "ID card") for an ID card, a pass's time, the balance, the
/// group, or its kind.
pub fn subtitle(c: &Card, s: &Settings, now: i64, r: &Region) -> String {
    if c.is_id() {
        return w(if s.lock_ids { "w_locked" } else { "w_kind_id" });
    }
    match c.when_at {
        Some(at) if c.is_pass() => format::when_text(at, now, r),
        _ if !c.balance.is_empty() => format::balance_text(c, r),
        _ if !c.group.is_empty() => c.group.clone(),
        _ => c.kind_words(),
    }
}

/// The line on a card face: "Card · Shopping" (its kind, then its group).
pub fn face_line(c: &Card) -> String {
    if c.group.is_empty() {
        c.kind_words()
    } else {
        fill("w_face_line", &[&c.kind_words(), &c.group])
    }
}

/// Under the barcode: the words, or "No number".
pub fn caption_or_none(c: &Card) -> String {
    if c.caption().is_empty() {
        w("w_no_number")
    } else {
        c.caption().to_string()
    }
}

/// The facts on a card's screen, two to a row: Balance, When, Where (when there's no pass to show it), Valid from,
/// Expires or Expired.
pub fn facts(c: &Card, has_pass: bool, now: i64, r: &Region) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if !c.balance.is_empty() {
        v.push((w("w_balance"), format::balance_text(c, r)));
    }
    if let Some(at) = c.when_at {
        v.push((w("w_when"), format::when_text(at, now, r)));
    }
    if !c.where_.is_empty() && !has_pass {
        v.push((w("w_where"), c.where_.clone()));
    }
    if let Some(f) = c.from {
        v.push((w("w_valid_from"), format::date(f, r)));
    }
    if let Some(e) = c.expiry {
        v.push((
            w(if e < now { "w_expired" } else { "w_expires" }),
            format::date(e, r),
        ));
    }
    v
}

/// What someone can do with a shared card.
fn right_for(share: &str, me: &str) -> Option<bool> {
    let (base0, extra) = share.split_once(';').unwrap_or((share, ""));
    let (base, view) = match base0.strip_suffix(":view") {
        Some(b) => (b, true),
        None => (base0, false),
    };
    let named = |list: &str| -> Option<bool> {
        list.rsplit(',')
            .filter_map(|p| p.split_once('='))
            .find(|(id, _)| *id == me)
            .map(|(_, r)| match r {
                "edit" => true,
                "view" => false,
                _ => !view,
            })
    };
    if base == "household" {
        Some(named(extra).unwrap_or(!view))
    } else if let Some(people) = base.strip_prefix("people:") {
        named(people)
    } else {
        None
    }
}

/// Yours, or someone else's shared with you to edit (`me`: your id on Plenty Connect).
pub fn can_edit(c: &Card, me: Option<&str>) -> bool {
    c.is_mine() || me.and_then(|m| right_for(&c.share, m)).unwrap_or(false)
}

/// Under someone else's card: whose it is and whether you can change it. `name`: theirs, if known.
pub fn theirs_line(c: &Card, name: Option<&str>, me: Option<&str>) -> String {
    let who = if c.owner == crate::record::HOUSEHOLD {
        w("w_the_household")
    } else {
        name.map(str::to_string).unwrap_or_else(|| w("w_someone"))
    };
    fill(
        if can_edit(c, me) {
            "w_shared_by_edit"
        } else {
            "w_shared_by_view"
        },
        &[&who],
    )
}

/// "This phone only", the people it's shared with (Plenty Core's words, given), or "On your account".
pub fn where_kept(c: &Card, shared_words: &str) -> String {
    if c.local {
        w("w_phone_only")
    } else if c.shared() {
        shared_words.to_string()
    } else {
        w("w_on_account")
    }
}

/// One item of a card's ⋮.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// Edit (only when you can change it).
    Edit,
    /// Star it, or Take the star off.
    Star,
    /// Move to a group.
    MoveToGroup,
    /// Share (never an ID card).
    Share,
    /// Copy the number (a card with one; never an ID card): copied marked sensitive and cleared after a while
    /// (Settings › Privacy and security › Clear the clipboard).
    CopyNumber,
    /// Add to home screen (never an ID card).
    AddToHome,
    /// Add to calendar (when it has a date).
    AddToCalendar,
    /// Archive, or Take out of the archive.
    Archive,
    /// Delete (yours) or Remove from my wallet (someone else's), in red.
    Delete,
}

/// A card's ⋮ in order (handover §5.3).
pub fn menu(c: &Card, me: Option<&str>) -> Vec<MenuItem> {
    let mut v = Vec::new();
    if can_edit(c, me) {
        v.push(MenuItem::Edit);
    }
    v.push(MenuItem::Star);
    v.push(MenuItem::MoveToGroup);
    if !c.is_id() {
        v.push(MenuItem::Share);
        if !c.number.trim().is_empty() {
            v.push(MenuItem::CopyNumber);
        }
        v.push(MenuItem::AddToHome);
    }
    if !calendar::choices(c).is_empty() {
        v.push(MenuItem::AddToCalendar);
    }
    v.push(MenuItem::Archive);
    v.push(MenuItem::Delete);
    v
}

impl MenuItem {
    /// Its words for this card.
    pub fn words(self, c: &Card) -> String {
        w(match self {
            MenuItem::Edit => "w_edit",
            MenuItem::Star if c.starred => "w_unstar",
            MenuItem::Star => "w_star",
            MenuItem::MoveToGroup => "w_move_to_group",
            MenuItem::Share => "w_share",
            MenuItem::CopyNumber => "w_copy_number",
            MenuItem::AddToHome => "w_add_to_home",
            MenuItem::AddToCalendar => "w_add_to_calendar",
            MenuItem::Archive if c.archived => "w_unarchive",
            MenuItem::Archive => "w_archive",
            MenuItem::Delete if c.is_mine() => "w_delete",
            MenuItem::Delete => "w_remove_shared",
        })
    }

    /// Asks first: only Remove from my wallet (it can't be put back from here); Delete goes to the bin with Undo.
    pub fn asks_first(self, c: &Card) -> bool {
        self == MenuItem::Delete && !c.is_mine()
    }
}

/// The card you most likely want now (0.20.4's `QuickCard`, the tile): a pass from six hours ago to a day ahead
/// (the soonest), else your first starred card, else your most used. Never an ID card or an archived one.
pub fn quick_card<'a>(cards: &[&'a Card], now: i64) -> Option<&'a Card> {
    let live: Vec<&Card> = cards
        .iter()
        .copied()
        .filter(|c| !c.archived && !c.is_id())
        .collect();
    let soon = live
        .iter()
        .copied()
        .filter(|c| {
            c.when_at
                .is_some_and(|at| at > now - COMING_FROM_MS && at < now + 86_400_000)
        })
        .min_by_key(|c| c.when_at);
    soon.or_else(|| live.iter().copied().find(|c| c.starred))
        .or_else(|| live.first().copied())
}

/// The widget's cards: today's pass first when there is one (handover §6.4), then the most used, four in all;
/// never an ID card or an archived one. Empty: "Add cards to see them here".
pub fn widget_cards<'a>(
    cards: &[&'a Card],
    s: &Settings,
    now: i64,
    is_flight: &dyn Fn(&Card) -> bool,
) -> Vec<&'a Card> {
    let live: Vec<&Card> = cards
        .iter()
        .copied()
        .filter(|c| !c.archived && !c.is_id())
        .collect();
    let today = live
        .iter()
        .copied()
        .filter(|c| remind::on_the_day(c, s, now, is_flight(c)))
        .min_by_key(|c| c.when_at);
    let mut out: Vec<&Card> = today.into_iter().collect();
    for c in live {
        if out.len() >= WIDGET_SLOTS {
            break;
        }
        if !out.iter().any(|o| o.id == c.id) {
            out.push(c);
        }
    }
    out
}

/// The icon's card shortcuts: the card you need now first, then the most used, four in all (plus "Add a card",
/// [`SHORTCUT_ADD`]).
pub fn shortcut_cards<'a>(cards: &[&'a Card], now: i64) -> Vec<&'a Card> {
    let live: Vec<&Card> = cards
        .iter()
        .copied()
        .filter(|c| !c.archived && !c.is_id())
        .collect();
    let first = quick_card(&live, now);
    let mut out: Vec<&Card> = first.into_iter().collect();
    out.extend(
        live.into_iter()
            .filter(|c| Some(c.id.as_str()) != first.map(|f| f.id.as_str())),
    );
    out.truncate(SHORTCUT_CARDS);
    out
}

/// A shortcut's short label (24 at most).
pub fn shortcut_label(c: &Card) -> String {
    crate::json::take_utf16(&c.name, 24)
}

/// Selecting several: what the bar offers. Share never shows (an ID card may be among them, and sharing several
/// isn't offered); Take out of the archive only when one is archived.
pub fn selection_menu(selected: &[&Card]) -> Vec<String> {
    let mut v = vec![w("w_move_to_group")];
    if selected.iter().any(|c| c.archived) {
        v.push(w("w_unarchive"));
    }
    v
}

/// Group page: a group's count on the right ("3 cards").
pub fn group_count(store: &Store, group: &str) -> String {
    let n = store.all().iter().filter(|c| c.group == group).count();
    crate::words::count("w_n_cards", n as i64)
}

/// A group removed or renamed: your cards in it, changed (the store saves each).
pub fn regroup(store: &mut Store, from: &str, to: &str) -> usize {
    let changed: Vec<Card> = store
        .all()
        .into_iter()
        .filter(|c| c.group == from && c.is_mine())
        .map(|c| {
            let mut c = c.clone();
            c.group = to.into();
            c
        })
        .collect();
    let n = changed.len();
    for c in changed {
        store.put(c);
    }
    n
}

/// New card / Edit card: what's wrong before Save, in 0.20.4's order: no name ("Give it a name first"), then a
/// number the format can't draw ("That barcode won't work", with Use Code 128).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveCheck {
    /// Ready.
    Ok,
    /// No name.
    NeedsName(String),
    /// The barcode can't be drawn: the title and words.
    CantDraw(String, String),
}

/// Checks a card before Save.
pub fn save_check(c: &Card) -> SaveCheck {
    if c.name.trim().is_empty() {
        return SaveCheck::NeedsName(w("w_needs_name"));
    }
    if c.has_barcode() && !crate::barcode::can_draw(&c.number, &c.format) {
        return SaveCheck::CantDraw(
            w("w_cant_draw_title"),
            fill("w_cant_draw", &[&crate::barcode::label(&c.format)]),
        );
    }
    SaveCheck::Ok
}

/// The card as it's saved: the name trimmed to 80, the note to 4000.
pub fn tidy_for_save(c: &Card) -> Card {
    let mut out = c.clone();
    out.name = crate::json::take_utf16(c.name.trim(), crate::record::MAX_NAME);
    out.note = crate::json::take_utf16(c.note.trim(), crate::record::MAX_NOTE);
    out
}

/// The name field's label and hint for the kind ("What it's for" for a pass, "What it is" for an ID card).
pub fn name_field(c: &Card) -> (String, String) {
    if c.is_pass() {
        (w("w_f_pass_name"), w("w_f_pass_name_hint"))
    } else if c.is_id() {
        (w("w_f_id_name"), w("w_f_id_name_hint"))
    } else {
        (w("w_f_name"), w("w_f_name_hint"))
    }
}

/// The barcode row: "EAN-13 · guessed" while the format follows the number.
pub fn format_row(c: &Card, guessed: bool) -> String {
    let l = crate::barcode::label(&c.format);
    if guessed && c.number.is_empty() {
        // nothing typed yet: the barcode follows the number, so "No barcode" isn't promised (the phone
        // click-through, 18 Dec 2026: it said "No barcode, just the number", then saved a UPC-A barcode)
        w("w_format_follows")
    } else if guessed {
        format!("{l} · {}", w("w_guessed"))
    } else {
        l
    }
}

/// "In" for a balance: Nothing, Points, Format's money, then AUD, NZD, USD, EUR, GBP.
pub fn units(home: &str) -> Vec<String> {
    let mut v = vec![String::new(), "points".to_string(), home.to_string()];
    v.extend(
        ["AUD", "NZD", "USD", "EUR", "GBP"]
            .into_iter()
            .filter(|u| *u != home)
            .map(str::to_string),
    );
    v
}

/// A unit's words.
pub fn unit_words(u: &str) -> String {
    if u.is_empty() {
        w("w_unit_none")
    } else if u.eq_ignore_ascii_case("points") {
        w("w_unit_points")
    } else {
        u.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{ID, PASS};

    const NOW: i64 = 1_797_204_600_000;
    const HOUR: i64 = 3_600_000;

    fn card(id: &str, name: &str) -> Card {
        let mut c = Card::new(name, 0);
        c.id = id.into();
        c
    }

    fn store() -> Store {
        let mut s = Store::new();
        let mut a = card("a", "FreshMart Rewards");
        a.group = "Shopping".into();
        a.number = "9300601482214".into();
        a.uses = 5;
        a.made = 1;
        let mut b = card("b", "Bowls Club");
        b.group = "Fuel".into();
        b.made = 3;
        let mut p = card("p", "Flight");
        p.kind = PASS.into();
        p.when_at = Some(NOW + 3 * HOUR);
        p.made = 2;
        let mut z = card("z", "Old");
        z.archived = true;
        let mut i = card("i", "Licence");
        i.kind = ID.into();
        i.number = "SECRET".into();
        for c in [a, b, p, z, i] {
            s.put(c);
        }
        s
    }

    #[test]
    fn the_main_screen() {
        let s = store();
        let set = Settings::default();
        let m = main(&s, &set, "", "", NOW);
        assert_eq!(
            m.chips.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(),
            ["All", "Shopping", "Fuel", "Archived"]
        );
        assert_eq!(
            m.coming_up
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["p"]
        );
        assert_eq!(
            m.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "i"]
        );
        assert_eq!(m.label, ("Cards".into(), "Most used first".into()));
        assert!(!m.as_list);
        let m = main(&s, &set, ARCHIVED, "", NOW);
        assert_eq!(
            (m.cards.len(), m.coming_up.len(), m.label.0.as_str()),
            (1, 0, "Archived")
        );
        let m = main(&s, &set, "Gone", "", NOW);
        assert_eq!(m.filter, "");
        assert_eq!(
            main(&s, &set, "", "secret", NOW).nothing.as_deref(),
            Some("Nothing matches that.")
        );
        assert_eq!(main(&s, &set, "", "9300", NOW).cards.len(), 1);
        assert!(main(&s, &set, "", "9300", NOW).as_list);
        let mut by_name = set.clone();
        by_name.sort = "name".into();
        let m = main(&s, &by_name, "", "", NOW);
        assert_eq!(
            m.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["b", "a", "i"]
        );
        by_name.sort = "added".into();
        assert_eq!(main(&s, &by_name, "", "", NOW).cards[0].id, "b");
        let empty = Store::new();
        let m = main(&empty, &set, "", "", NOW);
        assert_eq!(m.empty_wallet.unwrap().2, "Add a card or pass");
        assert!(m.chips.is_empty());
        let mut one = Store::new();
        one.put(card("x", "Solo"));
        assert!(chips(&one.all()).is_empty());
        let mut s2 = store();
        let mut z = s2.get("z").unwrap().clone();
        z.archived = false;
        z.group = "Fuel".into();
        s2.put(z);
        assert_eq!(fixed_filter(ARCHIVED, &s2.all()), "");
    }

    #[test]
    fn a_card() {
        let r = Region::default();
        let set = Settings::default();
        let s = store();
        assert_eq!(initials("FreshMart Rewards"), "FR");
        assert_eq!(initials("bowls"), "BO");
        assert_eq!(initials("  "), "•");
        assert_eq!(initials("— 7-Eleven"), "7-");
        assert_eq!(subtitle(s.get("i").unwrap(), &set, NOW, &r), "Locked");
        assert_eq!(
            subtitle(s.get("p").unwrap(), &set, NOW, &r),
            "Today, 12:30 pm"
        );
        assert_eq!(subtitle(s.get("a").unwrap(), &set, NOW, &r), "Shopping");
        assert_eq!(subtitle(s.get("z").unwrap(), &set, NOW, &r), "Card");
        assert_eq!(face_line(s.get("a").unwrap()), "Card · Shopping");
        assert_eq!(face_line(s.get("p").unwrap()), "Pass or ticket");
        assert_eq!(caption_or_none(s.get("b").unwrap()), "No number");
        let mut g = card("g", "Gift");
        g.balance = "27.50".into();
        g.unit = "AUD".into();
        g.expiry = Some(NOW - 1);
        g.where_ = "Town".into();
        assert_eq!(
            facts(&g, false, NOW, &r),
            [
                ("Balance".into(), "$27.50".into()),
                ("Where".into(), "Town".into()),
                ("Expired".into(), "14/12/2026".into())
            ]
        );
        assert_eq!(facts(&g, true, NOW, &r).len(), 2);
        assert_eq!(subtitle(&g, &set, NOW, &r), "$27.50");
    }

    #[test]
    fn menus_and_rights() {
        let s = store();
        let a = s.get("a").unwrap();
        use MenuItem::*;
        assert_eq!(
            menu(a, None),
            [
                Edit,
                Star,
                MoveToGroup,
                Share,
                CopyNumber,
                AddToHome,
                Archive,
                Delete
            ]
        );
        let id = s.get("i").unwrap();
        assert_eq!(menu(id, None), [Edit, Star, MoveToGroup, Archive, Delete]);
        assert_eq!(menu(s.get("p").unwrap(), None)[5], AddToCalendar);
        let mut t = a.clone();
        t.owner = "sarah".into();
        t.share = "people:me=view".into();
        assert!(!can_edit(&t, Some("me")));
        assert_eq!(menu(&t, Some("me"))[0], Star);
        assert_eq!(Delete.words(&t), "Remove from my wallet");
        assert!(Delete.asks_first(&t) && !Delete.asks_first(a));
        assert_eq!(
            theirs_line(&t, Some("Sarah"), Some("me")),
            "Sarah shared this card with you to view: you can use it, not change it."
        );
        t.share = "people:me=edit,kim=view".into();
        assert!(can_edit(&t, Some("me")));
        t.share = "household:view;me=edit".into();
        assert!(can_edit(&t, Some("me")) && !can_edit(&t, Some("kim")));
        t.share = "household".into();
        t.owner = "household".into();
        assert_eq!(
            theirs_line(&t, None, Some("kim")),
            "the household shared this card with you. Changes you make show on their phone too."
        );
        t.share = "private".into();
        assert!(!can_edit(&t, Some("me")));
        assert_eq!(Star.words(a), "Star it");
        assert_eq!(CopyNumber.words(a), "Copy the number");
        assert!(!menu(s.get("b").unwrap(), None).contains(&CopyNumber));
        assert_eq!(
            where_kept(a, "Shared with the household"),
            "On your account"
        );
    }

    #[test]
    fn tile_widget_shortcuts() {
        let s = store();
        let set = Settings::default();
        let all = s.all();
        assert_eq!(quick_card(&all, NOW).map(|c| c.id.as_str()), Some("p"));
        assert_eq!(
            quick_card(&all, NOW + 2 * 86_400_000).map(|c| c.id.as_str()),
            Some("a")
        );
        let none = |_: &Card| false;
        let w0 = widget_cards(&all, &set, NOW, &none);
        assert_eq!(
            w0.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "p"]
        );
        let w1 = widget_cards(&all, &set, NOW + 2 * HOUR, &none);
        assert_eq!(w1[0].id, "p");
        assert!(w1.iter().all(|c| !c.is_id()));
        let sc = shortcut_cards(&all, NOW);
        assert_eq!(
            sc.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["p", "a", "b"]
        );
        assert_eq!(shortcut_id(sc[0]), "card-p");
        assert_eq!(shortcut_label(&card("x", &"y".repeat(30))).len(), 24);
        assert_eq!(
            selection_menu(&[s.get("z").unwrap()]),
            ["Move to a group", "Take out of the archive"]
        );
        assert_eq!(group_count(&s, "Shopping"), "1 card");
    }

    #[test]
    fn the_form() {
        let mut c = card("n", " ");
        assert_eq!(
            save_check(&c),
            SaveCheck::NeedsName("Give it a name first".into())
        );
        c.name = "  Gym  ".into();
        c.number = "12345".into();
        c.format = "EAN_13".into();
        assert_eq!(
            save_check(&c),
            SaveCheck::CantDraw(
                "That barcode won't work".into(),
                "This number can't be drawn as EAN-13. Check the number, or pick another barcode."
                    .into()
            )
        );
        c.format = "CODE_128".into();
        assert_eq!(save_check(&c), SaveCheck::Ok);
        assert_eq!(tidy_for_save(&c).name, "Gym");
        assert_eq!(format_row(&c, true), "Code 128 · guessed");
        let mut empty = c.clone();
        empty.number.clear();
        empty.format = "NONE".into();
        assert_eq!(format_row(&empty, true), "From the number you type");
        assert_eq!(format_row(&empty, false), "No barcode, just the number");
        assert_eq!(name_field(&c).0, "Name");
        c.kind = ID.into();
        assert_eq!(
            name_field(&c),
            ("What it is".into(), "Driver licence".into())
        );
        assert_eq!(
            units("AUD"),
            ["", "points", "AUD", "NZD", "USD", "EUR", "GBP"]
        );
        assert_eq!(unit_words(""), "Nothing");
        let mut s = store();
        assert_eq!(regroup(&mut s, "Fuel", "Petrol"), 1);
        assert_eq!(s.get("b").unwrap().group, "Petrol");
    }
}
