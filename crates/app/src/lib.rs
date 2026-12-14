//! Plenty To Do in Rust (design handover 1.0.0): the screens wired to To Do's logic (`todo-logic`), the engine
//! (`todo`) and Plenty Core's pieces (`plenty-ui`, `plenty-shell`, `plenty-sync`). What's kept is shared with the
//! shell's hooks (`kept`); the phone is reached only through [`AppPhone`].

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use plenty_ui::arrange::Selection;
use plenty_ui::region::Region;
use plenty_ui::settings::{ids, Page, Row, SyncNow, Value};
use plenty_ui::shared::{Ctx, Nav, Tapped};
use plenty_ui::tabs::Tabs;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use todo::access::can_change;
use todo::due::TimeStyle;
use todo::form::{ListForm, TodoForm};
use todo::record::{TodoItem, TodoList};
use todo::settings::Look;
use todo::views::{self, Chip, ListSort, Smart};
use todo_logic::keep::Todo;
use todo_logic::phone::{tz, Phone};
use todo_logic::{act, count, fill, pages, w, ACCENT, BAR};

// Slint's generated code isn't held to To Do's lints (it indexes and unwraps its own layout caches)
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

plenty_ui::slint_glue!(TodoWindow, app_icon);
plenty_ui::colour_glue!(TodoWindow, 6);
plenty_ui::lock_glue!(TodoWindow);

#[cfg(target_os = "android")]
mod android;
pub mod kept;
mod othersync;

/// To Do's own icons (`ui/icons`), for its Settings rows.
fn app_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "today" => Some(include_bytes!("../ui/icons/today.svg")),
        "lists" => Some(include_bytes!("../ui/icons/lists.svg")),
        "cart" => Some(include_bytes!("../ui/icons/cart.svg")),
        "calendar" => Some(include_bytes!("../ui/icons/calendar.svg")),
        "repeat" => Some(include_bytes!("../ui/icons/repeat.svg")),
        "list" => Some(include_bytes!("../ui/icons/list.svg")),
        "pencil" => Some(include_bytes!("../ui/icons/pencil.svg")),
        _ => None,
    }
}

fn icon(name: &str) -> slint::Image {
    app_icon(name)
        .or_else(|| plenty_ui::icons::svg(name))
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

/// The app's own icon, for the Settings main page's header card.
const APP_ICON: &[u8] = include_bytes!("../../../docs/icon.svg");

/// A file handed back: its bytes, or None when nothing was picked.
pub type GotFile = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;
/// A picked address or scanned code, or None.
pub type GotText = Box<dyn FnOnce(Option<String>) + Send>;

/// What the screens need from the phone besides what To Do's logic needs (the shell on Android).
pub trait AppPhone: Phone {
    /// Opens a link (the privacy policy, feedback, Help).
    fn open_link(&self, _url: &str) {}
    /// One of Android's own settings pages (`notifications`, `exact_alarms`, `app`, `accessibility`).
    fn open_system(&self, _page: &str) {}
    /// Hide from screenshots.
    fn secure_screen(&self, _on: bool) {}
    /// Starts noticing screenshot tries.
    fn watch_screenshots(&self) {}
    /// A screenshot was tried since last asked.
    fn screenshot_tried(&self) -> bool {
        false
    }
    /// The phone can say when a screenshot is tried.
    fn can_notice_screenshots(&self) -> bool {
        false
    }
    /// The phone's region ("AU").
    fn country(&self) -> String {
        "AU".into()
    }
    /// The phone's own 12 or 24-hour choice.
    fn phone_24(&self) -> Option<bool> {
        None
    }
    /// The first day of the week (1 Sunday … 7 Saturday) from the phone's calendar, for its region or `country`.
    fn first_day(&self, _country: Option<&str>) -> Option<i32> {
        None
    }
    /// Android's version, for feedback.
    fn android(&self) -> String {
        String::new()
    }
    /// Copies text.
    fn copy(&self, _text: &str) {}
    /// Android's share sheet with words.
    fn share_text(&self, _title: &str, _words: &str) {}
    /// Android's share sheet with a file.
    fn share_file(&self, _name: &str, _mime: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(w("plenty_move_failed"))
    }
    /// Saves a file where the person picks; `then` hears whether it was written.
    fn save_file(
        &self,
        _name: &str,
        _mime: &str,
        _bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        then(false);
    }
    /// Opens a file the person picks.
    fn open_file(&self, then: GotFile) {
        then(None);
    }
    /// Picks a folder (kept across restarts): its address.
    fn pick_folder(&self, then: GotText) {
        then(None);
    }
    /// Scans a QR code with the camera.
    fn scan_code(&self, _prompt: &str, then: GotText) {
        then(None);
    }
    /// Android's fingerprint prompt: 1 recognised, 0 cancelled, -1 none set up.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        then(-1);
    }
    /// Asks for a permission (`notifications`, `camera`).
    fn ask(&self, _permission: &str) {}
    /// Whether the camera is allowed.
    fn camera_allowed(&self) -> bool {
        false
    }
    /// The backup password is set.
    fn has_backup_password(&self) -> bool {
        false
    }
    /// Sets (or with None clears) the backup password, sealed by the Keystore.
    fn set_backup_password(&self, _password: Option<&str>) -> Result<(), String> {
        Err(w("plenty_move_failed"))
    }
    /// A backup into a picked folder (Plenty Core's `schedule::run`): the newest `keep` stay.
    fn backup_into(
        &self,
        _tree: &str,
        _bytes: &[u8],
        _name: &str,
        _local: &str,
        _keep: usize,
    ) -> Result<(), String> {
        Err(w("ta_backup_where"))
    }
    /// This phone's Wi-Fi address and the app's package, for sending over the Wi-Fi.
    fn nearby(&self) -> Option<(String, String)> {
        None
    }
    /// This phone's name ("Pixel 9a").
    fn device_name(&self) -> String {
        "Phone".into()
    }
    /// Plenty Connect's client (None on a computer).
    fn client(&self) -> Option<Arc<plenty_sync::Client>> {
        None
    }
    /// Another Plenty app on this phone that's joined: its package and what it says.
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        None
    }
    /// A join link for To Do from another joined Plenty app on this phone.
    fn code_from(&self, _package: &str) -> Result<plenty_sync::link::JoinLink, String> {
        Err(w("plenty_connect_bad_link"))
    }
    /// Other ways to sync's place (pairs, the folder, its keys), sealed by the Keystore; None on a computer.
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// One sync with your other phones and the folder, away from the screen; `then` hears how it went.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairs with another phone: showing a code (`scanned` None, `show` gets the link) or with a scanned one;
    /// `check` asks the person to check the six digits; `then` hears the other phone's name.
    fn pair(
        &self,
        _scanned: Option<String>,
        _show: Box<dyn Fn(String) + Send + Sync>,
        _check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        _stop: Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        then(Err(plenty_sync::phone::runner::PairProblem::NoWifi));
    }
    /// Pairings in To Do's sister apps on this phone that this one hasn't got.
    fn pair_offers(
        &self,
        _mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        then(Vec::new());
    }
    /// The other Plenty apps here that use the pairing `id`.
    fn pair_used_by(&self, _id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        then(Vec::new());
    }
    /// Unpairs `id` in every Plenty app here.
    fn unpair_everywhere(&self, _id: String) {}
    /// Stops syncing through the folder (this phone's file taken out of it).
    fn stop_folder(&self) {}
    /// Another app's name on the screen, from its package.
    fn app_label(&self, _package: &str) -> Option<String> {
        None
    }
}

/// Shows a QR code to scan (pairing), with Done to close it.
fn show_code(win: &TodoWindow, title: &str, link: &str, hint: &str) {
    win.set_so_title(title.into());
    let qr = plenty_ui::qr::rgba(link, 6);
    win.set_so_has_code(qr.is_some());
    if let Some((wd, ht, px)) = qr {
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        win.set_so_code(slint::Image::from_rgba8(buf));
    }
    win.set_so_code_label(w("plenty_sync_pair_title").into());
    win.set_so_line(hint.into());
    win.set_so_another(w("plenty_done").into());
    win.set_so_done(w("cancel").into());
    win.set_dialog(13);
}

/// What's on screen besides what's kept.
struct Ui {
    k: Arc<Mutex<Todo>>,
    nav: Nav,
    tabs: Tabs,
    today_q: String,
    lists_q: String,
    chip: usize,
    selection: Selection,
    width: f32,
    /// The lists on the grid now, by name, in order.
    shown: Vec<String>,
    /// The list on its screen (a name, or a smart list's key).
    open_list: Option<String>,
    show_done: bool,
    /// What Undo brings back (bin entries).
    undo: Vec<String>,
    form: Option<FormSt>,
    ld: Option<LdSt>,
    sheet: Option<plenty_ui::share::Sheet>,
    /// A choice dialog open for something of To Do's: what, and its values.
    choosing: Option<(String, Vec<String>)>,
    /// What the confirm dialog does.
    confirming: Option<String>,
    /// The to-do a menu is open for.
    held: Option<String>,
    country: String,
    ss_back: i32,
    ptime: plenty_ui::pick::Time,
    pdate: plenty_ui::pick::Date,
    /// What the time picker is for: "form" or "day_reminder".
    time_for: String,
    join_link: Option<plenty_sync::link::JoinLink>,
    /// Choose what to export (None) or import (the file).
    picking: Option<Option<Vec<u8>>>,
    /// What the password dialog is for.
    pass_for: String,
    /// A file waiting for its password, and what it's for (import or restore).
    locked_file: Option<Vec<u8>>,
    sync_now: SyncNow,
    welcome: Option<(String, plenty_sync::family::Status)>,
    people: Vec<(String, String)>,
    /// The first day of the week, from the phone's calendar (set each time the region is worked out).
    first_day: std::cell::Cell<Option<i32>>,
}

/// New to-do or Change to-do.
struct FormSt {
    form: TodoForm,
    start: TodoForm,
    item: Option<TodoItem>,
}

/// Change list (or New list).
struct LdSt {
    form: ListForm,
    old: Option<TodoList>,
}

