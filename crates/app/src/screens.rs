//! The wallet (chips, Coming up, the cards stacked or as a list), selecting, a card's own screen with its card
//! face (an ID card locked until it's unlocked), a photo full screen, Update balance, Share, Who sees it, Add to
//! calendar and pass updates (handover §5.1 to §5.4, §5.9, §6.1, §6.2).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use wallet::record::Card;
use wallet::views::{self, MenuItem as WMenu};
use wallet_logic::{act, count, fill, w};

use crate::{
    argb_image, barcode_image, choose, confirm, menu, on, picture_image, say, strings, AppPhone,
    CardRow, Fact, FactPair, InfoLine, Ui, WalletWindow,
};

thread_local! {
    /// Pass logos drawn once, by the pass's file name.
    static LOGOS: RefCell<HashMap<String, Option<slint::Image>>> = RefCell::new(HashMap::new());
}

/// A card's colour as 0xAARRGGBB.
pub(crate) fn argb_of(c: &Card) -> u32 {
    u32::from_ne_bytes(c.colour.to_ne_bytes()) | 0xFF00_0000
}

fn slint_colour(argb: u32) -> slint::Color {
    slint::Color::from_argb_u8(0xFF, (argb >> 16) as u8, (argb >> 8) as u8, argb as u8)
}

/// A pass's logo, from its .pkpass (handover §6.1): nothing is fetched.
/// `t` is what's kept, already locked by the caller (locking it again here would wait for ever).
fn logo_of(
    t: &wallet_logic::keep::Wallet,
    phone: &dyn AppPhone,
    r: &wallet::format::Region,
    c: &Card,
) -> Option<slint::Image> {
    if c.pass.is_empty() {
        return None;
    }
    if let Some(l) = LOGOS.with(|m| m.borrow().get(&c.pass).cloned()) {
        return l;
    }
    let img = t
        .pass_of(c, &phone.language(), r)
        .and_then(|p| p.logo().map(<[u8]>::to_vec))
        .and_then(|b| picture_image(&b, 160));
    LOGOS.with(|m| m.borrow_mut().insert(c.pass.clone(), img.clone()));
    img
}

fn row_of(
    st: &Ui,
    t: &wallet_logic::keep::Wallet,
    phone: &dyn AppPhone,
    c: &Card,
    r: &wallet::format::Region,
    open: bool,
) -> CardRow {
    let s = &t.settings;
    let argb = argb_of(c);
    let on = wallet_logic::widgets::on_colour(argb);
    let fact = views::subtitle(c, s, phone.now(), r);
    let logo = logo_of(t, phone, r, c);
    let selected = st.selected.contains(&c.id);
    // an ID card's barcode never shows on the wallet: only on its own screen, after the unlock
    let barcode = if open && !c.is_id() {
        barcode_image(&c.number, &c.format)
    } else {
        None
    };
    let mut spoken = format!("{}, {fact}", c.name);
    if selected {
        spoken = fill("plenty_core_named_selected", &[&spoken]);
    }
    CardRow {
        id: c.id.clone().into(),
        name: c.name.clone().into(),
        fact: fact.into(),
        colour: slint_colour(argb),
        on_colour: slint_colour(on),
        initials: views::initials(&c.name).into(),
        has_logo: logo.is_some(),
        logo: logo.unwrap_or_default(),
        people: c.shared() || !c.is_mine(),
        starred: c.starred,
        selected,
        spoken: spoken.into(),
        has_barcode: barcode.is_some(),
        barcode: barcode.unwrap_or_default(),
        caption: views::caption_or_none(c).into(),
    }
}

/// The wallet.
pub(crate) fn show_main(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_screen(0);
    st.card = None;
    let r = st.wr(phone);
    let (rows_coming, rows, chips, filter_i, main_label, as_list, empty, nothing, ids) = {
        let t = st.t();
        let m = views::main(&t.store, &t.settings, &t.own.filter, &st.query, phone.now());
        let n = m.cards.len();
        let coming: Vec<CardRow> = m
            .coming_up
            .iter()
            .map(|c| row_of(st, &t, phone, c, &r, false))
            .collect();
        let cards: Vec<CardRow> = m
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| row_of(st, &t, phone, c, &r, !m.as_list && i + 1 == n))
            .collect();
        let ids: (Vec<String>, Vec<String>) = (
            m.coming_up.iter().map(|c| c.id.clone()).collect(),
            m.cards.iter().map(|c| c.id.clone()).collect(),
        );
        let filter_i = m
            .chips
            .iter()
            .position(|(f, _)| *f == m.filter)
            .unwrap_or(0);
        (
            coming,
            cards,
            m.chips.clone(),
            filter_i,
            m.label.clone(),
            m.as_list,
            m.empty_wallet.clone(),
            m.nothing.clone(),
            ids,
        )
    };
    st.coming = ids.0;
    st.shown = ids.1;
    st.chips = chips.iter().map(|(f, _)| f.clone()).collect();
    st.selected
        .retain(|id| st.coming.iter().any(|x| x == id) || st.shown.iter().any(|x| x == id));
    win.set_chips(strings(chips.into_iter().map(|(_, n)| n).collect()));
    win.set_chip(filter_i as i32);
    win.set_has_cards(empty.is_none());
    if let Some((title, line, button)) = empty {
        win.set_empty_title(title.into());
        win.set_empty_line(line.into());
        win.set_empty_button(button.into());
    }
    win.set_coming(ModelRc::new(VecModel::from(rows_coming)));
    win.set_cards(ModelRc::new(VecModel::from(rows)));
    win.set_cards_label(main_label.0.into());
    win.set_sort_label(main_label.1.into());
    win.set_as_list(as_list);
    win.set_nothing(nothing.unwrap_or_default().into());
    win.set_selecting(!st.selected.is_empty());
    win.set_select_count(
        fill(
            "plenty_core_selected_count",
            &[&st.selected.len().to_string()],
        )
        .into(),
    );
    win.set_main_search(st.query.clone().into());
}

/// Opens a card's own screen; it counts as used.
pub(crate) fn open_card(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    let exists = st.t().store.get(id).is_some();
    if !exists {
        show_main(win, st, phone);
        return;
    }
    {
        let mut t = st.t();
        act::opened(phone, &mut t, id);
    }
    st.card = Some(id.to_string());
    st.unlocked = false;
    st.dimmed = false;
    st.photo_tab = 0;
    win.set_c_photo_tab(0);
    show_card(win, st, phone);
    win.set_screen(3);
}

/// Leaving a card: the phone's brightness, screen and screenshots back to normal, an ID card locked again.
pub(crate) fn leave_card(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    phone.full_brightness(false);
    phone.keep_on(false);
    phone.secure_while(false);
    st.unlocked = false;
    st.card = None;
    show_main(win, st, phone);
}

fn pair_facts(v: Vec<(String, String)>) -> Vec<FactPair> {
    let expired = w("w_expired");
    let fact = |(l, val): (String, String)| Fact {
        quiet: l == expired,
        label: l.into(),
        value: val.into(),
    };
    let mut out = Vec::new();
    let mut it = v.into_iter();
    while let Some(a) = it.next() {
        match it.next() {
            Some(b) => out.push(FactPair {
                a: fact(a),
                b: fact(b),
                two: true,
            }),
            None => out.push(FactPair {
                a: fact(a),
                b: Fact::default(),
                two: false,
            }),
        }
    }
    out
}