impl Ui {
    fn t(&self) -> std::sync::MutexGuard<'_, Todo> {
        kept::lock(&self.k)
    }

    fn region(&self, phone: &dyn AppPhone) -> Region {
        let r = Region::new(
            self.t().shared.region.clone(),
            &self.country,
            None,
            phone.phone_24(),
        );
        // the phone's own calendar says which day starts the week (Australia: Monday), as 0.20.4 read it
        let day = if r.follows_phone() {
            phone.first_day(None)
        } else {
            phone.first_day(Some(r.country()))
        };
        let r = r.with_phone_first_day(day);
        self.first_day.set(Some(r.defaults().first_day));
        r
    }

    fn style(&self, phone: &dyn AppPhone) -> TimeStyle {
        TimeStyle {
            h24: self.region(phone).use_24_hour(),
        }
    }

    fn ctx(&self) -> Ctx {
        let t = self.t();
        Ctx {
            app: pages::app(),
            bar: BAR,
            accent: ACCENT,
            phone_country: self.country.clone(),
            today: today(),
            licence: "GPL-3.0".into(),
            credits: pages::credits(),
            internet: true,
            your_data: vec![],
            lock: (t.lock.on, t.lock.after_ms),
            online: vec![],
            phone_first_day: self.first_day.get(),
        }
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today() -> (i32, u32, u32) {
    jiff::Timestamp::from_millisecond(now_ms())
        .map(|t| {
            let d = t.to_zoned(jiff::tz::TimeZone::system()).date();
            (i32::from(d.year()), d.month() as u32, d.day() as u32)
        })
        .unwrap_or((2026, 1, 1))
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

fn colour(c: u32) -> slint::Color {
    slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn say(win: &TodoWindow, text: Option<String>) {
    if let Some(t) = text.filter(|t| !t.is_empty()) {
        win.set_can_undo(false);
        win.set_message(t.into());
    }
}

fn menu(win: &TodoWindow, items: &[(String, bool, bool)], which: i32) {
    let m: Vec<MenuItem> = items
        .iter()
        .map(|(t, ticked, danger)| MenuItem {
            title: t.clone().into(),
            line: SharedString::new(),
            ticked: *ticked,
            danger: *danger,
        })
        .collect();
    win.set_menu_items(ModelRc::new(VecModel::from(m)));
    win.set_menu(which);
    win.set_menu_was(which);
}

fn choose(
    win: &TodoWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    options: Vec<(String, String)>,
    now: &str,
) {
    win.set_choice_title(title.into());
    win.set_choice_index(options.iter().position(|(v, _)| v == now).unwrap_or(0) as i32);
    win.set_choice_options(strings(options.iter().map(|(_, n)| n.clone()).collect()));
    st.choosing = Some((what.into(), options.into_iter().map(|(v, _)| v).collect()));
    win.set_dialog(1);
}

#[allow(clippy::too_many_arguments)]
fn confirm(
    win: &TodoWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    body: &str,
    button: &str,
    cancel: &str,
    danger: bool,
) {
    st.confirming = Some(what.into());
    win.set_confirm_title(title.into());
    win.set_confirm_body(body.into());
    win.set_confirm_button(button.into());
    win.set_confirm_cancel(cancel.into());
    win.set_confirm_danger(danger);
    win.set_dialog(5);
}

// ---------------------------------------------------------------- the frame and its tabs

const TAB_IDS: [&str; 3] = ["today", "lists", "shopping"];

fn tabs_model(st: &Ui) -> ModelRc<Tab> {
    let tabs: Vec<Tab> = st
        .tabs
        .shown()
        .iter()
        .map(|id| {
            let (label, i) = match *id {
                "today" => (w("td_today"), "today"),
                "lists" => (w("td_lists"), "lists"),
                _ => (w("td_shopping"), "cart"),
            };
            Tab {
                label: label.into(),
                icon: icon(i),
                action: false,
            }
        })
        .collect();
    ModelRc::new(VecModel::from(tabs))
}

fn tab_kind(st: &Ui) -> i32 {
    match st.tabs.current() {
        "lists" => 1,
        "shopping" => 2,
        _ => 0,
    }
}

/// The Shopping tab comes and goes with shopping lists (or the setting).
fn update_tabs(st: &mut Ui) {
    let shown = {
        let t = st.t();
        todo::shopping::show_tab(&t.store, &t.settings)
    };
    st.tabs.show("shopping", shown);
}

fn show_frame(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    update_tabs(st);
    win.set_tabs(tabs_model(st));
    win.set_tab(st.tabs.index());
    win.set_tab_kind(tab_kind(st));
    if tab_kind(st) == 0 {
        show_today(win, st, phone);
    } else {
        show_lists(win, st, phone);
    }
}

fn line_of(
    item: &TodoItem,
    t: &Todo,
    show_list: bool,
    now: i64,
    zone: &jiff::tz::TimeZone,
    style: TimeStyle,
) -> Line {
    let list = t.store.list(&item.list);
    let detail = views::detail_line(item, show_list, now, zone, style);
    Line {
        kind: 0,
        id: item.id.clone().into(),
        title: item.title.clone().into(),
        line: detail.clone().into(),
        done: item.done,
        late: !item.done && todo::due::is_late(item, now, zone),
        ha: views::ha_badge(item, list.as_ref()),
        can_tick: can_change(list.as_ref(), &act::me(t)),
        spoken: views::spoken_row(item, &detail).into(),
        tick_spoken: views::tick_words(item).into(),
    }
}

fn label(text: String, late: bool) -> Line {
    Line {
        kind: 1,
        title: text.into(),
        late,
        ..Line::default()
    }
}

fn quiet(text: String) -> Line {
    Line {
        kind: 3,
        title: text.into(),
        ..Line::default()
    }
}

fn show_today(win: &TodoWindow, st: &Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let zone = tz(phone);
    let style = st.style(phone);
    let t = st.t();
    let v = views::today(&t.store, &st.today_q, now, &zone);
    let mut lines = Vec::new();
    if !v.overdue.is_empty() {
        lines.push(label(views::overdue_label(), true));
        lines.extend(
            v.overdue
                .iter()
                .map(|i| line_of(i, &t, true, now, &zone, style)),
        );
    }
    lines.push(label(views::today_label(now, &zone), false));
    if let Some(e) = &v.empty {
        lines.push(quiet(e.clone()));
    }
    lines.extend(
        v.today
            .iter()
            .map(|i| line_of(i, &t, true, now, &zone, style)),
    );
    if !v.coming.is_empty() {
        lines.push(label(views::coming_label(), false));
        lines.extend(
            v.coming
                .iter()
                .map(|i| line_of(i, &t, true, now, &zone, style)),
        );
    }
    win.set_today_lines(ModelRc::new(VecModel::from(lines)));
}

fn shopping_tab(st: &Ui) -> bool {
    tab_kind(st) == 2
}

fn argb(c: u32) -> slint::Color {
    colour(c & 0xFF_FFFF)
}

fn show_lists(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let shopping = shopping_tab(st);
    let zone = tz(phone);
    let chips = Chip::for_tab(shopping);
    let chip = chips.get(st.chip).copied().unwrap_or(Chip::All);
    let (cards, names, sort, grid, empty, none) = {
        let t = st.t();
        let sort = ListSort::parse(&t.settings.text("list_sort"));
        let grid = t.settings.bool("grid");
        let sticky = t.settings.look() == Look::Sticky;
        let lists = views::notes(&t.store, shopping, chip, &st.lists_q, sort, &zone);
        let cards: Vec<GridCard> = lists
            .iter()
            .map(|l| {
                let s = views::summary(&t.store, l, grid, st.selection.has(&l.name));
                let ha = s.badge == Some(views::Badge::HomeAssistant);
                GridCard {
                    title: l.name.clone().into(),
                    count: if sticky {
                        s.count.clone()
                    } else {
                        s.done_of.clone()
                    }
                    .into(),
                    rows: strings(s.preview.clone()),
                    more: s.more.clone().unwrap_or_default().into(),
                    badge: s.badge.map(|b| b.words()).unwrap_or_default().into(),
                    badge_colour: if ha {
                        colour(0x18BCF2)
                    } else {
                        colour(0x2A2A2A)
                    },
                    badge_ink: if ha {
                        colour(0x1A1A1A)
                    } else {
                        colour(0xFFFFFF)
                    },
                    coloured: sticky,
                    colour: argb(todo::look::note_colour(l)),
                    ink: colour(0x2A2A2A),
                    progress: if sticky {
                        -1.0
                    } else {
                        f32::from(s.progress) / 100.0
                    },
                    round: !sticky,
                    can_pin: true,
                    pinned: l.pinned,
                    pin_spoken: s.pin_words.clone().into(),
                    selected: st.selection.has(&l.name),
                    group: if l.pinned { 0 } else { 1 },
                    spoken: s.spoken.clone().into(),
                }
            })
            .collect();
        let names: Vec<String> = lists.iter().map(|l| l.name.clone()).collect();
        let empty = chip.empty_words(!st.lists_q.trim().is_empty());
        let none = views::no_lists_yet(&t.store, shopping);
        (cards, names, sort, grid, empty, none)
    };
    st.selection.keep(names.iter().map(String::as_str));
    st.shown = names;
    win.set_lists_title(w(if shopping { "td_shopping" } else { "td_lists" }).into());
    win.set_lists_hint(
        w(if shopping {
            "td_search_shopping"
        } else {
            "td_search_lists"
        })
        .into(),
    );
    win.set_chips(strings(chips.iter().map(|c| c.words()).collect()));
    win.set_chip(st.chip as i32);
    win.set_cards(ModelRc::new(VecModel::from(cards)));
    win.set_columns(plenty_ui::arrange::columns(st.width, !grid));
    win.set_lists_empty(empty.into());
    win.set_no_lists(none.is_some());
    if let Some((title, line, button)) = none {
        win.set_no_lists_title(title.into());
        win.set_no_lists_line(line.into());
        win.set_no_lists_button(button.into());
    }
    win.set_new_list_label(
        w(if shopping {
            "td_new_shopping_list"
        } else {
            "td_new_list"
        })
        .into(),
    );
    win.set_can_drag(sort == ListSort::Custom);
    win.set_selecting(st.selection.is_on());
    win.set_select_count(st.selection.count_words().into());
    let shown: Vec<&str> = st.shown.iter().map(String::as_str).collect();
    win.set_only_selected(st.selection.only(&shown));
    let sel = selection_view(st);
    win.set_w_pin(sel.pin.into());
    win.set_w_archive(sel.archive.into());
}

fn selection_view(st: &Ui) -> views::Selection {
    let t = st.t();
    let lists: Vec<TodoList> = st
        .selection
        .ids()
        .iter()
        .filter_map(|n| t.store.list(n))
        .collect();
    let refs: Vec<&TodoList> = lists.iter().collect();
    views::selection(&refs, &act::me(&t))
}

// ---------------------------------------------------------------- a list's screen

fn open_list(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, name: &str) {
    let here = Smart::of(name).is_some() || st.t().store.list(name).is_some();
    if !here {
        say(win, Some(w("td_list_gone")));
        return;
    }
    st.open_list = Some(name.to_string());
    st.show_done = false;
    win.set_add_text(SharedString::new());
    show_list(win, st, phone);
    win.set_screen(4);
}

fn share_words(st: &Ui, share: &str) -> String {
    plenty_ui::share::label(Some(share), |id| {
        st.people
            .iter()
            .find(|(p, _)| p == id)
            .map(|(_, n)| n.clone())
    })
}

fn show_list(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(name) = st.open_list.clone() else {
        return;
    };
    let now = phone.now();
    let zone = tz(phone);
    let style = st.style(phone);
    let smart = Smart::of(&name);
    let t = st.t();
    let me = act::me(&t);
    let list = t.store.list(&name);
    if smart.is_none() && list.is_none() {
        drop(t);
        st.open_list = None;
        win.set_screen(0);
        return;
    }
    let mut lines = Vec::new();
    if let Some(l) = &list {
        if let Some(info) = views::info_line(l, &me, &share_words(st, &l.share)) {
            let badge = views::Badge::of(l);
            lines.push(Line {
                kind: 4,
                title: info.into(),
                line: badge.map(|b| b.words()).unwrap_or_default().into(),
                ha: badge == Some(views::Badge::HomeAssistant),
                ..Line::default()
            });
        }
        if !can_change(Some(l), &me) {
            lines.push(quiet(w("td_view_only")));
        }
    }
    if let Some(s) = smart {
        lines.push(Line {
            kind: 4,
            title: s.info().into(),
            ..Line::default()
        });
    }
    let items = match smart {
        Some(s) => s.items(&t.store, now, &zone),
        None => t.store.items(Some(&name)),
    };
    let rows = views::list_rows(
        items,
        t.settings.bool("ticked_to_bottom"),
        st.show_done,
        smart.is_some(),
    );
    lines.extend(
        rows.open
            .iter()
            .map(|i| line_of(i, &t, smart.is_some(), now, &zone, style)),
    );
    if let Some(e) = rows.empty {
        lines.push(quiet(e));
    }
    if let Some(f) = rows.fold {
        lines.push(Line {
            kind: 2,
            title: f.into(),
            ..Line::default()
        });
    }
    lines.extend(
        rows.done
            .iter()
            .map(|i| line_of(i, &t, smart.is_some(), now, &zone, style)),
    );
    let m = views::list_menu(list.as_ref(), smart.is_some(), &me);
    win.set_list_title(
        smart
            .map(Smart::title)
            .unwrap_or_else(|| name.clone())
            .into(),
    );
    win.set_list_lines(ModelRc::new(VecModel::from(lines)));
    win.set_list_can_change(m.change_list);
    win.set_list_can_add(m.add_bar);
    win.set_w_add_hint(
        list.as_ref()
            .filter(|l| l.is_shopping())
            .map(|_| w("td_title_shopping"))
            .unwrap_or_else(|| w("td_add_hint"))
            .into(),
    );
}

// ---------------------------------------------------------------- New to-do and Change to-do

fn open_form(
    win: &TodoWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    item: Option<TodoItem>,
    list: Option<String>,
    day_today: bool,
) {
    let zone = tz(phone);
    let form = match &item {
        Some(i) => TodoForm::of(i, &zone),
        None => {
            let t = st.t();
            let list = list
                .filter(|l| Smart::of(l).is_none() && t.store.list(l).is_some())
                .unwrap_or_else(|| {
                    if !t.own.last_list.is_empty()
                        && t.store
                            .list(&t.own.last_list)
                            .is_some_and(|l| !l.is_shopping())
                    {
                        t.own.last_list.clone()
                    } else {
                        views::list_for_new_todo(&t.store, &act::me(&t))
                    }
                });
            let day = day_today.then(|| todo::due::date_of(phone.now(), &zone));
            TodoForm::new(&list, day)
        }
    };
    win.set_fm_title(
        w(if item.is_some() {
            "td_edit"
        } else {
            "td_new_todo"
        })
        .into(),
    );
    win.set_fm_name(form.title.clone().into());
    win.set_fm_notes(form.notes.clone().into());
    win.set_fm_name_problem(SharedString::new());
    win.set_fm_has_menu(item.is_some());
    win.set_fm_asking(false);
    let shopping = st
        .t()
        .store
        .list(&form.list)
        .is_some_and(|l| l.is_shopping());
    win.set_fm_name_label(
        w(if shopping {
            "td_title_shopping"
        } else {
            "td_title"
        })
        .into(),
    );
    st.form = Some(FormSt {
        start: form.clone(),
        form,
        item,
    });
    show_form(win, st, phone);
    win.set_screen(6);
}

fn show_form(win: &TodoWindow, st: &Ui, phone: &dyn AppPhone) {
    let Some(f) = &st.form else { return };
    let zone = tz(phone);
    let style = st.style(phone);
    let (chips, lit) = todo::due::when_chips(phone.now(), &zone, f.form.day);
    win.set_fm_chips(strings(chips.iter().map(|c| c.words()).collect()));
    win.set_fm_chip(lit as i32);
    let has_time = f.form.minutes.is_some();
    let day_at = st.t().settings.day_reminder_at();
    let time = match (f.form.day, f.form.minutes) {
        (None, _) => w("td_no_date"),
        (Some(_), None) => w("td_all_day"),
        (Some(_), Some(m)) => todo::due::minutes_words(m, style),
    };
    let chosen = todo::remind::chosen(f.form.remind, f.form.remind_before, has_time);
    let remind = todo::remind::choices(has_time, day_at, style)
        .into_iter()
        .find(|(v, _)| *v == chosen)
        .map(|(_, w)| w)
        .unwrap_or_default();
    let row = |id: &str, t: &str, v: String, i: &str| FormRow {
        id: id.into(),
        title: w(t).into(),
        value: v.into(),
        icon: icon(i),
    };
    let mut rows = vec![row("time", "td_pick_time", time, "calendar")];
    if f.form.day.is_some() {
        rows.push(row(
            "repeat",
            "td_repeat",
            todo::repeat::label(f.form.repeat.as_deref()),
            "repeat",
        ));
        rows.push(row("remind", "ts_remind", remind, "bell"));
    }
    rows.push(row("list", "td_list", f.form.list.clone(), "list"));
    if let Some(r) = rows.first_mut() {
        r.title = w("td_pick_time").into();
    }
    win.set_fm_rows(ModelRc::new(VecModel::from(rows)));
}

fn form_from_screen(win: &TodoWindow, st: &mut Ui) {
    if let Some(f) = st.form.as_mut() {
        f.form.title = win.get_fm_name().to_string();
        f.form.notes = win.get_fm_notes().to_string();
    }
}

fn close_form(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    st.form = None;
    if st.open_list.is_some() {
        show_list(win, st, phone);
        win.set_screen(4);
    } else {
        show_frame(win, st, phone);
        win.set_screen(0);
    }
}

fn save_form(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    form_from_screen(win, st);
    let Some(f) = &st.form else { return };
    let zone = tz(phone);
    let result = {
        let mut t = st.t();
        let top = t.settings.bool("new_at_top");
        let r = f
            .form
            .save(&mut t.store, f.item.as_ref(), top, phone.now(), &zone);
        if r.is_ok() {
            t.own.last_list = f.form.list.clone();
            act::changed(phone, &mut t);
        }
        r
    };
    match result {
        Err(e) => win.set_fm_name_problem(e.into()),
        Ok((item, moved)) => {
            if item.remind && item.due.is_some() && !phone.notifications_allowed() {
                phone.ask("notifications");
                say(win, Some(w("td_needs_notifications")));
            } else {
                say(win, moved);
            }
            close_form(win, st, phone);
        }
    }
}

// ---------------------------------------------------------------- Change list

fn colour_values() -> Vec<(i64, String)> {
    todo::look::colour_choices()
}

fn open_ld(win: &TodoWindow, st: &mut Ui, old: Option<TodoList>, shopping: bool) {
    let form = match &old {
        Some(l) => ListForm::of(l),
        None => ListForm::new(shopping),
    };
    let choices = colour_values();
    let auto = old
        .as_ref()
        .map(|l| {
            let mut a = l.clone();
            a.color = 0;
            todo::look::note_colour(&a)
        })
        .unwrap_or(0xFFFF_F1B8);
    win.set_ld_colours(ModelRc::new(VecModel::from(
        choices
            .iter()
            .map(|(v, _)| if *v == 0 { argb(auto) } else { argb(*v as u32) })
            .collect::<Vec<_>>(),
    )));
    win.set_ld_colours_spoken(strings(choices.iter().map(|(_, n)| n.clone()).collect()));
    win.set_ld_colour(
        choices
            .iter()
            .position(|(v, _)| *v == form.color)
            .unwrap_or(0) as i32,
    );
    win.set_ld_title(
        w(match (&old, shopping || form.shopping) {
            (Some(_), _) => "td_edit_list",
            (None, true) => "td_new_shopping_list",
            (None, false) => "td_new_list",
        })
        .into(),
    );
    win.set_ld_name(form.name.clone().into());
    win.set_ld_name_label(w("td_list_name").into());
    win.set_ld_problem(SharedString::new());
    win.set_ld_shopping(form.shopping);
    st.ld = Some(LdSt { form, old });
    show_ld(win, st);
    win.set_dialog(11);
}

fn place_of(form: &ListForm) -> plenty_ui::share::Place {
    if form.local {
        plenty_ui::share::Place::Device
    } else if form.share != todo::record::PRIVATE {
        plenty_ui::share::Place::Family
    } else {
        plenty_ui::share::Place::Account
    }
}

fn show_ld(win: &TodoWindow, st: &Ui) {
    let Some(ld) = &st.ld else { return };
    let t = st.t();
    let me = act::me(&t);
    let can_share = todo::access::can_share(ld.old.as_ref(), &me)
        && ld.old.as_ref().is_none_or(|l| l.ha_list.is_none());
    let where_words = match place_of(&ld.form) {
        plenty_ui::share::Place::Device => w("td_on_phone_only"),
        _ => share_words(st, &ld.form.share),
    };
    win.set_ld_can_share(can_share);
    win.set_ld_where(where_words.into());
    let has_ha = t.own.hello.ha_connected && !t.own.hello.ha_lists.is_empty();
    win.set_ld_has_ha(has_ha);
    let ha = ld
        .form
        .ha_list
        .as_ref()
        .and_then(|e| {
            t.own
                .hello
                .ha_lists
                .iter()
                .find(|(x, _)| x == e)
                .map(|(_, n)| n.clone())
        })
        .unwrap_or_else(|| w("td_ha_none"));
    win.set_ld_ha(ha.into());
}

fn ld_from_screen(win: &TodoWindow, st: &mut Ui) {
    if let Some(ld) = st.ld.as_mut() {
        ld.form.name = win.get_ld_name().to_string();
        ld.form.shopping = win.get_ld_shopping();
        ld.form.color = colour_values()
            .get(usize::try_from(win.get_ld_colour()).unwrap_or(0))
            .map(|(v, _)| *v)
            .unwrap_or(0);
    }
}

fn open_sheet(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(ld) = &st.ld else { return };
    let joined = phone.client().is_some_and(|c| c.is_joined());
    let sheet = plenty_ui::share::Sheet::new(
        Some(&ld.form.share),
        place_of(&ld.form),
        &st.people,
        joined,
        ld.old
            .as_ref()
            .is_none_or(|l| l.local || l.server_id.is_none()),
        joined,
    );
    st.sheet = Some(sheet);
    show_sheet(win, st);
    win.set_sh_title(w("ta_where_kept").into());
    win.set_dialog(12);
}

fn show_sheet(win: &TodoWindow, st: &Ui) {
    let Some(s) = &st.sheet else { return };
    win.set_sh_places(ModelRc::new(VecModel::from(
        s.place_rows()
            .into_iter()
            .map(|p| SharePlace {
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
            .map(|p| SharePerson {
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

fn save_ld(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    ld_from_screen(win, st);
    let Some(ld) = &st.ld else { return };
    let result = {
        let mut t = st.t();
        let r = ld.form.save(&mut t.store, ld.old.as_ref(), phone.now());
        if r.is_ok() {
            act::changed(phone, &mut t);
        }
        r
    };
    match result {
        Err(p) => win.set_ld_problem(p.words().into()),
        Ok(name) => {
            win.set_dialog(0);
            let renamed = ld.old.as_ref().map(|o| o.name != name).unwrap_or(false);
            st.ld = None;
            if renamed || st.open_list.is_some() {
                st.open_list = Some(name);
                show_list(win, st, phone);
            }
            show_frame(win, st, phone);
        }
    }
}

// ---------------------------------------------------------------- Settings

/// The pages To Do fills, or None for Plenty Core to build.
fn own_page(st: &Ui, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    let t = st.t();
    let client = phone.client();
    let joined = client.as_ref().is_some_and(|c| c.is_joined());
    let a = pages::Allowed {
        notifications: phone.notifications_allowed(),
        exact: phone.exact_allowed(),
        camera: phone.camera_allowed(),
        joined,
        h24: Region::new(t.shared.region.clone(), &st.country, None, phone.phone_24())
            .use_24_hour(),
    };
    if let Some(p) = pages::page(&t, id, a) {
        return Some(p);
    }
    drop(t);
    if let Some(p) = othersync::page(st, phone, id) {
        return Some(p);
    }
    let t = st.t();
    match id {
        ids::PRIVACY => Some(pages::privacy(&t, t.lock.on, t.lock.after_ms)),
        ids::BACKUPS => Some(todo_logic::data::backups_page(
            &t,
            phone.has_backup_password(),
            joined,
            phone.now(),
            Some(t.settings.text("folder"))
                .filter(|f| !f.is_empty())
                .map(|f| todo_logic::data::folder_name(&f)),
        )),
        ids::CONNECT => {
            let c = client.as_ref();
            let welcome = if joined {
                None
            } else {
                st.welcome.as_ref().map(|(_, s)| {
                    (
                        s.person.clone().unwrap_or_default(),
                        s.house.clone().unwrap_or_default(),
                    )
                })
            };
            Some(plenty_ui::settings::connect(
                &plenty_ui::settings::Connect {
                    description: None,
                    note: None,
                    joined,
                    needs_rejoin: c.is_some_and(|c| c.needs_rejoin()),
                    server: c.and_then(|c| c.server_name()),
                    person: c.and_then(|c| c.person_name()),
                    device: c.and_then(|c| c.device_name()),
                    home: c.and_then(|c| c.home()),
                    away: c.and_then(|c| c.away()),
                    encrypted: match c {
                        Some(c) if c.needs_rejoin() => plenty_ui::settings::Encrypted::Rejoin,
                        Some(c) if c.is_key_checked() => plenty_ui::settings::Encrypted::Yes,
                        Some(c) if c.is_encrypted() => plenty_ui::settings::Encrypted::Unchecked,
                        _ => plenty_ui::settings::Encrypted::No,
                    },
                    last_sync: t.own.last_sync,
                    now: phone.now(),
                    last_problem: t.own.last_problem.clone(),
                    sync_now: st.sync_now.clone(),
                    waiting_for: None,
                    every: t.own.sync_minutes,
                    kinds: pages::kinds(&t),
                    stays_here: pages::stays_here(),
                    welcome_back: welcome,
                },
            ))
        }
        _ => None,
    }
}

fn show_settings(win: &TodoWindow, st: &Ui, phone: &dyn AppPhone) {
    let _ = st.region(phone);
    let cx = st.ctx();
    let (page, ic) = {
        let s = st.t().shared.clone();
        let own = |id: &str| own_page(st, phone, id);
        (
            st.nav.page(&s, &cx, &own),
            st.nav.header_icon(&s, &cx, &own),
        )
    };
    win.set_settings_title(page.title.clone().into());
    win.set_settings_header(
        if st.nav.query.trim().is_empty() {
            if st.nav.stack.is_empty() {
                w("app_home_name")
            } else {
                page.title.clone()
            }
        } else {
            String::new()
        }
        .into(),
    );
    win.set_settings_line(page.description.clone().into());
    let (img, has, is_app) = settings_header_icon(&ic, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    win.set_settings_sections(settings_sections(&page));
}

fn show_bin(win: &TodoWindow, st: &Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let r = st.region(phone);
    let offset = tz(phone)
        .to_offset(jiff::Timestamp::from_millisecond(now).unwrap_or(jiff::Timestamp::UNIX_EPOCH))
        .seconds()
        / 60;
    let t = st.t();
    let items: Vec<BinItem> = t
        .bin
        .iter()
        .map(|b| BinItem {
            title: if b.detail.is_empty() {
                b.title.clone()
            } else {
                format!("{} · {}", b.title, b.detail)
            }
            .into(),
            line: plenty_ui::bin::line(
                b.at,
                now,
                i64::from(offset),
                &r.date_format(),
                r.use_24_hour(),
            )
            .into(),
        })
        .collect();
    win.set_bin_items(ModelRc::new(VecModel::from(items)));
    let bw = plenty_ui::bin::words();
    win.set_bin_title(bw.title.into());
    win.set_bin_explain(bw.explain.into());
    win.set_bin_nothing(bw.nothing.into());
    win.set_bin_empty_label(bw.empty.into());
    win.set_bin_restore(bw.restore.into());
    win.set_bin_use(t.shared.use_bin);
    win.set_bin_use_label(bw.use_label.into());
    win.set_bin_use_info(bw.use_info.into());
    win.set_bin_export_label(bw.export.into());
}

fn apply_look(win: &TodoWindow, st: &Ui) {
    let t = st.t();
    let c = &t.shared.choices;
    apply_theme(win, c, true, BAR, ACCENT);
    win.set_long_messages(c.long_messages);
    win.set_tab_labels(c.tab_labels == 0);
}

/// A Settings value: To Do's own, What this app sends, a Plenty Connect or Backups choice, or a shared one.
fn set_value(
    win: &TodoWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    key: &str,
    v: &Value,
    row: Option<&Row>,
) {
    if let Some(kind) = row.and_then(Row::sends_kind) {
        let mut t = st.t();
        todo_logic::connect::set_sends(&mut t, kind, matches!(v, Value::Bool(true)));
        t.save_app();
        phone.run_job(act::SYNC_JOB, true);
        return;
    }
    match key {
        "sync_minutes" => {
            if let Value::Int(m) = v {
                let mut t = st.t();
                t.own.sync_minutes = *m;
                t.save_app();
                phone.every(act::SYNC_JOB, *m);
            }
            return;
        }
        "every" => {
            if let Value::Text(e) = v {
                let mut t = st.t();
                todo_logic::data::set_every(&mut t, e);
                t.save_app();
            }
            return;
        }
        "keep" => {
            if let Value::Int(n) = v {
                let mut t = st.t();
                t.own.backup_keep = usize::try_from(*n).ok();
                t.save_app();
            }
            return;
        }
        "plenty_backup_password" => {
            if matches!(v, Value::Bool(true)) {
                st.pass_for = "backup_password".into();
                ask_password(
                    win,
                    &w("plenty_backup_password"),
                    &w("plenty_backup_password_info"),
                    &w("ta_ok"),
                );
            } else {
                let _ = phone.set_backup_password(None);
            }
            return;
        }
        "unlock_timeout_duration_ms" => {
            if let Value::Int(ms) = v {
                let mut t = st.t();
                t.lock.after_ms = (*ms).max(0);
                t.save_app();
            }
            return;
        }
        _ => {}
    }
    let was_look = st.t().settings.text("look");
    let own = {
        let mut t = st.t();
        let own = pages::set(&mut t, key, v);
        if own {
            crate::kept::lock(&st.k).save_app();
        }
        own
    };
    if own {
        if key == "reminders" && matches!(v, Value::Bool(true)) && !phone.notifications_allowed() {
            phone.ask("notifications");
        }
        if key.starts_with("notify_")
            && matches!(v, Value::Bool(true))
            && !phone.notifications_allowed()
        {
            phone.ask("notifications");
        }
        if key == "look" && st.t().settings.text("look") != was_look {
            apply_look(win, st);
        }
        let t = st.t();
        todo_logic::remind::replan(phone, &t);
        drop(t);
        phone.widgets_changed();
        return;
    }
    let changed = {
        let mut t = st.t();
        let c = t.shared.set(key, v);
        if c {
            t.save_app();
        }
        c
    };
    if changed {
        if key == "plenty_secure_screen" {
            phone.secure_screen(st.t().shared.hide_screens);
        }
        if key == "plenty_widget_style" || key == "plenty_bar_color" || key == "plenty_accent_color"
        {
            phone.widgets_changed();
        }
        apply_look(win, st);
    }
}

fn ask_password(win: &TodoWindow, title: &str, body: &str, main: &str) {
    win.set_pw_title(title.into());
    win.set_pw_body(body.into());
    win.set_pw_label(w("ta_password_label").into());
    win.set_pw_problem(SharedString::new());
    win.set_pw_main(main.into());
    win.set_pw_cancel(w("cancel").into());
    win.set_pw_text(SharedString::new());
    win.set_dialog(14);
}

fn show_pick(win: &TodoWindow, export: bool, data: bool, settings: bool) {
    use plenty_ui::words::word;
    win.set_pick_title(
        word(if export {
            "plenty_data_choose_export"
        } else {
            "plenty_data_choose_import"
        })
        .into(),
    );
    win.set_pick_intro(
        word(if export {
            "plenty_pick_export_intro"
        } else {
            "plenty_pick_import_intro"
        })
        .into(),
    );
    win.set_pick_main(
        word(if export {
            "plenty_everything_export"
        } else {
            "plenty_everything_import"
        })
        .into(),
    );
    win.set_pick_data_label(
        w("td_sends_lists")
            .replace(" and their to-dos", " and to-dos")
            .into(),
    );
    win.set_pick_settings_label(word("plenty_everything_part_settings").into());
    win.set_pick_has_data(data);
    win.set_pick_has_settings(settings);
    win.set_pick_data(data);
    win.set_pick_settings(export && false || settings && !export);
    win.set_pick_export(export);
    win.set_pick_formats(strings(todo_logic::data::formats()));
    win.set_pick_format(0);
    win.set_dialog(10);
}

/// Brings a file in (Choose what to import, a backup, a transfer); a locked one asks for its password first.
fn bring_in(
    win: &TodoWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    bytes: Vec<u8>,
    data: bool,
    settings: bool,
) {
    if todo_logic::data::is_locked(&bytes) {
        st.locked_file = Some(bytes);
        st.pass_for = format!("unlock:{}{}", u8::from(data), u8::from(settings));
        ask_password(
            win,
            &w("ta_password_title"),
            "",
            &w("plenty_everything_import"),
        );
        return;
    }
    let said = {
        let mut t = st.t();
        let r = todo_logic::data::import(&mut t, &bytes, data, settings, phone.now(), &tz(phone));
        if r.is_ok() {
            act::changed(phone, &mut t);
        }
        r
    };
    apply_look(win, st);
    say(win, Some(said.unwrap_or_else(|e| e)));
    if win.get_screen() == 1 {
        show_settings(win, st, phone);
    } else {
        show_frame(win, st, phone);
    }
}

fn local_now(phone: &dyn Phone) -> jiff::civil::DateTime {
    todo_logic::phone::local_now(phone)
}

fn local_stamp(phone: &dyn Phone) -> String {
    let d = local_now(phone);
    format!(
        "{:04}-{:02}-{:02}-{:02}{:02}",
        d.year(),
        d.month(),
        d.day(),
        d.hour(),
        d.minute()
    )
}

/// Writes a backup into a folder: (folder, bytes, name, local time, how many to keep).
pub type BackupInto<'a> = dyn Fn(&str, &[u8], &str, &str, usize) -> Result<(), String> + 'a;

/// What the app does as it's left (false) and comes back (true).
type Life = RefCell<Option<Box<dyn Fn(bool)>>>;

/// Back up now (and the scheduled one): to the folder, and a copy on Plenty Connect when that's on.
pub fn back_up(
    phone: &dyn Phone,
    client: Option<Arc<plenty_sync::Client>>,
    into: &BackupInto<'_>,
    k: &Arc<Mutex<Todo>>,
) -> Result<(), String> {
    let (name, bytes, folder, keep, to_connect) = {
        let t = kept::lock(k);
        let (name, bytes) = todo_logic::data::backup(&t, todo_logic::phone::local_now(phone));
        (
            name,
            bytes,
            Some(t.settings.text("folder")).filter(|f| !f.is_empty()),
            todo_logic::data::keep(&t),
            t.settings.bool("to_connect"),
        )
    };
    let client = client.filter(|c| c.is_joined());
    if folder.is_none() && !(to_connect && client.is_some()) {
        return Err(w("ta_backup_where"));
    }
    let mut result = Ok(());
    if let Some(tree) = &folder {
        result = into(tree, &bytes, &name, &local_stamp(phone), keep);
    }
    if let (true, Some(c)) = (to_connect, client) {
        if let Err(e) = c.upload(
            &format!("/api/v1/backups?app=todo&name={name}"),
            &bytes,
            "application/json",
        ) {
            if result.is_ok() && folder.is_none() {
                result = Err(e.message);
            }
        }
    }
    let mut t = kept::lock(k);
    todo_logic::data::noted(&mut t, &result, phone.now());
    t.save_app();
    result
}

// ---------------------------------------------------------------- Plenty Connect

fn show_join(
    win: &TodoWindow,
    link: &plenty_sync::link::JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    win.set_j_bar(w("plenty_connect").into());
    win.set_j_title(v.title.into());
    win.set_j_house(v.house.into());
    win.set_j_text(v.text.into());
    win.set_j_home_label(v.home.0.into());
    win.set_j_home(v.home.1.into());
    win.set_j_away_label(v.away.0.into());
    win.set_j_away(v.away.1.into());
    win.set_j_checked(v.checked_line.into());
    win.set_j_hint(v.name_hint.into());
    win.set_j_note(v.name_note.into());
    win.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        win.set_j_name(n.into());
    }
    win.set_j_show_name(v.show_name);
    win.set_j_button(v.button.into());
    win.set_j_enabled(v.enabled);
    win.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    win.set_j_status(v.status.into());
}

/// A join link scanned or pasted: the join screen, with the household's name fetched away from the screen.
fn start_join(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    let Some(link) = plenty_sync::link::JoinLink::parse(text.trim()) else {
        say(win, Some(w("plenty_connect_bad_link")));
        return;
    };
    st.join_link = Some(link.clone());
    show_join(win, &link, None, &plenty_ui::join::State::Checking);
    win.set_screen(7);
    let Some(c) = phone.client() else { return };
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let preview = c.preview(&link).ok().flatten();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let person = preview.as_ref().and_then(|v| v.person.clone());
                show_join(
                    &win,
                    &link,
                    person.as_deref(),
                    &plenty_ui::join::State::Ready {
                        house: preview.map(|v| v.house),
                    },
                );
            }
        });
    });
}

/// Joins with the link (the join screen's button, or Use Plenty Connect?'s yes), then the first sync runs.
fn join(
    win: &TodoWindow,
    phone: &dyn AppPhone,
    link: plenty_sync::link::JoinLink,
    name: Option<String>,
    first_open: bool,
) {
    let Some(c) = phone.client() else {
        say(win, Some(w("ta_join_first")));
        return;
    };
    let device = phone.device_name();
    let weak = win.as_weak();
    let shown_link = link.clone();
    std::thread::spawn(move || {
        let result = c
            .join(&link, &device, name.as_deref())
            .and_then(|_| c.hello())
            .map(|_| c.server_name().unwrap_or_default())
            .map_err(|e| e.message);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let state = match result {
                    Ok(house) => {
                        win.invoke_synced();
                        plenty_ui::join::State::Joined { house }
                    }
                    Err(e) => plenty_ui::join::State::Failed(e),
                };
                if first_open {
                    win.set_screen(7);
                }
                show_join(&win, &shown_link, None, &state);
            }
        });
    });
}

// ---------------------------------------------------------------- start

macro_rules! on {
    ($win:ident, $st:ident, $phone:ident, $set:ident, || $body:block) => {
        on!($win, $st, $phone, $set, | | $body)
    };
    ($win:ident, $st:ident, $phone:ident, $set:ident, |$($arg:pat_param),*| $body:block) => {{
        let w2 = $win.as_weak();
        let $st = $st.clone();
        let $phone = $phone.clone();
        $win.$set(move |$($arg),*| {
            let Some($win) = w2.upgrade() else { return };
            let _ = (&$win, &$st, &$phone);
            $body
        });
    }};
}

thread_local! {
    /// What the app does as it's left (false) and comes back (true): App lock's clock, notifications cleared.
    static LIFE: Life = const { RefCell::new(None) };
}

/// Android's Stop (false) and Start (true), from the app's start-up (android.rs).
pub(crate) fn lifecycle(back: bool) {
    LIFE.with(|l| {
        if let Some(f) = l.borrow().as_ref() {
            f(back);
        }
    });
}

/// Where the app was asked to open: `list:<name>`, `todo:<id>`, `new_todo`, `shopping`, `today`,
/// `widget_setup:<id>`.
fn open_at(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, place: &str) {
    if let Some(name) = place.strip_prefix("list:") {
        open_list(win, st, phone, name);
    } else if let Some(id) = place.strip_prefix("todo:") {
        let item = st.t().store.item(id).cloned();
        if let Some(i) = item {
            open_form(win, st, phone, Some(i), None, false);
        }
    } else if place == todo_logic::widgets::NEW_TODO {
        open_form(win, st, phone, None, None, true);
    } else if place == todo_logic::widgets::SHOPPING {
        let has = st.t().store.lists().iter().any(TodoList::is_shopping);
        if has {
            st.tabs.show("shopping", true);
            st.tabs.go("shopping");
            show_frame(win, st, phone);
        } else {
            st.tabs.go("lists");
            show_frame(win, st, phone);
            open_ld(win, st, None, true);
        }
    } else if place == "today" {
        st.tabs.go("today");
        show_frame(win, st, phone);
    } else if place == SETTINGS_PLACE {
        // Android's app-settings button
        st.nav = Nav::default();
        show_settings(win, st, phone);
        win.set_screen(1);
    } else if let Some(widget) = plenty_shell::widget::setting_up(place) {
        let lists: Vec<(String, String)> = st
            .t()
            .store
            .lists()
            .into_iter()
            .map(|l| (l.name.clone(), l.name))
            .collect();
        if lists.is_empty() {
            say(win, Some(w("td_no_lists_title")));
        } else {
            let now = lists.first().map(|(v, _)| v.clone()).unwrap_or_default();
            choose(
                win,
                st,
                &format!("widget:{widget}"),
                &w("ta_widget_pick"),
                lists,
                &now,
            );
        }
    }
}

/// Where Android's app-settings button opens the app (the shell's `SETTINGS_ACTION`, through 0.20.4's
/// `activities.SettingsEntry` alias).
pub const SETTINGS_PLACE: &str = "settings";

/// Runs the app in `win`. `files`: the app's files folder (None on a computer); `opened_at`: where it was opened.
pub fn run(
    win: &TodoWindow,
    files: Option<PathBuf>,
    phone: Rc<dyn AppPhone>,
    opened_at: Option<String>,
) {
    let k = kept::kept(files.as_deref(), phone.now());
    // reminders planned before first open finishes, so an update from 0.20.4 keeps reminding
    {
        let mut t = kept::lock(&k);
        t.tidy_bin(phone.now());
        todo_logic::remind::replan(phone.as_ref(), &t);
        todo_logic::connect::clear_change_notes(phone.as_ref(), &t);
        if t.full {
            t.save();
        }
    }
    todo_logic::widgets::shortcuts(phone.as_ref());
    let (first, start_tab) = {
        let t = kept::lock(&k);
        let tab = todo::shopping::open_tab(Some(&t.settings.text("tab")), &t.store, &t.settings);
        (!t.welcomed(), tab.key().to_string())
    };
    let st = Rc::new(RefCell::new(Ui {
        k: k.clone(),
        nav: Nav::default(),
        tabs: Tabs::new(&TAB_IDS, &start_tab),
        today_q: String::new(),
        lists_q: String::new(),
        chip: 0,
        selection: Selection::new(),
        width: 411.0,
        shown: vec![],
        open_list: None,
        show_done: false,
        undo: vec![],
        form: None,
        ld: None,
        sheet: None,
        choosing: None,
        confirming: None,
        held: None,
        country: phone.country(),
        ss_back: 0,
        ptime: plenty_ui::pick::Time::new(9, 0),
        pdate: plenty_ui::pick::Date::new(2026, 12, 14),
        time_for: String::new(),
        join_link: None,
        picking: None,
        pass_for: String::new(),
        locked_file: None,
        sync_now: SyncNow::Idle,
        welcome: None,
        people: phone.client().map(|c| c.people()).unwrap_or_default(),
        first_day: std::cell::Cell::new(None),
    }));
    let _ = st.borrow().region(phone.as_ref());
    {
        let s = st.borrow();
        apply_look(win, &s);
        let joined = phone.client().is_some_and(|c| c.is_joined());
        if joined {
            phone.every(act::SYNC_JOB, s.t().own.sync_minutes);
            phone.run_job(act::SYNC_JOB, true);
        }
    }
    words(win);
    phone.watch_screenshots();
    if st.borrow().t().shared.hide_screens {
        phone.secure_screen(true);
    }
    // first open (one screen), or Use Plenty Connect? when another Plenty app here is joined
    let fo = plenty_ui::first_open::one_screen_join(&w("app_name"), &w("ta_promise"));
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
    if first {
        let here = phone
            .joined_here()
            .filter(|_| !phone.client().is_some_and(|c| c.is_joined()));
        if let Some((pkg, status)) = here {
            // the other app by its name on the phone ("Plenty Connect"), and what To Do syncs: its three kinds
            let jh = plenty_ui::first_open::JoinedHere {
                app: phone
                    .app_label(&pkg)
                    .unwrap_or_else(|| "Plenty Connect".into()),
                house: status.house.clone().unwrap_or_default(),
                person: status.person.clone(),
            };
            let syncs: Vec<String> = todo::sync::SendKind::ALL
                .iter()
                .map(|k| k.words())
                .collect();
            let uc = plenty_ui::first_open::use_connect(&jh, &w("app_home_name"), &syncs);
            win.set_fo_title(uc.title.into());
            win.set_fo_body(uc.body.into());
            win.set_fo_tagline(uc.tagline.into());
            win.set_fo_main(uc.main.into());
            win.set_fo_second(uc.second.into());
            win.set_fo_card_title(uc.card_title.into());
            win.set_fo_card_lines(strings(uc.card_lines));
            st.borrow_mut().welcome = Some((pkg, status));
            win.set_screen(8);
        } else {
            win.set_screen(2);
        }
    } else {
        win.set_screen(0);
        show_frame(win, &mut st.borrow_mut(), phone.as_ref());
    }
    wire(win, &st, &phone);
    othersync::set_screen(win, &st, &phone);
    othersync::schedule(phone.as_ref(), st.borrow().t().own.sync_minutes);
    if !first {
        if let Some(place) = opened_at.as_deref() {
            open_at(win, &mut st.borrow_mut(), phone.as_ref(), place);
        }
    }
    // App lock at the start
    let lock = st.borrow().t().lock.clone();
    if lock.locks(now_ms()) {
        open_lock(win, plenty_ui::lock::Purpose::Open, &lock);
    }
}

fn words(win: &TodoWindow) {
    win.set_w_settings(w("settings").into());
    win.set_w_more(w("ta_more").into());
    win.set_w_sort(w("td_sort").into());
    win.set_w_back(w("ta_back").into());
    win.set_w_today(w("td_today").into());
    win.set_w_search_todos(w("td_search").into());
    win.set_w_new_todo(w("td_new_todo").into());
    win.set_w_ha(w("td_ha_short").into());
    let (earlier, later, _) = plenty_ui::arrange::grid_words();
    win.set_w_earlier(earlier.into());
    win.set_w_later(later.into());
    win.set_w_selected(w("td_selected").into());
    win.set_arrange_hint(w("ta_arrange_hint").into());
    win.set_w_colour(w("td_colour").into());
    win.set_w_close(w("ta_close").into());
    win.set_w_change_list(w("td_edit_list").into());
    win.set_w_add(w("td_add").into());
    win.set_w_save(w("td_save").into());
    win.set_w_notes(w("td_notes").into());
    win.set_w_when(w("td_when").into());
    win.set_w_throw_title(w("td_discard").into());
    win.set_w_throw(w("td_discard_yes").into());
    win.set_w_keep_editing(w("td_keep_editing").into());
    win.set_w_colour_label(w("td_colour").into());
    win.set_w_shopping_list(w("td_is_shopping").into());
    win.set_w_where_kept(w("ta_where_kept").into());
    win.set_w_ha_list(w("td_ha_list").into());
    win.set_w_ok(w("ta_ok").into());
    win.set_w_use(w("ta_use").into());
    win.set_lk_title(w("td_pick_look").into());
    win.set_lk_line(w("td_pick_look_line").into());
    win.set_lk_button(w("td_carry_on").into());
    win.set_lk_sticky(w("td_look_sticky_name").into());
    win.set_lk_sticky_line(w("td_look_sticky_line").into());
    win.set_lk_planner(w("td_look_planner").into());
    win.set_lk_planner_line(w("td_look_planner_line").into());
    win.set_confirm_cancel(w("cancel").into());
    win.set_qr_done(w("plenty_done").into());
    win.set_ss_title(w("plenty_core_screenshots_blocked_title").into());
    win.set_ss_body(fill("plenty_core_screenshots_blocked_body", &[&w("app_name")]).into());
    win.set_ss_question(fill("plenty_core_screenshots_allow_title", &[&w("app_name")]).into());
    win.set_ss_question_body(w("plenty_core_screenshots_allow_body").into());
    win.set_ss_allow(w("plenty_core_screenshots_allow").into());
    win.set_ss_keep_off(w("plenty_core_screenshots_keep_off").into());
    win.set_late_colour(colour(0xE57368));
}

/// Shows whatever's on screen again (after a hook, a sync, coming back).
fn refresh(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone) {
    match win.get_screen() {
        0 => show_frame(win, st, phone),
        4 => show_list(win, st, phone),
        1 => show_settings(win, st, phone),
        _ => {}
    }
}

fn wire(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    wire_frame(win, st, phone);
    wire_lists(win, st, phone);
    wire_list(win, st, phone);
    wire_form(win, st, phone);
    wire_dialogs(win, st, phone);
    wire_settings(win, st, phone);
    wire_start(win, st, phone);
    // a hook (a reminder's Mark done, a widget's tick, a sync) changed something: show it
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        kept::on_hooked(Box::new(move || {
            let Some(win) = w2.upgrade() else { return };
            let Ok(mut s) = st2.try_borrow_mut() else {
                return;
            };
            if s.sync_now == SyncNow::Syncing {
                let problem = s.t().own.last_problem.clone();
                s.sync_now = match problem {
                    Some(p) => SyncNow::Failed(p),
                    None => SyncNow::Synced,
                };
                if let Some(c) = phone2.client() {
                    s.people = c.people();
                }
            }
            refresh(&win, &mut s, phone2.as_ref());
        }));
    }
}

fn wire_frame(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_tab_chosen, |i| {
        let mut s = st.borrow_mut();
        s.tabs.choose(i);
        s.chip = 0;
        s.selection.clear();
        {
            let mut t = s.t();
            let key = s.tabs.current().to_string();
            let _ = t.settings.set("tab", &serde_json::Value::String(key));
            t.save_app();
        }
        show_frame(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_tick, || {
        if let Ok(mut s) = st.try_borrow_mut() {
            if win.get_menu() == 0 && win.get_dialog() == 0 {
                refresh(&win, &mut s, phone.as_ref());
            }
        }
    });
    on!(win, st, phone, on_today_searched, |q| {
        let mut s = st.borrow_mut();
        s.today_q = q.to_string();
        show_today(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_new_todo, || {
        let mut s = st.borrow_mut();
        s.open_list = None;
        open_form(&win, &mut s, phone.as_ref(), None, None, true);
    });
    on!(win, st, phone, on_row_ticked, |id| {
        let mut s = st.borrow_mut();
        let done = s.t().store.item(&id).map(|i| !i.done);
        if let Some(done) = done {
            let r = {
                let mut t = s.t();
                act::tick(phone.as_ref(), &mut t, &id, done)
            };
            match r {
                Ok(said) => say(&win, said),
                Err(e) => say(&win, Some(e)),
            }
        }
        refresh(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_row_opened, |id| {
        let mut s = st.borrow_mut();
        let item = s.t().store.item(&id).cloned();
        let Some(item) = item else { return };
        if !act::can_change_list(&s.t(), &item.list) {
            say(&win, Some(w("td_view_only_info")));
            return;
        }
        open_form(&win, &mut s, phone.as_ref(), Some(item), None, false);
    });
    on!(win, st, phone, on_row_held, |id| {
        let mut s = st.borrow_mut();
        let item = s.t().store.item(&id).cloned();
        let Some(item) = item else { return };
        let can = act::can_change_list(&s.t(), &item.list);
        s.held = Some(id.to_string());
        let mut items = vec![(w("td_share_todo"), false, false)];
        if can {
            items.insert(0, (w("td_move"), false, false));
            if s.open_list
                .as_deref()
                .is_some_and(|l| Smart::of(l).is_none())
                && !item.done
            {
                items.push((w("td_move_earlier"), false, false));
                items.push((w("td_move_later"), false, false));
            }
            items.push((w("ta_delete"), false, true));
        }
        menu(&win, &items, 6);
    });
    on!(win, st, phone, on_open_settings, || {
        let mut s = st.borrow_mut();
        s.nav = Nav::default();
        show_settings(&win, &s, phone.as_ref());
        win.set_screen(1);
    });
    on!(win, st, phone, on_undo, || {
        let mut s = st.borrow_mut();
        let ids = std::mem::take(&mut s.undo);
        {
            let mut t = s.t();
            act::undo(phone.as_ref(), &mut t, &ids);
        }
        refresh(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_synced, || {
        let mut s = st.borrow_mut();
        if let Some(c) = phone.client() {
            s.people = c.people();
            if c.is_joined() {
                let m = s.t().own.sync_minutes;
                phone.every(act::SYNC_JOB, m);
            }
        }
        s.sync_now = SyncNow::Syncing;
        phone.run_job(act::SYNC_JOB, true);
    });
}

fn wire_lists(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_lists_searched, |q| {
        let mut s = st.borrow_mut();
        s.lists_q = q.to_string();
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_chip_chosen, |i| {
        let mut s = st.borrow_mut();
        s.chip = usize::try_from(i).unwrap_or(0);
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_width_changed, |px| {
        if let Ok(mut s) = st.try_borrow_mut() {
            if (s.width - px).abs() > 1.0 {
                s.width = px;
                if tab_kind(&s) != 0 && win.get_screen() == 0 {
                    show_lists(&win, &mut s, phone.as_ref());
                }
            }
        }
    });
    on!(win, st, phone, on_new_list, || {
        let mut s = st.borrow_mut();
        let shopping = shopping_tab(&s);
        open_ld(&win, &mut s, None, shopping);
    });
    on!(win, st, phone, on_sort_tapped, || {
        let s = st.borrow();
        let sort = ListSort::parse(&s.t().settings.text("list_sort"));
        let items: Vec<(String, bool, bool)> = sort
            .menu()
            .into_iter()
            .map(|(w, on, _)| (w, on, false))
            .collect();
        menu(&win, &items, 1);
    });
    on!(win, st, phone, on_more_tapped, || {
        let s = st.borrow();
        let grid = s.t().settings.bool("grid");
        menu(
            &win,
            &[
                (
                    w(if grid {
                        "ta_show_one_column"
                    } else {
                        "ta_show_grid"
                    }),
                    false,
                    false,
                ),
                (w("ta_arrange"), false, false),
            ],
            2,
        );
    });
    on!(win, st, phone, on_card_opened, |i| {
        let mut s = st.borrow_mut();
        let name = usize::try_from(i)
            .ok()
            .and_then(|i| s.shown.get(i).cloned());
        if let Some(n) = name {
            open_list(&win, &mut s, phone.as_ref(), &n);
        }
    });
    on!(win, st, phone, on_card_held, |i| {
        let mut s = st.borrow_mut();
        if let Some(n) = usize::try_from(i)
            .ok()
            .and_then(|i| s.shown.get(i).cloned())
        {
            s.selection.add(&n);
            win.set_announce(SharedString::new());
        }
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_toggled, |i| {
        let mut s = st.borrow_mut();
        if let Some(n) = usize::try_from(i)
            .ok()
            .and_then(|i| s.shown.get(i).cloned())
        {
            s.selection.toggle(&n);
        }
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_pin, |i| {
        let mut s = st.borrow_mut();
        if let Some(n) = usize::try_from(i)
            .ok()
            .and_then(|i| s.shown.get(i).cloned())
        {
            let mut t = s.t();
            act::pin(phone.as_ref(), &mut t, &[n]);
        }
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_card_moved, |a, b| {
        let mut s = st.borrow_mut();
        let (a, b) = (
            usize::try_from(a).unwrap_or(0),
            usize::try_from(b).unwrap_or(0),
        );
        let groups: Vec<i32> = {
            let t = s.t();
            s.shown
                .iter()
                .map(|n| i32::from(!t.store.list(n).is_some_and(|l| l.pinned)))
                .collect()
        };
        if !plenty_ui::arrange::allowed(&groups, a, b) {
            return;
        }
        let mut shown = s.shown.clone();
        if !plenty_ui::arrange::move_item(&mut shown, a, b) {
            return;
        }
        let order = {
            let t = s.t();
            let all: Vec<String> = t.store.lists().into_iter().map(|l| l.name).collect();
            let mut next = shown.iter();
            all.iter()
                .map(|n| {
                    if s.shown.contains(n) {
                        next.next().cloned().unwrap_or_else(|| n.clone())
                    } else {
                        n.clone()
                    }
                })
                .collect::<Vec<String>>()
        };
        {
            let mut t = s.t();
            act::order_lists(phone.as_ref(), &mut t, &order);
        }
        win.set_announce(plenty_ui::arrange::moved_words(b, shown.len()).into());
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_drag_refused, || {
        let mut s = st.borrow_mut();
        confirm(
            &win,
            &mut s,
            "switch_custom",
            &w("td_switch_to_custom"),
            "",
            &w("td_switch_yes"),
            &w("cancel"),
            false,
        );
    });
    on!(win, st, phone, on_select_close, || {
        let mut s = st.borrow_mut();
        s.selection.clear();
        win.set_announce(SharedString::new());
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_pin, || {
        let mut s = st.borrow_mut();
        let names = s.selection.ids().to_vec();
        {
            let mut t = s.t();
            act::pin(phone.as_ref(), &mut t, &names);
        }
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_archive, || {
        let mut s = st.borrow_mut();
        let names = s.selection.ids().to_vec();
        let said = {
            let mut t = s.t();
            act::archive(phone.as_ref(), &mut t, &names)
        };
        s.selection.clear();
        say(&win, Some(said));
        show_lists(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_select_colour, || {
        let mut s = st.borrow_mut();
        let options: Vec<(String, String)> = colour_values()
            .into_iter()
            .map(|(v, n)| (v.to_string(), n))
            .collect();
        choose(&win, &mut s, "colour", &w("td_colour"), options, "0");
    });
    on!(win, st, phone, on_select_more, || {
        let s = st.borrow();
        let sel = selection_view(&s);
        let mut items = vec![(w("ta_select_all"), false, false)];
        if sel.delete {
            items.push((w("ta_delete"), false, true));
        }
        menu(&win, &items, 3);
        if let Some(line) = sel.delete_line {
            win.set_announce(line.into());
        }
    });
}

fn wire_list(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_list_back, || {
        let mut s = st.borrow_mut();
        s.open_list = None;
        win.set_screen(0);
        show_frame(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_list_edit, || {
        let mut s = st.borrow_mut();
        let l = s.open_list.clone().and_then(|n| s.t().store.list(&n));
        if let Some(l) = l {
            open_ld(&win, &mut s, Some(l), false);
        }
    });
    on!(win, st, phone, on_list_more, || {
        let s = st.borrow();
        let Some(name) = s.open_list.clone() else {
            return;
        };
        let t = s.t();
        let list = t.store.list(&name);
        let m = views::list_menu(list.as_ref(), Smart::of(&name).is_some(), &act::me(&t));
        let mut items = vec![
            (w("ta_send_once"), false, false),
            (w("td_share"), false, false),
        ];
        if m.change_list
            && todo::access::can_share(list.as_ref(), &act::me(&t))
            && list.as_ref().is_some_and(|l| l.ha_list.is_none())
        {
            items.push((w("ta_share"), false, false));
        }
        if let Some(a) = m.archive {
            items.push((a, false, false));
        }
        if m.clear_done {
            items.push((w("td_clear_done"), false, false));
        }
        if m.delete {
            items.push((w("td_delete_list"), false, true));
        }
        drop(t);
        menu(&win, &items, 4);
    });
    on!(win, st, phone, on_added, |text| {
        let mut s = st.borrow_mut();
        let Some(list) = s.open_list.clone() else {
            return;
        };
        if text.trim().is_empty() {
            open_form(&win, &mut s, phone.as_ref(), None, Some(list), false);
            return;
        }
        {
            let mut t = s.t();
            act::add_lines(phone.as_ref(), &mut t, &list, &text);
        }
        win.set_add_text(SharedString::new());
        show_list(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_fold_tapped, || {
        let mut s = st.borrow_mut();
        s.show_done = !s.show_done;
        show_list(&win, &mut s, phone.as_ref());
    });
}

fn wire_form(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_form_back, || {
        let mut s = st.borrow_mut();
        form_from_screen(&win, &mut s);
        let asks = s.form.as_ref().is_some_and(|f| {
            f.form
                .asks_on_leaving(f.item.as_ref(), &f.start, &tz(phone.as_ref()))
        });
        if asks {
            win.set_fm_asking(true);
        } else {
            close_form(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_form_thrown, || {
        let mut s = st.borrow_mut();
        close_form(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_form_save, || {
        let mut s = st.borrow_mut();
        save_form(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_form_menu, || {
        menu(
            &win,
            &[
                (w("td_move"), false, false),
                (w("td_share_todo"), false, false),
                (w("ta_delete"), false, true),
            ],
            5,
        );
    });
    on!(win, st, phone, on_form_chip, |i| {
        let mut s = st.borrow_mut();
        form_from_screen(&win, &mut s);
        let zone = tz(phone.as_ref());
        let Some(f) = s.form.as_mut() else { return };
        let (chips, _) = todo::due::when_chips(phone.now(), &zone, f.form.day);
        match chips.get(usize::try_from(i).unwrap_or(0)) {
            Some(todo::due::WhenChip::NoDate) => f.form.clear_day(),
            Some(todo::due::WhenChip::PickADate(_)) => {
                let d = f
                    .form
                    .day
                    .unwrap_or_else(|| todo::due::date_of(phone.now(), &zone));
                s.pdate = plenty_ui::pick::Date::new(
                    i32::from(d.year()),
                    d.month() as u32,
                    d.day() as u32,
                );
                show_date(&win, &s);
                win.set_dp_title(w("td_pick_date").into());
                win.set_dialog(21);
                return;
            }
            Some(c) => f.form.day = c.day(),
            None => {}
        }
        show_form(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_form_row, |id| {
        let mut s = st.borrow_mut();
        form_from_screen(&win, &mut s);
        let style = s.style(phone.as_ref());
        let day_at = s.t().settings.day_reminder_at();
        let Some(f) = s.form.as_ref() else { return };
        let form = f.form.clone();
        match id.as_str() {
            "time" => {
                let m = form.minutes.unwrap_or(9 * 60);
                s.ptime = plenty_ui::pick::Time::new((m / 60) as u32, (m % 60) as u32);
                s.time_for = "form".into();
                win.set_tp_title(w("td_pick_time").into());
                win.set_tp_other(w("td_all_day").into());
                show_time(&win, &s, phone.as_ref());
                win.set_dialog(20);
            }
            "repeat" => {
                let mut options = vec![(String::new(), w("td_repeat_none"))];
                options.extend(
                    todo::repeat::Repeat::ALL
                        .iter()
                        .map(|r| (r.key().to_string(), r.words())),
                );
                let now = form.repeat.clone().unwrap_or_default();
                choose(&win, &mut s, "repeat", &w("td_repeat"), options, &now);
            }
            "remind" => {
                let has_time = form.minutes.is_some();
                let options: Vec<(String, String)> = todo::remind::choices(has_time, day_at, style)
                    .into_iter()
                    .map(|(v, n)| (v.to_string(), n))
                    .collect();
                let now =
                    todo::remind::chosen(form.remind, form.remind_before, has_time).to_string();
                choose(&win, &mut s, "remind", &w("ts_remind"), options, &now);
            }
            "list" => {
                let lists: Vec<(String, String)> = {
                    let t = s.t();
                    views::lists_for_editor(&t.store, &form.list, &act::me(&t))
                        .into_iter()
                        .map(|n| (n.clone(), n))
                        .collect()
                };
                choose(&win, &mut s, "form_list", &w("td_list"), lists, &form.list);
            }
            _ => {}
        }
    });
}

fn show_time(win: &TodoWindow, st: &Ui, phone: &dyn AppPhone) {
    // the phone's (or Format's) 12 or 24-hour clock, as the rest of the app
    let h24 = st.style(phone).h24;
    let shown = st.ptime.shown(h24);
    win.set_tp_hour(shown.hour.into());
    win.set_tp_minute(shown.minute.into());
    win.set_tp_h24(h24);
    win.set_tp_pm(shown.pm);
    win.set_tp_words(shown.words.into());
}

fn show_date(win: &TodoWindow, st: &Ui) {
    let shown = st.pdate.shown();
    win.set_dp_day(shown.day.into());
    win.set_dp_month(shown.month.into());
    win.set_dp_year(shown.year.into());
    win.set_dp_words(shown.words.into());
}

/// A menu's item picked (the menu that was opened: PlentyMenu says it closed before which item).
fn menu_picked(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, which: i32, i: usize) {
    match which {
        1 => {
            let sort = ListSort::parse(&st.t().settings.text("list_sort"));
            if let Some((_, _, next)) = sort.menu().get(i) {
                let mut t = st.t();
                let _ = t
                    .settings
                    .set("list_sort", &serde_json::Value::String(next.key().into()));
                t.save_app();
            }
            show_lists(win, st, phone);
        }
        2 => {
            if i == 0 {
                let mut t = st.t();
                let grid = t.settings.bool("grid");
                let _ = t.settings.set("grid", &serde_json::Value::Bool(!grid));
                t.save_app();
            } else if let Some(first) = st.shown.first().cloned() {
                st.selection.add(&first);
                win.set_announce(w("ta_arrange_hint").into());
            }
            show_lists(win, st, phone);
        }
        3 => {
            if i == 0 {
                let ids: Vec<String> = st.shown.clone();
                st.selection.all(ids.iter().map(String::as_str));
            } else {
                let names = st.selection.ids().to_vec();
                let r = {
                    let mut t = st.t();
                    let r = act::delete_lists(phone, &mut t, &names);
                    let first = !t.own.bin_explained;
                    t.own.bin_explained = true;
                    t.save_app();
                    r.map(|x| (x, first))
                };
                if let Some(((said, ids), first)) = r {
                    st.selection.clear();
                    st.undo = ids;
                    let said = if first {
                        format!("{said}. {}", w("ta_bin_once"))
                    } else {
                        said
                    };
                    win.set_message(said.into());
                    win.set_can_undo(!st.undo.is_empty());
                }
            }
            show_lists(win, st, phone);
        }
        4 => list_menu_picked(win, st, phone, i),
        5 => {
            let Some(id) = st
                .form
                .as_ref()
                .and_then(|f| f.item.as_ref())
                .map(|i| i.id.clone())
            else {
                return;
            };
            todo_menu(
                win,
                st,
                phone,
                &id,
                [0, 1, 4].get(i).copied().unwrap_or(9),
                true,
            );
        }
        6 => {
            let Some(id) = st.held.clone() else { return };
            let can = st
                .t()
                .store
                .item(&id)
                .is_some_and(|it| act::can_change_list(&st.t(), &it.list));
            let in_list = st
                .open_list
                .as_deref()
                .is_some_and(|l| Smart::of(l).is_none())
                && st.t().store.item(&id).is_some_and(|it| !it.done);
            let order: Vec<usize> = match (can, in_list) {
                (false, _) => vec![1],
                (true, false) => vec![0, 1, 4],
                (true, true) => vec![0, 1, 2, 3, 4],
            };
            todo_menu(
                win,
                st,
                phone,
                &id,
                order.get(i).copied().unwrap_or(9),
                false,
            );
        }
        _ => {}
    }
}

/// A to-do's menu: 0 Move to list, 1 Share this to-do, 2 Move earlier, 3 Move later, 4 Delete.
fn todo_menu(
    win: &TodoWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    what: usize,
    in_form: bool,
) {
    match what {
        0 => {
            let (lists, now) = {
                let t = st.t();
                let current = t.store.item(id).map(|i| i.list.clone()).unwrap_or_default();
                (
                    views::lists_for_editor(&t.store, &current, &act::me(&t))
                        .into_iter()
                        .map(|n| (n.clone(), n))
                        .collect::<Vec<_>>(),
                    current,
                )
            };
            st.held = Some(id.to_string());
            choose(
                win,
                st,
                if in_form { "form_list" } else { "move" },
                &w("td_move"),
                lists,
                &now,
            );
        }
        1 => {
            let text = {
                let t = st.t();
                t.store
                    .item(id)
                    .map(|i| todo::text::todo_as_text(i, phone.now(), &tz(phone), st.style(phone)))
            };
            if let Some(text) = text {
                phone.share_text(&w("td_share_todo"), &text);
            }
        }
        2 | 3 => {
            let Some(list) = st.open_list.clone() else {
                return;
            };
            let mut ids: Vec<String> = st
                .t()
                .store
                .items(Some(&list))
                .into_iter()
                .filter(|i| !i.done)
                .map(|i| i.id)
                .collect();
            if let Some(at) = ids.iter().position(|x| x == id) {
                let to = if what == 2 {
                    at.saturating_sub(1)
                } else {
                    (at + 1).min(ids.len().saturating_sub(1))
                };
                plenty_ui::arrange::move_item(&mut ids, at, to);
                let mut t = st.t();
                act::order_items(phone, &mut t, &ids);
            }
            show_list(win, st, phone);
        }
        4 => {
            let bin = {
                let mut t = st.t();
                act::delete_item(phone, &mut t, id)
            };
            st.undo = bin.into_iter().collect();
            win.set_message(w("ta_bin_moved").into());
            win.set_can_undo(!st.undo.is_empty());
            if in_form {
                close_form(win, st, phone);
            } else {
                refresh(win, st, phone);
            }
        }
        _ => {}
    }
}

fn list_menu_picked(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    let Some(name) = st.open_list.clone() else {
        return;
    };
    let (list, m, share) = {
        let t = st.t();
        let list = t.store.list(&name);
        let me = act::me(&t);
        let m = views::list_menu(list.as_ref(), Smart::of(&name).is_some(), &me);
        let share = m.change_list
            && todo::access::can_share(list.as_ref(), &me)
            && list.as_ref().is_some_and(|l| l.ha_list.is_none());
        (list, m, share)
    };
    let mut items: Vec<&str> = vec!["send_once", "share_text"];
    if share {
        items.push("share");
    }
    if m.archive.is_some() {
        items.push("archive");
    }
    if m.clear_done {
        items.push("clear_done");
    }
    if m.delete {
        items.push("delete");
    }
    let title = list
        .as_ref()
        .map(|l| l.name.clone())
        .or_else(|| Smart::of(&name).map(Smart::title))
        .unwrap_or_default();
    let text = {
        let t = st.t();
        let zone = tz(phone);
        let items = match Smart::of(&name) {
            Some(s) => s.items(&t.store, phone.now(), &zone),
            None => t.store.items(Some(&name)),
        };
        todo::text::as_text(&title, &items, phone.now(), &zone, st.style(phone))
    };
    match items.get(i).copied() {
        Some("send_once") => send_once(win, phone, &title, &text),
        Some("share_text") => phone.share_text(&title, &text),
        Some("share") => {
            if let Some(l) = list {
                open_ld(win, st, Some(l), false);
                open_sheet(win, st, phone);
            }
        }
        Some("archive") => {
            let said = {
                let mut t = st.t();
                act::archive_one(phone, &mut t, &name)
            };
            say(win, Some(said));
            show_list(win, st, phone);
        }
        Some("clear_done") => {
            let bin = {
                let mut t = st.t();
                act::clear_done(phone, &mut t, &name)
            };
            st.undo = bin.into_iter().collect();
            if !st.undo.is_empty() {
                win.set_message(w("ta_bin_moved").into());
                win.set_can_undo(true);
            }
            show_list(win, st, phone);
        }
        Some("delete") => {
            confirm(
                win,
                st,
                "delete_list",
                &w("td_delete_list"),
                &fill("td_delete_list_confirm", &[&name]),
                &w("ta_delete"),
                &w("cancel"),
                true,
            );
        }
        _ => {}
    }
}

/// Send once: the list as text in a QR code; too big, over the Wi-Fi; else Android's share sheet.
fn send_once(win: &TodoWindow, phone: &dyn AppPhone, title: &str, text: &str) {
    let nearby = phone.nearby();
    let body = text.to_string();
    let t2 = title.to_string();
    let plan = plenty_ui::send_once::plan(title, text, move || {
        let (host, package) = nearby?;
        let (offer, sender) =
            plenty_backup::lan::send(&host, &package, &t2, body.into_bytes()).ok()?;
        std::thread::spawn(move || {
            let _ = sender.join();
        });
        Some(offer.link())
    });
    win.set_so_title(plan.title.into());
    win.set_so_has_code(plan.qr.is_some());
    if let Some((wd, ht, px)) = plan.qr.as_deref().and_then(|q| plenty_ui::qr::rgba(q, 6)) {
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, wd, ht);
        win.set_so_code(slint::Image::from_rgba8(buf));
    }
    win.set_so_code_label(plan.qr_label.into());
    win.set_so_line(plan.line.into());
    win.set_so_another(plan.another_way.into());
    win.set_so_done(plan.done.into());
    win.set_dialog(13);
}

fn wire_dialogs(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_dialog_back, || {
        let d = win.get_dialog();
        if d == 13 {
            othersync::code_closed();
        }
        if d == 5 {
            let was = st.borrow_mut().confirming.take();
            othersync::cancelled(was.as_deref());
        }
        if d == 12 {
            win.set_dialog(11);
        } else if d == 1 {
            win.set_dialog(0);
            st.borrow_mut().choosing = None;
        } else {
            win.set_dialog(0);
        }
    });
    on!(win, st, phone, on_menu_picked, |i| {
        let which = win.get_menu_was();
        win.set_menu(0);
        let mut s = st.borrow_mut();
        menu_picked(
            &win,
            &mut s,
            phone.as_ref(),
            which,
            usize::try_from(i).unwrap_or(99),
        );
    });
    on!(win, st, phone, on_chose, |i| {
        let mut s = st.borrow_mut();
        if let Some((what, values)) = s.choosing.take() {
            let Some(v) = usize::try_from(i).ok().and_then(|i| values.get(i)).cloned() else {
                return;
            };
            chose_own(&win, &mut s, phone.as_ref(), &what, &v);
            return;
        }
        let picked = s.nav.chose(usize::try_from(i).ok());
        if let Some((key, v)) = picked {
            set_value(&win, &mut s, phone.as_ref(), &key, &v, None);
            show_settings(&win, &s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_confirmed, || {
        let mut s = st.borrow_mut();
        let what = s.confirming.take().unwrap_or_default();
        confirmed(&win, &mut s, phone.as_ref(), &what);
    });
    on!(win, st, phone, on_confirm_cancelled, || {
        let was = st.borrow_mut().confirming.take();
        othersync::cancelled(was.as_deref());
    });
    on!(win, st, phone, on_text_done, |text| {
        let mut s = st.borrow_mut();
        win.set_dialog(0);
        start_join(&win, &mut s, phone.as_ref(), &text);
    });
    on!(win, st, phone, on_tp_stepped, |p, by| {
        let mut s = st.borrow_mut();
        s.ptime.step(p, by);
        show_time(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_half, |pm| {
        let mut s = st.borrow_mut();
        s.ptime.set_pm(pm);
        show_time(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_use, || {
        let mut s = st.borrow_mut();
        let m = i64::from(s.ptime.hour) * 60 + i64::from(s.ptime.minute);
        if s.time_for == "day_reminder" {
            {
                let mut t = s.t();
                let _ = t.settings.set("day_reminder_at", &serde_json::json!(m));
                t.save_app();
                todo_logic::remind::replan(phone.as_ref(), &t);
            }
            show_settings(&win, &s, phone.as_ref());
            return;
        }
        let zone = tz(phone.as_ref());
        if let Some(f) = s.form.as_mut() {
            if f.form.day.is_none() {
                f.form.day = Some(todo::due::date_of(phone.now(), &zone));
            }
            f.form.minutes = Some(m);
        }
        show_form(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_other_pressed, || {
        let mut s = st.borrow_mut();
        if let Some(f) = s.form.as_mut() {
            f.form.minutes = None;
        }
        show_form(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_dp_stepped, |p, by| {
        let mut s = st.borrow_mut();
        s.pdate.step(p, by);
        show_date(&win, &s);
    });
    on!(win, st, phone, on_dp_use, || {
        let mut s = st.borrow_mut();
        let (y, m, d) = (s.pdate.year, s.pdate.month, s.pdate.day);
        if let Some(f) = s.form.as_mut() {
            f.form.day = jiff::civil::Date::new(
                i16::try_from(y).unwrap_or(2026),
                i8::try_from(m).unwrap_or(1),
                i8::try_from(d).unwrap_or(1),
            )
            .ok();
        }
        show_form(&win, &s, phone.as_ref());
    });
    // Change list
    on!(win, st, phone, on_ld_done, || {
        let mut s = st.borrow_mut();
        save_ld(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_ld_cancelled, || {
        st.borrow_mut().ld = None;
    });
    on!(win, st, phone, on_ld_where_tapped, || {
        let mut s = st.borrow_mut();
        ld_from_screen(&win, &mut s);
        open_sheet(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_ld_ha_tapped, || {
        let mut s = st.borrow_mut();
        ld_from_screen(&win, &mut s);
        let mut options = vec![(String::new(), w("td_ha_none"))];
        options.extend(
            s.t()
                .own
                .hello
                .ha_lists
                .iter()
                .map(|(e, n)| (e.clone(), n.clone())),
        );
        let now =
            s.ld.as_ref()
                .and_then(|l| l.form.ha_list.clone())
                .unwrap_or_default();
        choose(&win, &mut s, "ld_ha", &w("td_ha_list"), options, &now);
    });
    on!(win, st, phone, on_sh_place, |i| {
        let mut s = st.borrow_mut();
        if let Some(sheet) = s.sheet.as_mut() {
            if let Some(p) = sheet.place_rows().get(usize::try_from(i).unwrap_or(0)) {
                sheet.set_place(p.place);
            }
        }
        show_sheet(&win, &s);
    });
    on!(win, st, phone, on_sh_right, |row, right| {
        let mut s = st.borrow_mut();
        if let Some(sheet) = s.sheet.as_mut() {
            sheet.set_right(usize::try_from(row).unwrap_or(0), right);
        }
        show_sheet(&win, &s);
    });
    on!(win, st, phone, on_sh_done, || {
        let mut s = st.borrow_mut();
        if let Some(sheet) = s.sheet.take() {
            let (share, place) = sheet.result();
            if let Some(ld) = s.ld.as_mut() {
                ld.form.local = place == plenty_ui::share::Place::Device;
                ld.form.share = if place == plenty_ui::share::Place::Family {
                    share
                } else {
                    todo::record::PRIVATE.into()
                };
            }
        }
        show_ld(&win, &s);
        win.set_dialog(11);
    });
    on!(win, st, phone, on_so_another_way, || {
        // the pairing code's Done: the code stops working
        if othersync::code_closed() {
            win.set_dialog(0);
            return;
        }
        let s = st.borrow();
        let Some(name) = s.open_list.clone() else {
            return;
        };
        let t = s.t();
        let items = t.store.items(Some(&name));
        let text = todo::text::as_text(
            &name,
            &items,
            phone.now(),
            &tz(phone.as_ref()),
            s.style(phone.as_ref()),
        );
        drop(t);
        win.set_dialog(0);
        phone.share_text(&name, &text);
    });
    on!(win, st, phone, on_so_closed, || {
        othersync::code_closed();
    });
    on!(win, st, phone, on_pick_done, |data, settings, format| {
        let mut s = st.borrow_mut();
        win.set_dialog(0);
        match s.picking.take() {
            Some(None) => {
                let f = todo_logic::data::format_of(usize::try_from(format).unwrap_or(0));
                let out = {
                    let t = s.t();
                    todo_logic::data::export(
                        &t,
                        f,
                        data,
                        settings,
                        local_now(phone.as_ref()),
                        phone.now(),
                    )
                };
                if let Some((name, mime, bytes)) = out {
                    let w3 = win.as_weak();
                    phone.save_file(
                        &name,
                        &mime,
                        bytes,
                        Box::new(move |ok| {
                            let _ = slint::invoke_from_event_loop(move || {
                                if let (Some(win), true) = (w3.upgrade(), ok) {
                                    win.set_message(w("plenty_everything_saved").into());
                                }
                            });
                        }),
                    );
                }
            }
            Some(Some(bytes)) => bring_in(&win, &mut s, phone.as_ref(), bytes, data, settings),
            None => {}
        }
    });
    on!(win, st, phone, on_pw_done, |text| {
        let mut s = st.borrow_mut();
        let what = s.pass_for.clone();
        if what == "folder_pw" {
            if text.trim().is_empty() {
                win.set_pw_problem(w("ta_password_empty").into());
                return;
            }
            win.set_dialog(0);
            othersync::folder_password(&win, &s, phone.as_ref(), &text);
        } else if what == "backup_password" {
            if text.trim().is_empty() {
                win.set_pw_problem(w("ta_password_empty").into());
                return;
            }
            win.set_dialog(0);
            let r = phone.set_backup_password(Some(&text));
            say(&win, Some(r.map(|_| w("ta_saved")).unwrap_or_else(|e| e)));
            show_settings(&win, &s, phone.as_ref());
        } else if let Some(flags) = what.strip_prefix("unlock:") {
            let Some(bytes) = s.locked_file.clone() else {
                return;
            };
            match plenty_crypto::locked::unlock(&bytes, &text) {
                Ok(plain) => {
                    win.set_dialog(0);
                    s.locked_file = None;
                    let (data, settings) = (flags.starts_with('1'), flags.ends_with('1'));
                    bring_in(&win, &mut s, phone.as_ref(), plain, data, settings);
                }
                Err(_) => win.set_pw_problem(w("ta_password_wrong").into()),
            }
        } else if let Some(kind) = what.strip_prefix("copy:") {
            win.set_dialog(0);
            take_copy(
                &win,
                &s,
                phone.as_ref(),
                kind,
                Some(text.to_string()).filter(|p| !p.is_empty()),
            );
        }
    });
    on!(win, st, phone, on_pw_cancelled, || {
        let mut s = st.borrow_mut();
        if let Some(kind) = s.pass_for.strip_prefix("copy:").map(str::to_string) {
            take_copy(&win, &s, phone.as_ref(), &kind, None);
        }
        s.locked_file = None;
    });
    on!(win, st, phone, on_file_in, |what| {
        let _ = (&what, &st, &phone);
    });
}

/// Transfer between devices' copy: to a file, or through the share sheet; locked when a password was given.
fn take_copy(
    win: &TodoWindow,
    st: &Ui,
    phone: &dyn AppPhone,
    kind: &str,
    password: Option<String>,
) {
    let out = {
        let t = st.t();
        todo_logic::data::export(
            &t,
            todo::data::Format::Plenty,
            true,
            true,
            local_now(phone),
            phone.now(),
        )
    };
    let Some((mut name, mime, plain)) = out else {
        return;
    };
    let bytes = match password {
        Some(p) => match plenty_crypto::locked::lock(&p, &plain, plenty_crypto::locked::ROUNDS) {
            Ok(b) => {
                name.push_str(".locked");
                b
            }
            Err(_) => {
                say(win, Some(w("plenty_move_failed")));
                return;
            }
        },
        None => plain,
    };
    if kind == "move_share" {
        if let Err(e) = phone.share_file(&name, &mime, &bytes) {
            say(win, Some(e));
        }
    } else {
        let w3 = win.as_weak();
        phone.save_file(
            &name,
            &mime,
            bytes,
            Box::new(move |ok| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let (Some(win), true) = (w3.upgrade(), ok) {
                        win.set_message(w("plenty_everything_saved").into());
                    }
                });
            }),
        );
    }
}

/// A choice made for something of To Do's.
fn chose_own(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, v: &str) {
    if othersync::chose(win, st, phone, what, v) {
        return;
    }
    match what {
        "colour" => {
            let names = st.selection.ids().to_vec();
            {
                let mut t = st.t();
                act::colour(phone, &mut t, &names, v.parse().unwrap_or(0));
            }
            show_lists(win, st, phone);
        }
        "repeat" => {
            if let Some(f) = st.form.as_mut() {
                f.form.repeat = Some(v.to_string()).filter(|r| !r.is_empty());
                if f.form.repeat.is_some() && f.form.minutes.is_none() {
                    // a repeat needs a time of day to step from (0.20.4's): 9:00 am
                    f.form.minutes = Some(9 * 60);
                }
            }
            show_form(win, st, phone);
        }
        "remind" => {
            if let Some(f) = st.form.as_mut() {
                let n: i64 = v.parse().unwrap_or(-1);
                f.form.remind = n >= 0;
                if n >= 0 {
                    f.form.remind_before = n;
                }
            }
            if v != "-1" && !phone.notifications_allowed() {
                phone.ask("notifications");
            }
            show_form(win, st, phone);
        }
        "form_list" => {
            if let Some(f) = st.form.as_mut() {
                f.form.list = v.to_string();
            }
            show_form(win, st, phone);
        }
        "move" => {
            let Some(id) = st.held.take() else { return };
            let said = {
                let mut t = st.t();
                act::move_to(phone, &mut t, &id, v)
            };
            say(win, said);
            refresh(win, st, phone);
        }
        "ld_ha" => {
            if let Some(ld) = st.ld.as_mut() {
                ld.form.ha_list = Some(v.to_string()).filter(|e| !e.is_empty());
            }
            show_ld(win, st);
            win.set_dialog(11);
        }
        "ha_open" => open_list(win, st, phone, v),
        _ => {
            if let Some(widget) = what
                .strip_prefix("widget:")
                .and_then(|x| x.parse::<i32>().ok())
            {
                let mut t = st.t();
                todo_logic::widgets::set_list(&mut t, widget, v);
                drop(t);
                phone.widgets_changed();
                win.set_screen(0);
            }
        }
    }
}

fn confirmed(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) {
    if othersync::confirmed(win, st, phone, what) {
        return;
    }
    match what {
        "switch_custom" => {
            let mut t = st.t();
            let _ = t
                .settings
                .set("list_sort", &serde_json::Value::String("custom".into()));
            t.save_app();
            drop(t);
            show_lists(win, st, phone);
        }
        "delete_list" => {
            let Some(name) = st.open_list.clone() else {
                return;
            };
            let r = {
                let mut t = st.t();
                act::delete_lists(phone, &mut t, std::slice::from_ref(&name))
            };
            st.open_list = None;
            win.set_screen(0);
            if let Some((said, ids)) = r {
                st.undo = ids;
                win.set_message(said.into());
                win.set_can_undo(!st.undo.is_empty());
            }
            show_frame(win, st, phone);
        }
        "leave" | "leave_all" => {
            let Some(c) = phone.client() else { return };
            let all = what == "leave_all";
            let k = st.k.clone();
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let r = c.leave(all).map_err(|e| e.message);
                if r.is_ok() {
                    let mut t = kept::lock(&k);
                    todo_logic::connect::left(&mut t, now_ms());
                    t.save();
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = weak.upgrade() {
                        win.set_message(r.map(|_| w("ta_left")).unwrap_or_else(|e| e).into());
                        win.invoke_tick();
                    }
                });
            });
            phone.every(act::SYNC_JOB, 0);
        }
        "bin_off" => {
            let mut t = st.t();
            t.shared.use_bin = false;
            t.save_app();
            drop(t);
            show_bin(win, st, phone);
        }
        "empty_bin" => {
            let mut t = st.t();
            t.bin.clear();
            t.save_app();
            drop(t);
            show_bin(win, st, phone);
        }
        "" => {}
        other => {
            let app = st.ctx().app;
            if let Some(d) = plenty_ui::actions::action(other, &app, &phone.android()) {
                do_action(win, st, phone, d);
            }
        }
    }
}

fn do_action(win: &TodoWindow, st: &mut Ui, phone: &dyn AppPhone, d: plenty_ui::actions::Do) {
    use plenty_ui::actions::{Do, System};
    match d {
        Do::Open(url) => phone.open_link(&url),
        Do::Copy(text) => {
            phone.copy(&text);
            say(win, Some(fill("ta_copied", &[&text])));
        }
        Do::System(s) => phone.open_system(match s {
            System::Accessibility => "accessibility",
            System::Notifications => "notifications",
            System::AppDetails => "app",
        }),
        Do::Confirm {
            title,
            body,
            button,
            danger,
            then,
        } => {
            confirm(win, st, &then, &title, &body, &button, &w("cancel"), danger);
        }
        Do::ResetSettings => {
            {
                let mut t = st.t();
                // lists stay: they aren't settings
                t.shared = plenty_ui::shared::Shared::default();
                t.settings.reset_all();
                t.save_app();
                todo_logic::remind::replan(phone, &t);
            }
            apply_look(win, st);
            phone.secure_screen(st.t().shared.hide_screens);
            show_settings(win, st, phone);
        }
    }
}

fn settings_action(
    win: &TodoWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    row: Option<&Row>,
) {
    if othersync::action(win, st, phone, id) {
        return;
    }
    match id {
        "scan" | "move_scan" | "connect_scan" => {
            let w3 = win.as_weak();
            let scan_move = id == "move_scan";
            if !phone.camera_allowed() {
                phone.ask("camera");
            }
            phone.scan_code(
                &w("ta_scan_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            win.invoke_file_in(
                                format!("{}{code}", if scan_move { "move:" } else { "join:" })
                                    .into(),
                            );
                        }
                    });
                }),
            );
        }
        "paste" => {
            win.set_text_title(w("ta_paste_title").into());
            win.set_text_label(w("ta_paste_label").into());
            win.set_text_hint(SharedString::new());
            win.set_text_text(SharedString::new());
            win.set_text_problem(SharedString::new());
            win.set_dialog(22);
        }
        "connect_this" => {
            if let Some((pkg, _)) = st.welcome.clone() {
                match phone.code_from(&pkg) {
                    Ok(link) => join(win, phone, link, None, false),
                    Err(e) => say(win, Some(e)),
                }
            }
        }
        "sync_now" => {
            st.sync_now = SyncNow::Syncing;
            phone.run_job(act::SYNC_JOB, true);
        }
        "leave" => confirm(
            win,
            st,
            "leave",
            &w("plenty_connect_leave"),
            &w("ta_leave_info"),
            &w("plenty_connect_leave"),
            &w("cancel"),
            true,
        ),
        "leave_all" => confirm(
            win,
            st,
            "leave_all",
            &w("plenty_connect_leave_all"),
            &w("plenty_connect_leave_all_info"),
            &w("plenty_connect_leave_all"),
            &w("cancel"),
            true,
        ),
        "choose_export" => {
            st.picking = Some(None);
            show_pick(win, true, true, true);
        }
        "choose_import" | "td_restore" | "move_from_file" => {
            let w3 = win.as_weak();
            let tag = match id {
                "td_restore" => "restore:",
                "move_from_file" => "move:",
                _ => "import:",
            };
            phone.open_file(Box::new(move |bytes| {
                let Some(bytes) = bytes else { return };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        // handed over through a short-lived place, as the callback takes words
                        FILE_IN.with(|f| *f.borrow_mut() = Some(bytes));
                        win.invoke_file_in(tag.into());
                    }
                });
            }));
        }
        "move_save" | "move_share" => {
            st.pass_for = format!("copy:{id}");
            ask_password(
                win,
                &w("plenty_protect_title"),
                &w("plenty_protect_body"),
                &w("ta_ok"),
            );
            win.set_pw_cancel(w("plenty_protect_skip").into());
        }
        "move_nearby" => {
            let Some((host, package)) = phone.nearby() else {
                say(win, Some(w("plenty_move_no_wifi")));
                return;
            };
            let out = {
                let t = st.t();
                todo_logic::data::export(
                    &t,
                    todo::data::Format::Plenty,
                    true,
                    true,
                    local_now(phone),
                    phone.now(),
                )
            };
            let Some((_, _, bytes)) = out else { return };
            match plenty_backup::lan::send(&host, &package, &w("app_name"), bytes) {
                Ok((offer, sender)) => {
                    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&offer.link(), 6) {
                        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                            &px, wd, ht,
                        );
                        win.set_qr(slint::Image::from_rgba8(buf));
                    }
                    win.set_qr_title(w("plenty_move_nearby").into());
                    win.set_qr_label(w("plenty_move_nearby_qr").into());
                    win.set_qr_hint(fill("plenty_move_nearby_hint", &[&w("app_name")]).into());
                    win.set_dialog(9);
                    let w3 = win.as_weak();
                    std::thread::spawn(move || {
                        let sent = sender.join().unwrap_or(false);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(win) = w3.upgrade() {
                                if win.get_dialog() == 9 {
                                    win.set_dialog(0);
                                }
                                if sent {
                                    win.set_message(w("plenty_move_nearby_done").into());
                                }
                            }
                        });
                    });
                }
                Err(_) => say(win, Some(w("plenty_move_no_wifi"))),
            }
        }
        "whats_stored" => {
            let body = todo_logic::data::whats_stored(&st.t());
            confirm(
                win,
                st,
                "",
                &w("plenty_whats_stored"),
                &body,
                &w("ta_ok"),
                "",
                false,
            );
        }
        "backup_folder" => {
            let k = st.k.clone();
            let w3 = win.as_weak();
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                {
                    let mut t = kept::lock(&k);
                    let _ = t.settings.set("folder", &serde_json::Value::String(tree));
                    if t.own.backup_every == "OFF" {
                        todo_logic::data::set_every(&mut t, "DAILY");
                    }
                    t.save_app();
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        win.invoke_tick();
                    }
                });
            }));
        }
        "backup_now" => {
            let r = back_up(
                phone,
                phone.client(),
                &|t, b, n, l, keep| phone.backup_into(t, b, n, l, keep),
                &st.k,
            );
            say(
                win,
                Some(r.map(|_| w("ta_backup_made")).unwrap_or_else(|e| e)),
            );
        }
        "td_day_reminder" => {
            let m = st.t().settings.day_reminder_at();
            st.ptime = plenty_ui::pick::Time::new((m / 60) as u32, (m % 60) as u32);
            st.time_for = "day_reminder".into();
            win.set_tp_title(w("td_day_reminder").into());
            win.set_tp_other(SharedString::new());
            show_time(win, st, phone);
            win.set_dialog(20);
        }
        "td_ha_status" => {
            let joined = phone.client().is_some_and(|c| c.is_joined());
            if !joined {
                st.nav.open(ids::CONNECT);
            } else if !st.t().own.hello.ha_connected {
                let (title, body) = pages::ha_how();
                confirm(win, st, "", &title, &body, &w("ta_ok"), "", false);
            }
        }
        "td_ha_list" => {
            if let Some(name) = row.and_then(Row::shown).map(str::to_string) {
                if st.t().store.list(&name).is_some() {
                    open_list(win, st, phone, &name);
                }
            }
        }
        "td_widget_today" | "td_widget_list" => say(win, Some(w("ta_widget_how"))),
        "notifications" => {
            if phone.notifications_allowed() {
                phone.open_system("notifications");
            } else {
                phone.ask("notifications");
            }
        }
        "exact_alarms" => phone.open_system("exact_alarms"),
        "camera" => phone.ask("camera"),
        "android_permissions" => phone.open_system("app"),
        "app_lock" => {
            let lock = st.t().lock.clone();
            let purpose = if lock.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            open_lock(win, purpose, &lock);
        }
        "bin" => {
            show_bin(win, st, phone);
            win.set_screen(5);
        }
        other => {
            let app = st.ctx().app;
            if let Some(d) = plenty_ui::actions::action(other, &app, &phone.android()) {
                do_action(win, st, phone, d);
            }
        }
    }
}

thread_local! {
    static FILE_IN: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

fn wire_settings(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_settings_back, || {
        let mut s = st.borrow_mut();
        if s.nav.back() {
            show_settings(&win, &s, phone.as_ref());
        } else {
            win.set_screen(0);
            show_frame(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_settings_searched, |q| {
        let mut s = st.borrow_mut();
        s.nav.query = q.to_string();
        show_settings(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_settings_toggled, |sec, r, _on| {
        let mut s = st.borrow_mut();
        let cx = s.ctx();
        let row = {
            let sh = s.t().shared.clone();
            let s2 = &*s;
            s2.nav.row(
                &sh,
                &cx,
                &|id| own_page(s2, phone.as_ref(), id),
                sec as usize,
                r as usize,
            )
        };
        if let Some(row) = row {
            if let Tapped::Set(k, v) = s.nav.tap(&row) {
                set_value(&win, &mut s, phone.as_ref(), &k, &v, Some(&row));
            }
        }
        show_settings(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_settings_tapped, |sec, r| {
        let mut s = st.borrow_mut();
        let cx = s.ctx();
        let row = {
            let sh = s.t().shared.clone();
            let s2 = &*s;
            s2.nav.row(
                &sh,
                &cx,
                &|id| own_page(s2, phone.as_ref(), id),
                sec as usize,
                r as usize,
            )
        };
        let Some(row) = row else { return };
        match s.nav.tap(&row) {
            Tapped::Opened => {
                let privacy = s.nav.stack.last().map(String::as_str) == Some(ids::PRIVACY);
                if privacy
                    && s.t().shared.ask_about_screenshots()
                    && !phone.can_notice_screenshots()
                {
                    s.ss_back = 1;
                    win.set_screen(9);
                }
            }
            Tapped::Choose {
                title,
                options,
                chosen,
            } => {
                win.set_choice_title(title.into());
                win.set_choice_index(chosen as i32);
                win.set_choice_options(strings(options));
                win.set_dialog(1);
            }
            Tapped::Set(k, v) => set_value(&win, &mut s, phone.as_ref(), &k, &v, Some(&row)),
            Tapped::Action(id) => {
                // a paired phone, or another app's pairing: which one is its row
                if !othersync::row_action(&win, &mut s, phone.as_ref(), &id, r as usize) {
                    settings_action(&win, &mut s, phone.as_ref(), &id, Some(row.base()))
                }
            }
            Tapped::Colour => {
                if let Row::Colour {
                    title,
                    key,
                    palette,
                    chosen,
                    ..
                } = row.base().clone()
                {
                    open_colour(&win, &title, key, &palette, chosen);
                }
            }
            Tapped::Nothing => {}
        }
        if win.get_screen() == 1 {
            show_settings(&win, &s, phone.as_ref());
        }
    });
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        wire_colour(win, move |key, c| {
            if let Some(win) = w2.upgrade() {
                let mut s = st2.borrow_mut();
                set_value(
                    &win,
                    &mut s,
                    phone2.as_ref(),
                    key,
                    &Value::Int(i64::from(c)),
                    None,
                );
                show_settings(&win, &s, phone2.as_ref());
            }
        });
    }
    // the bin
    on!(win, st, phone, on_bin_restored, |i| {
        let s = st.borrow();
        let id = s
            .t()
            .bin
            .get(usize::try_from(i).unwrap_or(usize::MAX))
            .map(|b| b.id.clone());
        if let Some(id) = id {
            let mut t = s.t();
            act::undo(phone.as_ref(), &mut t, &[id]);
        }
        show_bin(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_bin_emptied, || {
        let mut s = st.borrow_mut();
        confirm(
            &win,
            &mut s,
            "empty_bin",
            &w("plenty_bin_empty"),
            &w("plenty_bin_empty_sure"),
            &w("plenty_bin_empty"),
            &w("cancel"),
            true,
        );
    });
    on!(win, st, phone, on_bin_use_toggled, |on| {
        let mut s = st.borrow_mut();
        if on {
            let mut t = s.t();
            t.shared.use_bin = true;
            t.save_app();
            drop(t);
            show_bin(&win, &s, phone.as_ref());
        } else {
            let (title, body, button, cancel) = plenty_ui::bin::turn_off();
            confirm(
                &win, &mut s, "bin_off", &title, &body, &button, &cancel, true,
            );
            win.set_bin_use(true);
        }
    });
    on!(win, st, phone, on_bin_export, || {
        let s = st.borrow();
        let text = serde_json::Value::Array(
            s.t().bin
                .iter()
                .map(|b| serde_json::json!({"id": b.id, "kind": b.kind, "title": b.title, "detail": b.detail, "at": b.at, "data": b.data}))
                .collect(),
        )
        .to_string();
        phone.save_file(
            "plenty-to-do-bin.json",
            "application/json",
            text.into_bytes(),
            Box::new(|_| {}),
        );
    });
    // a file or a code handed back from a picker
    on!(win, st, phone, on_file_in, |tag| {
        let mut s = st.borrow_mut();
        let tag = tag.to_string();
        if let Some(code) = tag.strip_prefix("join:") {
            start_join(&win, &mut s, phone.as_ref(), code);
            return;
        }
        if let Some(code) = tag.strip_prefix("move:").filter(|c| !c.is_empty()) {
            let Some(offer) = plenty_backup::lan::Offer::parse(code) else {
                say(&win, Some(w("plenty_move_not_understood")));
                return;
            };
            let w3 = win.as_weak();
            std::thread::spawn(move || {
                let mut got = Vec::new();
                let r = plenty_backup::lan::receive(&offer, &mut got);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        match r {
                            Ok(()) => {
                                FILE_IN.with(|f| *f.borrow_mut() = Some(got));
                                win.invoke_file_in("move:".into());
                            }
                            Err(e) => win.set_message(e.to_string().into()),
                        }
                    }
                });
            });
            return;
        }
        let Some(bytes) = FILE_IN.with(|f| f.borrow_mut().take()) else {
            return;
        };
        match tag.as_str() {
            "import:" => {
                let (data, settings) = todo_logic::data::holds(&bytes);
                if todo_logic::data::is_locked(&bytes) || !settings {
                    bring_in(&win, &mut s, phone.as_ref(), bytes, true, true);
                } else {
                    s.picking = Some(Some(bytes));
                    show_pick(&win, false, data, settings);
                }
            }
            "restore:" | "move:" => {
                bring_in(&win, &mut s, phone.as_ref(), bytes, true, tag == "move:");
            }
            "first:" => {
                bring_in(&win, &mut s, phone.as_ref(), bytes, true, true);
                win.set_screen(3);
            }
            _ => {}
        }
    });
}

fn wire_start(win: &TodoWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_fo_start, || {
        let s = st.borrow();
        win.set_lk_chosen(i32::from(s.t().settings.look() == Look::Planner));
        win.set_screen(3);
    });
    on!(win, st, phone, on_fo_backup, || {
        let w3 = win.as_weak();
        phone.open_file(Box::new(move |bytes| {
            let Some(bytes) = bytes else { return };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w3.upgrade() {
                    FILE_IN.with(|f| *f.borrow_mut() = Some(bytes));
                    win.invoke_file_in("first:".into());
                }
            });
        }));
    });
    on!(win, st, phone, on_fo_join, || {
        let mut s = st.borrow_mut();
        settings_action(&win, &mut s, phone.as_ref(), "scan", None);
    });
    on!(win, st, phone, on_fo_link_pressed, || {
        phone.open_link(plenty_ui::first_open::PRIVACY_URL);
    });
    on!(win, st, phone, on_uc_yes, || {
        let s = st.borrow();
        let Some((pkg, _)) = s.welcome.clone() else {
            return;
        };
        match phone.code_from(&pkg) {
            Ok(link) => {
                drop(s);
                st.borrow_mut().join_link = Some(link.clone());
                join(&win, phone.as_ref(), link, None, true);
                win.set_j_status(w("ta_joining").into());
            }
            Err(e) => {
                say(&win, Some(e));
                win.set_screen(2);
            }
        }
    });
    on!(win, st, phone, on_uc_no, || {
        let fo = plenty_ui::first_open::one_screen_join(&w("app_name"), &w("ta_promise"));
        win.set_fo_title(fo.title.into());
        win.set_fo_body(fo.body.into());
        win.set_fo_main(fo.main.into());
        win.set_fo_second(fo.second.into());
        win.set_fo_third(fo.third.into());
        win.set_fo_link(fo.link.into());
        let _ = (&st, &phone);
        win.set_screen(2);
    });
    on!(win, st, phone, on_lk_carry_on, || {
        let mut s = st.borrow_mut();
        {
            let mut t = s.t();
            let look = if win.get_lk_chosen() == 1 {
                Look::Planner
            } else {
                Look::Sticky
            };
            act::pick_look(&mut t, look);
            let _ = t.settings.set("welcomed", &serde_json::Value::Bool(true));
            t.save_app();
        }
        apply_look(&win, &s);
        win.set_screen(0);
        show_frame(&win, &mut s, phone.as_ref());
        phone.widgets_changed();
    });
    on!(win, st, phone, on_join_back, || {
        let mut s = st.borrow_mut();
        let welcomed = s.t().welcomed();
        if welcomed {
            s.nav = Nav::default();
            s.nav.open(ids::CONNECT);
            show_settings(&win, &s, phone.as_ref());
            win.set_screen(1);
        } else {
            win.set_screen(2);
        }
    });
    on!(win, st, phone, on_join_pressed, || {
        let mut s = st.borrow_mut();
        let Some(link) = s.join_link.clone() else {
            return;
        };
        if win.get_j_button() == plenty_ui::words::word("plenty_got_it") {
            let welcomed = s.t().welcomed();
            if welcomed {
                s.nav = Nav::default();
                s.nav.open(ids::CONNECT);
                show_settings(&win, &s, phone.as_ref());
                win.set_screen(1);
            } else {
                win.set_screen(3);
            }
            return;
        }
        let name = win.get_j_name().trim().to_string();
        let given = if win.get_j_locked() || name.is_empty() {
            None
        } else {
            Some(name)
        };
        show_join(&win, &link, None, &plenty_ui::join::State::Joining);
        join(&win, phone.as_ref(), link, given, false);
    });
    // App lock
    {
        let st_get = st.clone();
        let st_put = st.clone();
        let w2 = win.as_weak();
        let phone2 = phone.clone();
        let phone3 = phone.clone();
        wire_lock(
            win,
            move || st_get.borrow().t().lock.clone(),
            move |lock, outcome| {
                let s = st_put.borrow();
                {
                    let mut t = s.t();
                    t.lock = lock;
                    t.save_app();
                }
                if let Some(win) = w2.upgrade() {
                    if let Some(plenty_ui::lock::Outcome::On(said)) = outcome {
                        win.set_message(said.as_str().into());
                    }
                    if win.get_screen() == 1 {
                        show_settings(&win, &s, phone3.as_ref());
                    }
                }
            },
            move |then| phone2.ask_fingerprint(Box::new(move |a| then(a == 1))),
        );
    }
    // coming back to the app: the lock, list notifications cleared, everything shown again
    {
        let w2 = win.as_weak();
        let st_life = st.clone();
        let phone2 = phone.clone();
        LIFE.with(|l| {
            *l.borrow_mut() = Some(Box::new(move |back| {
                let Some(win) = w2.upgrade() else { return };
                let now = now_ms();
                let Ok(mut s) = st_life.try_borrow_mut() else {
                    return;
                };
                if back {
                    let lock = s.t().lock.clone();
                    if !win.get_lock_shown() && lock.locks(now) {
                        open_lock(&win, plenty_ui::lock::Purpose::Open, &lock);
                        return;
                    }
                    todo_logic::connect::clear_change_notes(phone2.as_ref(), &s.t());
                    if win.get_dialog() == 0 && win.get_menu() == 0 {
                        refresh(&win, &mut s, phone2.as_ref());
                    }
                } else if !win.get_lock_shown() {
                    let mut t = s.t();
                    t.lock.left(now);
                    t.save_app();
                }
            }));
        });
    }
    // Blocked for privacy: after a screenshot was tried, asked once
    on!(win, st, phone, on_check_screenshot, || {
        let ask = st.borrow().t().shared.ask_about_screenshots();
        if !ask || !phone.screenshot_tried() {
            return;
        }
        st.borrow_mut().ss_back = win.get_screen();
        win.set_screen(9);
    });
    for allow in [true, false] {
        let w2 = win.as_weak();
        let st = st.clone();
        let phone = phone.clone();
        let answer = move || {
            let Some(win) = w2.upgrade() else { return };
            let s = st.borrow();
            let hide = {
                let mut t = s.t();
                t.shared.answer_screenshots(allow);
                t.save_app();
                t.shared.hide_screens
            };
            phone.secure_screen(hide);
            win.set_screen(s.ss_back);
            if s.ss_back == 1 {
                show_settings(&win, &s, phone.as_ref());
            }
        };
        if allow {
            win.on_ss_allowed(answer);
        } else {
            win.on_ss_kept_off(answer);
        }
    }
}

/// Words a test can check without a window: what each tab's search box says.
pub fn search_hint(shopping: bool) -> String {
    w(if shopping {
        "td_search_shopping"
    } else {
        "td_search_lists"
    })
}

/// How many to-dos a list widget's line says.
pub fn to_do_count(n: i64) -> String {
    count("td_to_do_count", n)
}