/// A card's own screen.
pub(crate) fn show_card(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(id) = st.card.clone() else { return };
    let r = st.wr(phone);
    let me = st.me();
    let (c, settings, has_pass_file, pass) = {
        let t = st.t();
        let Some(c) = t.store.get(&id).cloned() else {
            drop(t);
            leave_card(win, st, phone);
            return;
        };
        let has = !c.pass.is_empty() && t.has_file(&c.pass);
        let pass = t.pass_of(&c, &phone.language(), &r);
        (c, t.settings.clone(), has, pass)
    };
    let argb = argb_of(&c);
    let on = wallet_logic::widgets::on_colour(argb);
    let locked = c.is_id() && settings.lock_ids && !st.unlocked;
    // an ID card is always kept out of screenshots, locked or not
    phone.secure_while(c.is_id());
    win.set_c_name(c.name.clone().into());
    win.set_c_title(c.kind_words().into());
    win.set_c_face_line(views::face_line(&c).into());
    win.set_c_colour(slint_colour(argb));
    win.set_c_on_colour(slint_colour(on));
    win.set_c_initials(views::initials(&c.name).into());
    let logo = {
        let t = st.t();
        logo_of(&t, phone, &r, &c)
    };
    win.set_c_has_logo(logo.is_some());
    win.set_c_logo(logo.unwrap_or_default());
    win.set_c_starred(c.starred);
    win.set_c_can_edit(views::can_edit(&c, me.as_deref()));
    win.set_c_locked(locked);
    win.set_c_no_lock(false);
    win.set_c_lock_text(w("w_unlock_text").into());
    win.set_c_cancelled(
        if pass.as_ref().is_some_and(|p| p.voided) {
            w("w_pass_voided")
        } else {
            String::new()
        }
        .into(),
    );
    let barcode = if locked {
        None
    } else {
        barcode_image(&c.number, &c.format)
    };
    let shows_code = barcode.is_some();
    win.set_c_has_barcode(shows_code);
    win.set_c_barcode(barcode.unwrap_or_default());
    win.set_c_square(wallet::barcode::is_square(&c.format));
    win.set_c_caption(
        if shows_code {
            c.caption().to_string()
        } else {
            String::new()
        }
        .into(),
    );
    win.set_c_big_number(
        if shows_code || locked {
            String::new()
        } else {
            views::caption_or_none(&c)
        }
        .into(),
    );
    win.set_c_spoken(
        if shows_code {
            wallet::barcode::spoken(&c.format, c.caption())
        } else {
            views::caption_or_none(&c)
        }
        .into(),
    );
    // Front · Back · Barcode switch under the panel, when the card has photos
    let mut tabs = Vec::new();
    let mut names = Vec::new();
    if !c.front.is_empty() || !c.back.is_empty() {
        tabs.push(w("w_barcode"));
        names.push(String::new());
        if !c.front.is_empty() {
            tabs.push(w("w_front"));
            names.push(c.front.clone());
        }
        if !c.back.is_empty() {
            tabs.push(crate::tx("w_back_photo", "Back"));
            names.push(c.back.clone());
        }
    }
    if st.photo_tab as usize >= names.len().max(1) {
        st.photo_tab = 0;
    }
    win.set_c_photo_tabs(strings(tabs));
    win.set_c_photo_tab(st.photo_tab);
    st.photo_names = names;
    show_photo_tab(win, st);
    // at the till: full brightness and the screen kept on while it's open
    let can_bright = !locked && shows_code && settings.brightness;
    let bright = can_bright && !st.dimmed;
    phone.full_brightness(bright);
    phone.keep_on(!locked && settings.screen_on);
    win.set_c_bright(
        if !can_bright {
            String::new()
        } else if bright {
            w("w_bright")
        } else {
            w("w_bright_down")
        }
        .into(),
    );
    win.set_c_bright_action(
        w(if bright {
            "w_bright_turn_down"
        } else {
            "w_bright_turn_up"
        })
        .into(),
    );
    win.set_c_theirs(
        if c.is_mine() {
            String::new()
        } else {
            let name = st
                .people
                .iter()
                .find(|(p, _)| *p == c.owner)
                .map(|(_, n)| n.clone());
            views::theirs_line(&c, name.as_deref(), me.as_deref())
        }
        .into(),
    );
    win.set_c_facts(ModelRc::new(VecModel::from(pair_facts(views::facts(
        &c,
        pass.is_some(),
        phone.now(),
        &r,
    )))));
    let can_edit = views::can_edit(&c, me.as_deref());
    win.set_c_share(
        if c.is_id() {
            String::new()
        } else {
            w("w_share")
        }
        .into(),
    );
    win.set_c_who(
        if c.is_id() || !c.is_mine() {
            String::new()
        } else if c.shared() {
            w("w_household_on")
        } else {
            w("w_household_off")
        }
        .into(),
    );
    let balance = can_edit && !c.balance.is_empty();
    let check = pass.as_ref().is_some_and(|p| p.can_update()) && has_pass_file;
    let calendar = !wallet::calendar::choices(&c).is_empty();
    win.set_c_balance(
        if balance {
            w("w_update_balance")
        } else {
            String::new()
        }
        .into(),
    );
    win.set_c_calendar(
        if !calendar {
            String::new()
        } else if balance || check {
            w("w_add_to_calendar_short")
        } else {
            w("w_add_to_calendar")
        }
        .into(),
    );
    win.set_c_check(
        if check {
            w("w_update_pass")
        } else {
            String::new()
        }
        .into(),
    );
    let history: Vec<InfoLine> = wallet::history::shown(&c, &r)
        .into_iter()
        .map(|h| InfoLine {
            title: h.what.into(),
            line: h.day.into(),
            value: h.left.into(),
        })
        .collect();
    win.set_c_history(ModelRc::new(VecModel::from(history)));
    win.set_c_notes(c.note.clone().into());
    let back: Vec<InfoLine> = pass
        .as_ref()
        .map(|p| {
            p.back
                .iter()
                .map(|f| InfoLine {
                    title: f.label.clone().into(),
                    line: SharedString::new(),
                    value: f.value.clone().into(),
                })
                .collect()
        })
        .unwrap_or_default();
    win.set_c_back(ModelRc::new(VecModel::from(back)));
}

fn show_photo_tab(win: &WalletWindow, st: &Ui) {
    let name = st
        .photo_names
        .get(st.photo_tab as usize)
        .cloned()
        .unwrap_or_default();
    if name.is_empty() {
        win.set_c_photo(slint::Image::default());
        return;
    }
    let bytes = st.t().read_file(&name);
    win.set_c_photo(
        bytes
            .and_then(|b| picture_image(&b, 1200))
            .unwrap_or_default(),
    );
}

/// The card on screen.
fn card(st: &Ui) -> Option<Card> {
    let id = st.card.clone()?;
    let t = st.t();
    t.store.get(&id).cloned()
}

/// Delete puts them in the bin with Undo (the first delete explains the bin once).
fn delete(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, ids: &[String]) {
    let d = {
        let mut t = st.t();
        act::delete(phone, &mut t, ids)
    };
    st.undo = d.bin_ids.clone();
    if d.count > 0 {
        let mut said = crate::tx("plenty_core_moved_to_bin", "Moved to the bin");
        if d.explain {
            said = format!(
                "{said}. {}",
                fill("plenty_bin_told", &["30"]).replace("%1$d", "30")
            );
        }
        win.set_message(said.into());
        win.set_can_undo(!st.undo.is_empty());
    }
}

fn menu_items(c: &Card, me: Option<&str>) -> Vec<WMenu> {
    // Edit is in the top bar already; it stays in the ⋮ too (handover §5.3)
    views::menu(c, me)
}

/// The menus: 1 the order, 2 a card's ⋮, 3 selecting's ⋮, 4 Share's ways, 5 a history line.
pub(crate) fn menu_picked(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    which: i32,
    i: usize,
) {
    match which {
        1 => {
            let order = ["used", "name", "added"];
            if let Some(o) = order.get(i) {
                let mut t = st.t();
                t.settings.sort = (*o).to_string();
                act::after(phone, &mut t);
            }
            show_main(win, st, phone);
        }
        2 => {
            let Some(c) = card(st) else { return };
            let me = st.me();
            let Some(item) = menu_items(&c, me.as_deref()).get(i).copied() else {
                return;
            };
            card_menu(win, st, phone, &c, item);
        }
        3 => {
            let ids = st.selected.clone();
            let any_archived = {
                let t = st.t();
                ids.iter()
                    .filter_map(|id| t.store.get(id))
                    .any(|c| c.archived)
            };
            if i == 0 {
                move_to_group(win, st, "select_group", "");
            } else if i == 1 && any_archived {
                {
                    let mut t = st.t();
                    act::archive(phone, &mut t, &ids, false);
                }
                st.selected.clear();
                show_main(win, st, phone);
            }
        }
        4 => {
            let Some(c) = card(st) else { return };
            let has_pass = { !c.pass.is_empty() && st.t().has_file(&c.pass) };
            let Some(way) = wallet::share::ways(&c, has_pass).get(i).copied() else {
                return;
            };
            share_way(win, st, phone, &c, way);
        }
        5 if i == 0 => {
            let Some(c) = card(st) else { return };
            let Some(line) = HELD_LINE.with(|h| h.borrow_mut().take()) else {
                return;
            };
            // shown newest first: the line's place in the kept order
            let index = c.history.len().saturating_sub(1).saturating_sub(line);
            {
                let mut t = st.t();
                act::take_off_line(phone, &mut t, &c.id, index);
            }
            show_card(win, st, phone);
        }
        _ => {}
    }
}

thread_local! {
    static HELD_LINE: RefCell<Option<usize>> = const { RefCell::new(None) };
}

fn move_to_group(win: &WalletWindow, st: &mut Ui, what: &str, now: &str) {
    let mut options = vec![(String::new(), w("w_no_group"))];
    let groups = {
        let t = st.t();
        t.store.groups(&t.settings.groups)
    };
    options.extend(groups.into_iter().map(|g| (g.clone(), g)));
    choose(win, st, what, &w("w_move_to_group"), options, now);
}

fn card_menu(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, c: &Card, item: WMenu) {
    let ids = vec![c.id.clone()];
    match item {
        WMenu::Edit => crate::adding::open_form(win, st, phone, Some(c.clone()), None),
        WMenu::Star => {
            {
                let mut t = st.t();
                act::star(phone, &mut t, &ids, !c.starred);
            }
            show_card(win, st, phone);
        }
        WMenu::MoveToGroup => move_to_group(win, st, "card_group", &c.group),
        WMenu::Share => share(win, st, c),
        WMenu::CopyNumber => {
            phone.copy_sensitive(&c.number);
            crate::clip_copied(st, phone);
            say(win, Some(w("w_copied_number")));
        }
        WMenu::AddToHome => {
            let s = wallet_logic::widgets::card_shortcut(c);
            if !phone.pin_shortcut(&s) {
                say(win, Some(w("w_cant_pin")));
            }
        }
        WMenu::AddToCalendar => calendar(win, st, phone, c),
        WMenu::Archive => {
            {
                let mut t = st.t();
                act::archive(phone, &mut t, &ids, !c.archived);
            }
            show_card(win, st, phone);
        }
        WMenu::Delete => {
            if item.asks_first(c) {
                confirm(
                    win,
                    st,
                    "remove_shared",
                    &w("w_remove_shared"),
                    &w("w_remove_shared_text"),
                    &w("w_remove_shared"),
                    &w("cancel"),
                    true,
                );
            } else {
                delete(win, st, phone, &ids);
                leave_card(win, st, phone);
            }
        }
    }
}

fn share(win: &WalletWindow, st: &mut Ui, c: &Card) {
    let has_pass = { !c.pass.is_empty() && st.t().has_file(&c.pass) };
    let ways = wallet::share::ways(c, has_pass);
    if ways.is_empty() {
        return;
    }
    let items: Vec<(String, bool, bool)> = ways.iter().map(|x| (x.words(), false, false)).collect();
    menu(win, &items, 4);
}

fn share_way(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    c: &Card,
    way: wallet::share::Way,
) {
    use wallet::share::Way;
    match way {
        Way::SendOnce => {
            let out = {
                let t = st.t();
                wallet_logic::data::outgoing(&t, &[c])
            };
            let text = out.first().and_then(wallet::share::send_text);
            match text {
                Some(text) => crate::send_once(win, phone, &c.name, &text),
                None => say(win, Some(w("plenty_move_failed"))),
            }
        }
        Way::Pass => {
            let bytes = st.t().read_file(&c.pass);
            if let Some(b) = bytes {
                let name = format!("{}.pkpass", wallet::share::safe_file_name(&c.name));
                if let Err(e) = phone.share_file(&name, "application/vnd.apple.pkpass", &b) {
                    say(win, Some(e));
                }
            }
        }
        Way::Picture => {
            let (wd, ht) = wallet::share::picture_size(&c.format);
            let png = wallet::barcode::encode(&c.number, &c.format, wd, ht).and_then(|m| {
                let (px, pw, ph) = wallet::barcode::to_pixels(&m, 1);
                let (px, pw, ph) = with_margin(&px, pw, ph, QUIET);
                // the card's number printed under it, as 0.20.4's picture had (Plenty Core 0.33.0)
                let (px, pw, ph) = plenty_codes::draw::words_under(&px, pw, c.caption(), 40)
                    .unwrap_or((px, pw, ph));
                plenty_ui::picture::Picture::from_argb(pw as u32, ph as u32, px)?
                    .to_png()
                    .ok()
            });
            match png {
                Some(b) => {
                    let name = format!("{}.png", wallet::share::safe_file_name(&c.name));
                    if let Err(e) = phone.share_file(&name, "image/png", &b) {
                        say(win, Some(e));
                    }
                }
                None => say(win, Some(w("plenty_move_failed"))),
            }
        }
        Way::Words => {
            if let Some(text) = wallet::share::words_text(c) {
                phone.share_text(&c.name, &text);
            }
        }
    }
}

/// White around a shared barcode picture, so a scanner reads it off another screen (0.20.4's picture had it).
const QUIET: usize = 32;

/// ARGB pixels with a white border `m` wide.
fn with_margin(px: &[u32], w: usize, h: usize, m: usize) -> (Vec<u32>, usize, usize) {
    let (nw, nh) = (w + 2 * m, h + 2 * m);
    let mut out = vec![0xFFFF_FFFF_u32; nw * nh];
    for (y, row) in px.chunks(w.max(1)).take(h).enumerate() {
        let at = (y + m) * nw + m;
        if let Some(dest) = out.get_mut(at..at + row.len()) {
            dest.copy_from_slice(row);
        }
    }
    (out, nw, nh)
}

/// Add to calendar: the pass's day and time or the day it runs out (asked when it has both); with Plenty Connect
/// straight onto the person's calendar there, otherwise the phone's chooser. Never a number or barcode.
fn calendar(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, c: &Card) {
    let choices = wallet::calendar::choices(c);
    match choices.as_slice() {
        [] => say(win, Some(w("w_cal_nothing"))),
        [one] => add_event(win, st, phone, c, *one),
        _ => {
            let options = choices
                .iter()
                .map(|x| {
                    (
                        match x {
                            wallet::calendar::What::Event => "event".to_string(),
                            wallet::calendar::What::Expiry => "expiry".to_string(),
                        },
                        x.words(),
                    )
                })
                .collect();
            choose(
                win,
                st,
                "calendar",
                &w("w_add_to_calendar"),
                options,
                "event",
            );
        }
    }
}

fn add_event(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    c: &Card,
    what: wallet::calendar::What,
) {
    let r = st.wr(phone);
    let joined = phone.client().is_some_and(|x| x.is_joined());
    if joined {
        let e = wallet::calendar::for_server(c, what, &r);
        let ev = plenty_sync::calendar_bridge::Event {
            title: e.title.clone(),
            start: e.start,
            end: e.end,
            all_day: e.all_day,
            location: e.location.clone(),
            notes: Some(e.notes.clone()),
            reminder_minutes: e.reminder_minutes,
        };
        if phone.calendar_on_server(&ev) {
            say(win, Some(wallet::calendar::added_words(&e)));
            return;
        }
    }
    let e = wallet::calendar::for_chooser(c, what, &r);
    let ne = plenty_shell::calendar::NewEvent {
        title: e.title,
        start: e.start,
        end: e.end,
        all_day: e.all_day,
        location: e.location.unwrap_or_default(),
        notes: e.notes,
        busy: e.busy,
    };
    if !phone.calendar_chooser(&ne, &w("w_add_to_calendar")) {
        say(win, Some(w("w_cal_no_app")));
    }
}

/// Check for updates (one pass) or Check now (all), away from the screen, then the words.
pub(crate) fn check_passes(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    one: Option<String>,
) {
    let _ = phone;
    say(win, Some(w("w_checking")));
    let k = st.k.clone();
    let weak = win.as_weak();
    let files = phone.files();
    let zone = phone.zone();
    let lang = phone.language();
    let country = phone.country();
    std::thread::spawn(move || {
        let p = Plain {
            files,
            zone,
            lang,
            country,
        };
        let said = match one {
            Some(id) => match wallet_logic::passes::check_one(&p, &crate::PassHttp, &k, &id) {
                wallet::pkpass::Outcome::Updated(..) => w("w_pass_updated"),
                wallet::pkpass::Outcome::Same => w("w_pass_same"),
                _ => w("w_pass_cant_update"),
            },
            None => {
                let n = wallet_logic::passes::check_all(&p, &crate::PassHttp, &k, true);
                wallet_logic::passes::checked_words(n)
            }
        };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                // reminders, the widget and a sync with the real phone, on the screen's thread
                win.invoke_file_in(format!("passes:{said}").into());
            }
        });
    });
}

/// The phone as a thread away from the screen sees it for pass updates (the shell is reached only from hooks and
/// the screen; reminders and the widget are drawn again when the screen next shows).
struct Plain {
    files: Option<std::path::PathBuf>,
    zone: String,
    lang: String,
    country: String,
}

impl wallet_logic::phone::Phone for Plain {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn zone(&self) -> String {
        self.zone.clone()
    }
    fn language(&self) -> String {
        self.lang.clone()
    }
    fn country(&self) -> String {
        self.country.clone()
    }
    fn files(&self) -> Option<std::path::PathBuf> {
        self.files.clone()
    }
}

/// Who sees it, for the open card.
fn open_sheet(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, c: &Card, for_form: bool) {
    let joined = phone.client().is_some_and(|x| x.is_joined());
    let place = if c.local {
        plenty_ui::share::Place::Device
    } else if c.shared() {
        plenty_ui::share::Place::Family
    } else {
        plenty_ui::share::Place::Account
    };
    let sheet = plenty_ui::share::Sheet::new(
        Some(&c.share),
        place,
        &st.people,
        joined,
        true,
        joined && !c.is_id(),
    );
    st.sheet = Some(sheet);
    st.sheet_for_form = for_form;
    show_sheet(win, st);
    win.set_sh_title(w("w_where_kept").into());
    win.set_dialog(12);
}

pub(crate) fn open_sheet_for_form(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(c) = st.form.as_ref().map(|f| f.form.card.clone()) else {
        return;
    };
    open_sheet(win, st, phone, &c, true);
}

pub(crate) fn show_sheet(win: &WalletWindow, st: &Ui) {
    let Some(s) = &st.sheet else { return };
    win.set_sh_places(ModelRc::new(VecModel::from(
        s.place_rows()
            .into_iter()
            .map(|p| crate::SharePlace {
                title: p.title.into(),
                info: p.info.into(),
                on: p.on,
                warn: p.warn,
            })
            .collect::<Vec<_>>(),
    )));
    win.set_sh_family_note(s.family_note().unwrap_or_default().into());
    win.set_sh_people(ModelRc::new(VecModel::from(
        s.people_rows()
            .into_iter()
            .map(|p| crate::SharePerson {
                name: p.name.into(),
                sub: p.sub.into(),
                right: p.right,
                allow_off: p.allow_off,
            })
            .collect::<Vec<_>>(),
    )));
    win.set_sh_rights_info(w("plenty_share_rights_info").into());
    win.set_sh_off(w("plenty_share_off").into());
    win.set_sh_view(w("plenty_share_view").into());
    win.set_sh_edit(w("plenty_share_edit").into());
}

pub(crate) fn sheet_done(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(sheet) = st.sheet.take() else { return };
    let (share, place) = sheet.result();
    let local = place == plenty_ui::share::Place::Device;
    let share = if place == plenty_ui::share::Place::Family {
        share
    } else {
        wallet::record::PRIVATE.to_string()
    };
    if st.sheet_for_form {
        if let Some(f) = st.form.as_mut() {
            f.form.card.local = local;
            f.form.card.share = share;
        }
        crate::adding::show_form(win, st, phone);
        return;
    }
    let Some(id) = st.card.clone() else { return };
    {
        let mut t = st.t();
        act::set_place(phone, &mut t, &id, &share, local);
    }
    show_card(win, st, phone);
}

/// How much is on it? (a gift card just scanned): its balance.
pub(crate) fn gift_amount(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    if wallet::balance::parse(text).is_none() {
        st.text_for = "gift".into();
        win.set_text_problem(w("w_balance_left_hint").into());
        return;
    }
    win.set_dialog(0);
    let home = st.t().region(phone).currency;
    if let Some(f) = st.form.as_mut() {
        f.form.card.balance = text.trim().to_string();
        if f.form.card.unit.is_empty() {
            f.form.card.unit = home;
        }
    }
    crate::adding::show_form(win, st, phone);
}

/// A choice made for something on these screens.
pub(crate) fn chose(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    match what {
        "card_group" => {
            if let Some(id) = st.card.clone() {
                let mut t = st.t();
                act::move_to_group(phone, &mut t, &[id], v);
            }
            show_card(win, st, phone);
        }
        "select_group" => {
            let ids = std::mem::take(&mut st.selected);
            {
                let mut t = st.t();
                act::move_to_group(phone, &mut t, &ids, v);
            }
            show_main(win, st, phone);
        }
        "calendar" => {
            if let Some(c) = card(st) {
                let what = if v == "expiry" {
                    wallet::calendar::What::Expiry
                } else {
                    wallet::calendar::What::Event
                };
                add_event(win, st, phone, &c, what);
            }
        }
        _ => return false,
    }
    true
}

pub(crate) fn confirmed(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "remove_shared" => {
            if let Some(id) = st.card.clone() {
                delete(win, st, phone, &[id]);
                // it can't be put back from here
                st.undo.clear();
                win.set_can_undo(false);
            }
            leave_card(win, st, phone);
        }
        _ => return false,
    }
    true
}

fn update_balance(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(c) = card(st) else { return };
    let r = st.wr(phone);
    win.set_ub_title(w("w_update_balance").into());
    win.set_ub_now(fill("w_balance_now", &[&wallet::format::balance_text(&c, &r)]).into());
    let money = c.is_money();
    win.set_ub_left_label(
        w(if money {
            "w_balance_left"
        } else {
            "w_points_left"
        })
        .into(),
    );
    win.set_ub_spent_label(
        w(if money {
            "w_balance_spent"
        } else {
            "w_points_used"
        })
        .into(),
    );
    win.set_ub_left(SharedString::new());
    win.set_ub_spent(SharedString::new());
    win.set_ub_problem(SharedString::new());
    win.set_dialog(30);
}

fn select(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    if let Some(at) = st.selected.iter().position(|x| x == id) {
        st.selected.remove(at);
    } else {
        st.selected.push(id.to_string());
    }
    show_main(win, st, phone);
}

/// What comes back through `file_in` for these screens: the ID card's unlock.
pub(crate) fn file_in(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, tag: &str) -> bool {
    let Some(a) = tag.strip_prefix("unlock:") else {
        return false;
    };
    match a {
        "1" => {
            st.unlocked = true;
            show_card(win, st, phone);
        }
        "-1" => {
            win.set_c_no_lock(true);
            win.set_c_lock_text(w("w_no_screen_lock").into());
        }
        _ => {}
    }
    true
}

pub(crate) fn wire(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_main_shown, || {
        let mut s = st.borrow_mut();
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_main_searched, |q| {
        let mut s = st.borrow_mut();
        s.query = q.to_string();
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_chip_chosen, |i| {
        let mut s = st.borrow_mut();
        let f = s
            .chips
            .get(usize::try_from(i).unwrap_or(0))
            .cloned()
            .unwrap_or_default();
        {
            let mut t = s.t();
            act::set_filter(&mut t, &f);
        }
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_sort_tapped, || {
        let s = st.borrow();
        let now = s.t().settings.sort.clone();
        let items: Vec<(String, bool, bool)> = ["used", "name", "added"]
            .iter()
            .map(|o| (views::sort_words(o), *o == now, false))
            .collect();
        menu(&win, &items, 1);
    });
    on!(win, st, phone, on_card_opened, |id| {
        let mut s = st.borrow_mut();
        if s.selected.is_empty() {
            open_card(&win, &mut s, phone.as_ref(), &id);
        } else {
            select(&win, &mut s, phone.as_ref(), &id);
        }
    });
    on!(win, st, phone, on_card_held, |id| {
        let mut s = st.borrow_mut();
        select(&win, &mut s, phone.as_ref(), &id);
    });
    on!(win, st, phone, on_select_close, || {
        let mut s = st.borrow_mut();
        s.selected.clear();
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_star, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.selected);
        {
            let mut t = s.t();
            let all_starred = ids
                .iter()
                .filter_map(|id| t.store.get(id))
                .all(|c| c.starred);
            act::star(phone.as_ref(), &mut t, &ids, !all_starred);
        }
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_archive, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.selected);
        let n = {
            let mut t = s.t();
            act::archive(phone.as_ref(), &mut t, &ids, true)
        };
        show_main(&win, &mut s, phone.as_ref());
        if n > 0 {
            say(
                &win,
                Some(count("w_n_cards", n as i64) + " · " + &w("w_archived")),
            );
        }
    });
    on!(win, st, phone, on_select_delete, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.selected);
        delete(&win, &mut s, phone.as_ref(), &ids);
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_more, || {
        let s = st.borrow();
        let items = {
            let t = s.t();
            let cards: Vec<&Card> = s.selected.iter().filter_map(|id| t.store.get(id)).collect();
            views::selection_menu(&cards)
        };
        let items: Vec<(String, bool, bool)> =
            items.into_iter().map(|x| (x, false, false)).collect();
        menu(&win, &items, 3);
    });
    on!(win, st, phone, on_undo, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.undo);
        {
            let mut t = s.t();
            act::undo_delete(phone.as_ref(), &mut t, &ids);
        }
        win.set_message(SharedString::new());
        crate::refresh(&win, &mut s, phone.as_ref());
    });
    // a card's own screen
    // the full-brightness line: turned down (or up again) while this card shows
    on!(win, st, phone, on_card_bright, || {
        let mut s = st.borrow_mut();
        s.dimmed = !s.dimmed;
        show_card(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_back, || {
        let mut s = st.borrow_mut();
        leave_card(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_star, || {
        let mut s = st.borrow_mut();
        if let Some(c) = card(&s) {
            {
                let mut t = s.t();
                act::star(
                    phone.as_ref(),
                    &mut t,
                    std::slice::from_ref(&c.id),
                    !c.starred,
                );
            }
            show_card(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_card_edit, || {
        let mut s = st.borrow_mut();
        if let Some(c) = card(&s) {
            crate::adding::open_form(&win, &mut s, phone.as_ref(), Some(c), None);
        }
    });
    on!(win, st, phone, on_card_more, || {
        let s = st.borrow();
        let Some(c) = card(&s) else { return };
        let me = s.me();
        let items: Vec<(String, bool, bool)> = menu_items(&c, me.as_deref())
            .into_iter()
            .map(|m| (m.words(&c), false, m == WMenu::Delete))
            .collect();
        menu(&win, &items, 2);
    });
    on!(win, st, phone, on_card_unlock, || {
        let s = st.borrow();
        let name = card(&s).map(|c| c.name).unwrap_or_default();
        let w3 = win.as_weak();
        phone.unlock(
            &w("w_unlock_title"),
            &name,
            Box::new(move |a| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        win.invoke_file_in(format!("unlock:{a}").into());
                    }
                });
            }),
        );
    });
    on!(win, st, phone, on_card_photo_tab, |i| {
        let mut s = st.borrow_mut();
        s.photo_tab = i;
        show_photo_tab(&win, &s);
        let _ = &phone;
    });
    on!(win, st, phone, on_card_photo_open, || {
        let s = st.borrow();
        let name = s
            .photo_names
            .get(s.photo_tab as usize)
            .cloned()
            .unwrap_or_default();
        let bytes = s.t().read_file(&name);
        if let Some(img) = bytes.and_then(|b| picture_image(&b, 2400)) {
            win.set_photo_big(img);
            win.set_photo_spoken(w("w_photo").into());
            win.set_screen(11);
        }
        let _ = &phone;
    });
    on!(win, st, phone, on_card_share, || {
        let mut s = st.borrow_mut();
        if let Some(c) = card(&s) {
            share(&win, &mut s, &c);
        }
        let _ = &phone;
    });
    on!(win, st, phone, on_card_who, || {
        let mut s = st.borrow_mut();
        if let Some(c) = card(&s) {
            open_sheet(&win, &mut s, phone.as_ref(), &c, false);
        }
    });
    on!(win, st, phone, on_card_balance, || {
        let mut s = st.borrow_mut();
        update_balance(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_calendar, || {
        let mut s = st.borrow_mut();
        if let Some(c) = card(&s) {
            calendar(&win, &mut s, phone.as_ref(), &c);
        }
    });
    on!(win, st, phone, on_card_check, || {
        let mut s = st.borrow_mut();
        let id = s.card.clone();
        if id.is_some() {
            check_passes(&win, &mut s, phone.as_ref(), id);
        }
    });
    on!(win, st, phone, on_card_history_held, |i| {
        HELD_LINE.with(|h| *h.borrow_mut() = usize::try_from(i).ok());
        menu(&win, &[(w("w_hist_take_off"), false, true)], 5);
        let _ = (&st, &phone);
    });
    on!(win, st, phone, on_card_back_field, |i| {
        let s = st.borrow();
        let value = {
            let r = s.wr(phone.as_ref());
            let t = s.t();
            s.card
                .as_deref()
                .and_then(|id| t.store.get(id))
                .and_then(|c| t.pass_of(c, &phone.language(), &r))
                .and_then(|p| {
                    p.back
                        .get(usize::try_from(i).unwrap_or(usize::MAX))
                        .cloned()
                })
                .map(|f| f.value)
        };
        // links on the back open in the browser (https only)
        if let Some(link) = value.as_deref().and_then(|v| {
            v.split_whitespace()
                .find(|x| x.starts_with("https://"))
                .map(str::to_string)
        }) {
            phone.open_link(&link);
        }
    });
    // Update balance: type either box and the other is worked out
    on!(win, st, phone, on_ub_left_edited, |t| {
        let s = st.borrow();
        if let Some(c) = card(&s) {
            win.set_ub_spent(wallet::balance::other_box(&c.balance, &t, true, c.is_money()).into());
        }
        let _ = &phone;
    });
    on!(win, st, phone, on_ub_spent_edited, |t| {
        let s = st.borrow();
        if let Some(c) = card(&s) {
            win.set_ub_left(wallet::balance::other_box(&c.balance, &t, false, c.is_money()).into());
        }
        let _ = &phone;
    });
    on!(win, st, phone, on_ub_done, || {
        let mut s = st.borrow_mut();
        let Some(c) = card(&s) else { return };
        let left = win.get_ub_left().to_string();
        let ok = {
            let mut t = s.t();
            act::update_balance(phone.as_ref(), &mut t, &c.id, &left)
        };
        if !ok {
            win.set_ub_problem(w("w_balance_left_hint").into());
            return;
        }
        win.set_dialog(0);
        show_card(&win, &mut s, phone.as_ref());
    });
    let _ = argb_image;
}
