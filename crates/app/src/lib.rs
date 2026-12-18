//! Plenty Wallet in Rust (design handover 1.0.0): the screens wired to Wallet's logic (`wallet-logic`), the engine
//! (`wallet`) and Plenty Core's pieces (`plenty-ui`, `plenty-shell`, `plenty-sync`). What's kept is shared with the
//! shell's hooks (`kept`); the phone is reached only through [`AppPhone`].
//!
//! - this file: the phone, what's on screen, Settings, the dialogs, first open, Plenty Connect and App lock;
//! - [`screens`]: the wallet (chips, Coming up, stacked or a list), selecting, a card's own screen, a photo full
//!   screen, Update balance, Share, Who sees it, Add to calendar and pass updates;
//! - [`adding`]: Add to your wallet, the scanner, pictures and PDF tickets, files handed in, New card and Edit
//!   card, and Choose what to export.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use plenty_ui::region::Region;
use plenty_ui::settings::{ids, Page, Row, SyncNow, Value};
use plenty_ui::shared::{Ctx, Nav, Tapped};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use wallet_logic::keep::Wallet;
use wallet_logic::phone::{jobs, Phone};
use wallet_logic::{act, fill, pages, w, ACCENT, BAR};

// Slint's generated code isn't held to Wallet's lints (it indexes and unwraps its own layout caches)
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

plenty_ui::slint_glue!(WalletWindow, app_icon);
plenty_ui::colour_glue!(WalletWindow, 6);
plenty_ui::lock_glue!(WalletWindow);
// Join Plenty Connect, the one join flow (Plenty Core 0.33.0): `join_open`, `join_back`, `join_close`
plenty_ui::join_glue!(WalletWindow);

mod adding;
#[cfg(target_os = "android")]
mod android;
pub mod kept;
mod othersync;
mod screens;

/// Wallet's own icons (`ui/icons`), for its Settings rows and Add to your wallet.
fn app_icon(name: &str) -> Option<&'static [u8]> {
    match name {
        "card" => Some(include_bytes!("../ui/icons/card.svg")),
        "folder" => Some(include_bytes!("../ui/icons/folder.svg")),
        "ticket" => Some(include_bytes!("../ui/icons/ticket.svg")),
        "scan" => Some(include_bytes!("../ui/icons/scan.svg")),
        "photo" => Some(include_bytes!("../ui/icons/photo.svg")),
        "keyboard" => Some(include_bytes!("../ui/icons/keyboard.svg")),
        "gift" => Some(include_bytes!("../ui/icons/gift.svg")),
        "id" => Some(include_bytes!("../ui/icons/id.svg")),
        "file" => Some(include_bytes!("../ui/icons/file.svg")),
        "wallet" => Some(include_bytes!("../ui/icons/wallet.svg")),
        "add" => Some(include_bytes!("../ui/icons/add.svg")),
        "import" => Some(include_bytes!("../ui/icons/import.svg")),
        "export" => Some(include_bytes!("../ui/icons/export.svg")),
        _ => None,
    }
}

/// The app's own icon, for the Settings main page's header card.
const APP_ICON: &[u8] = include_bytes!("../../../docs/icon.svg");

/// A file handed back: its bytes, or None when nothing was picked.
pub type GotFile = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;
/// A picked address or scanned code, or None.
pub type GotText = Box<dyn FnOnce(Option<String>) + Send>;

/// A file picked or handed in: its bytes, its name, its type and its address (for Android's PDF reader).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picked {
    /// What's in it.
    pub bytes: Vec<u8>,
    /// Its name ("Flight.pkpass"), or "".
    pub name: String,
    /// Its type, or "".
    pub mime: String,
    /// Its address (`content://…`), or "".
    pub address: String,
}

/// A barcode scanned: (ZXing's format name, the text), or None.
pub type GotCode = Box<dyn FnOnce(Option<(String, String)>) + Send>;

/// A drawn PDF page: (wide, high, ARGB pixels).
pub type PagePicture = (u32, u32, Vec<u32>);

/// What the screens need from the phone besides what Wallet's logic needs (the shell on Android).
pub trait AppPhone: Phone {
    /// Opens a link (the privacy policy, feedback, Help, a link on a pass's back).
    fn open_link(&self, _url: &str) {}
    /// Copies a card's number, marked sensitive (Android's preview and keyboards don't show it).
    fn copy_sensitive(&self, _text: &str) {}
    /// Clears the clipboard if it still holds what was copied: false when Android didn't let the app look (it's in
    /// the background), to try again when it's back.
    fn clear_copied(&self) -> bool {
        true
    }
    /// Is this app genuine? From how it's signed (None: the phone didn't say).
    fn genuine(&self) -> Option<bool> {
        None
    }
    /// Join Plenty Connect's phone side (Plenty Core 0.33.0's `ShellJoin`): `join` is the app's own join, given a
    /// link and whether to join straight away; `syncs` what the app syncs. None off a phone.
    fn join_host(
        &self,
        _syncs: Vec<String>,
        _join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
    ) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        None
    }
    /// Send feedback's details: the app's version, Android's and the phone's model, as the form shows them.
    fn feedback_details(&self) -> String {
        String::new()
    }
    /// Asks Android to add the Quick Settings tile; `then` gets true when it was added or already there, false
    /// when Android can't ask (Android 12 and older: the person adds it by editing Quick Settings).
    fn request_tile(&self, then: Box<dyn FnOnce(Option<bool>) + Send>) {
        then(None)
    }
    /// Opened again while already open (a file shared in, a reminder, the app-settings button, a join link): where,
    /// or None when nothing new came in. Some(None): opened plainly.
    fn new_opening(&self) -> Option<Option<String>> {
        None
    }
    /// Words another app shared to Wallet, when it was opened that way.
    fn shared_text(&self) -> Option<String> {
        None
    }
    /// One of Android's own settings pages (`notifications`, `app`, `accessibility`).
    fn open_system(&self, _page: &str) {}
    /// Hide from screenshots.
    fn secure_screen(&self, _on: bool) {}
    /// Keeps the window out of screenshots while an ID card is on screen, whatever Hide from screenshots says.
    fn secure_while(&self, _on: bool) {}
    /// New card and Edit card are open (card numbers): the keyboard is asked not to learn what's typed.
    fn private_keyboard(&self, _on: bool) {}
    /// Full brightness (true) or the phone's own (false), while a barcode shows.
    fn full_brightness(&self, _on: bool) {}
    /// Keeps the screen on while a card is open.
    fn keep_on(&self, _on: bool) {}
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
    /// Opens a file the person picks, of this type (`*/*`, `image/*`), with its name and address.
    fn pick_file(&self, _mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        then(None);
    }
    /// Picks a folder (kept across restarts): its address.
    /// A photo from the phone's camera app: its bytes, or None.
    fn take_photo(&self, then: GotFile) {
        then(None)
    }
    fn pick_folder(&self, then: GotText) {
        then(None);
    }
    /// Scans a QR code with the camera.
    fn scan_code(&self, _prompt: &str, then: GotText) {
        then(None);
    }
    /// Scans any barcode with the camera: (ZXing's format name, the text).
    fn scan_barcode(&self, _prompt: &str, then: GotCode) {
        then(None);
    }
    /// A PDF's pages drawn `width` pixels wide, away from the screen (Android's own PDF reader).
    fn pdf_pages(
        &self,
        _address: &str,
        _width: u32,
        then: Box<dyn FnOnce(Result<Vec<PagePicture>, String>) + Send>,
    ) {
        then(Err(w("w_cant_open")));
    }
    /// Unlocks one thing (an ID card) with a fingerprint, face or the phone's PIN: 1 yes, 0 no, -1 no screen lock.
    fn unlock(&self, _title: &str, _subtitle: &str, then: Box<dyn FnOnce(i32) + Send>) {
        then(1);
    }
    /// Android's fingerprint prompt for App lock: 1 recognised, 0 cancelled, -1 none set up.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        then(-1);
    }
    /// Asks for a permission (`notifications`, `camera`).
    fn ask(&self, _permission: &str) {}
    /// Whether the camera is allowed.
    fn camera_allowed(&self) -> bool {
        false
    }
    /// Pins one card's shortcut to the home screen; false when the home screen doesn't take shortcuts.
    fn pin_shortcut(&self, _s: &plenty_shell::shortcut::Shortcut) -> bool {
        false
    }
    /// Asks the home screen to place the widget; false when it can't.
    fn add_widget(&self) -> bool {
        false
    }
    /// Offers an event to the phone's calendar apps (Android's chooser).
    fn calendar_chooser(&self, _e: &plenty_shell::calendar::NewEvent, _title: &str) -> bool {
        false
    }
    /// Puts an event on the person's own calendar on Plenty Connect; false when it can't (then the chooser).
    fn calendar_on_server(&self, _e: &plenty_sync::calendar_bridge::Event) -> bool {
        false
    }
    /// The files the app was opened with (Open with, Share), read once.
    fn handed(&self) -> Vec<Picked> {
        Vec::new()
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
        Err(w("plenty_backups_nowhere"))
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
    /// A join link for Wallet from another joined Plenty app on this phone.
    fn code_from(&self, _package: &str) -> Result<plenty_sync::link::JoinLink, String> {
        Err(w("plenty_connect_bad_link"))
    }
    /// Other ways to sync's place (pairs, the folder, its keys), sealed by the Keystore; None on a computer.
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// One sync with your other devices and the folder, away from the screen; `then` hears how it went.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairs with another device: showing a code (`scanned` None, `show` gets the link) or with a scanned one;
    /// `check` asks the person to check the six digits; `then` hears the other device's name.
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
    /// Pairings in Wallet's sister apps on this phone that this one hasn't got.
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

/// A word: Wallet's or Plenty Core's, else these English words (for the few the catalogues don't have yet).
pub(crate) fn tx(key: &str, en: &str) -> String {
    let s = w(key);
    if s == key {
        en.to_string()
    } else {
        s
    }
}

/// Shows a QR code to scan (pairing), with Done to close it.
fn show_code(win: &WalletWindow, title: &str, link: &str, hint: &str) {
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
    k: Arc<Mutex<Wallet>>,
    nav: Nav,
    /// The wallet's search.
    query: String,
    /// The cards selected (by id), in the order picked.
    selected: Vec<String>,
    /// The ids on the wallet now: Coming up, then the cards.
    coming: Vec<String>,
    shown: Vec<String>,
    /// The chips' filters, in order.
    chips: Vec<String>,
    /// The card on its own screen, and whether its ID card is unlocked.
    card: Option<String>,
    unlocked: bool,
    /// Full brightness turned down by a tap on its line, while this card shows.
    dimmed: bool,
    /// Is this app genuine? (About), asked once at the start.
    genuine: Option<bool>,
    /// The app's files folder (What this app sent's list is kept there), None on a computer.
    files: Option<PathBuf>,
    /// The phone's offset from UTC (ms), for What this app sent's days.
    offset_ms: std::cell::Cell<i64>,
    /// When the copied card number is cleared from the clipboard.
    clip: plenty_privacy::clipboard::ClipTimer,
    /// Which photo shows on the card face: 0 the barcode, then Front, Back.
    photo_tab: i32,
    photo_names: Vec<String>,
    /// What Undo brings back (bin entries).
    undo: Vec<String>,
    form: Option<adding::FormSt>,
    export: Option<adding::ExportSt>,
    sheet: Option<plenty_ui::share::Sheet>,
    /// The sheet is for the form (true) or the open card (false).
    sheet_for_form: bool,
    /// A choice dialog open for something of Wallet's: what, and its values.
    choosing: Option<(String, Vec<String>)>,
    /// What the confirm dialog does.
    confirming: Option<String>,
    /// What the text dialog is for.
    text_for: String,
    /// The group a Groups row's menu is open for.
    group: Option<String>,
    /// Barcodes found in a picture, for Which barcode?, and the picture's name.
    found: Vec<wallet::barcode::Found>,
    found_name: Option<String>,
    /// A scan for a gift card asks How much is on it? afterwards.
    gift: bool,
    /// Where Back from the scanner goes: Add to your wallet (true) or the wallet.
    scan_back_add: bool,
    country: String,
    ss_back: i32,
    ptime: plenty_ui::pick::Time,
    pdate: plenty_ui::pick::Date,
    /// What the date picker is for: "from", "expiry", "when".
    date_for: String,
    join_link: Option<plenty_sync::link::JoinLink>,
    /// Choose what to import: the file waiting for the person's choice.
    importing: Option<Picked>,
    /// What the password dialog is for.
    pass_for: String,
    /// A file waiting for its password.
    locked_file: Option<Picked>,
    sync_now: SyncNow,
    welcome: Option<(String, plenty_sync::family::Status)>,
    people: Vec<(String, String)>,
    /// The first day of the week, from the phone's calendar (set each time the region is worked out).
    first_day: std::cell::Cell<Option<i32>>,
}

impl Ui {
    fn t(&self) -> std::sync::MutexGuard<'_, Wallet> {
        kept::lock(&self.k)
    }

    fn region(&self, phone: &dyn AppPhone) -> Region {
        let r = Region::new(
            self.t().shared.region.clone(),
            &self.country,
            None,
            phone.phone_24(),
        );
        let day = if r.follows_phone() {
            phone.first_day(None)
        } else {
            phone.first_day(Some(r.country()))
        };
        let r = r.with_phone_first_day(day);
        self.first_day.set(Some(r.defaults().first_day));
        r
    }

    /// Format and the phone's zone, as the engine needs them.
    fn wr(&self, phone: &dyn AppPhone) -> wallet::format::Region {
        self.t().region(phone)
    }

    fn me(&self) -> Option<String> {
        self.t().own.person.clone()
    }

    /// The privacy round's pieces Wallet turns on, Is this app genuine? and What this app sent (Plenty Core 0.33.0's
    /// `privacy_round`).
    fn privacy(&self) -> plenty_ui::privacy::Privacy {
        privacy_now(self.genuine, now_ms(), self.offset_ms.get())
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
            your_data: vec![plenty_ui::settings::make::section(
                Some(&w("w_ie_apps")),
                vec![
                    plenty_ui::settings::make::opens(
                        &w("w_data_apps_row"),
                        "file",
                        pages::OTHER_APPS,
                    ),
                    plenty_ui::settings::make::note(&w("w_ie_also_share")),
                ],
            )],
            lock: (t.lock.on, t.lock.after_ms),
            online: pages::online(),
            phone_first_day: self.first_day.get(),
            privacy: self.privacy(),
        }
    }
}

/// The privacy round's Settings part (Plenty Core 0.33.0's `privacy_round` on a phone; off a phone, the pieces alone).
#[cfg(target_os = "android")]
fn privacy_now(genuine: Option<bool>, now: i64, offset: i64) -> plenty_ui::privacy::Privacy {
    plenty_shell::privacy_round::privacy(pages::pieces(), genuine, now, offset)
}

#[cfg(not(target_os = "android"))]
fn privacy_now(genuine: Option<bool>, now: i64, offset: i64) -> plenty_ui::privacy::Privacy {
    plenty_ui::privacy::Privacy {
        pieces: pages::pieces(),
        genuine,
        sent: Vec::new(),
        now: (now, offset),
    }
}

/// Offline mode, the proxy and What this app sent from the settings (Plenty Core 0.33.0's `privacy_round`), at the
/// start, when they change and before a job run without the app open. A proxy that can't be used is refused and its
/// problem given back.
#[cfg(target_os = "android")]
pub(crate) fn apply_outside(
    shared: &plenty_ui::shared::Shared,
    files: Option<&std::path::Path>,
) -> Option<String> {
    plenty_shell::privacy_round::start(files.map(std::path::Path::to_path_buf), pages::pieces());
    plenty_shell::privacy_round::apply(shared)
}

#[cfg(not(target_os = "android"))]
pub(crate) fn apply_outside(
    shared: &plenty_ui::shared::Shared,
    _files: Option<&std::path::Path>,
) -> Option<String> {
    plenty_sync::outside::set(shared.offline, &shared.proxy)
        .err()
        .map(|e| e.to_string())
}

/// What this app sent's Clear this list, answered by Plenty Core's privacy round: true when it was that.
#[cfg(target_os = "android")]
fn privacy_action(id: &str) -> bool {
    plenty_shell::privacy_round::action(id)
}

#[cfg(not(target_os = "android"))]
fn privacy_action(_id: &str) -> bool {
    false
}

/// The app's window, state and phone, for the join flow's answers (they come later, from Plenty Core's page).
type AppParts = (slint::Weak<WalletWindow>, Rc<RefCell<Ui>>, Rc<dyn AppPhone>);

thread_local! {
    static APP: RefCell<Option<AppParts>> = const { RefCell::new(None) };
}

/// Runs `f` with the window, the state and the phone (when the app is open and the state isn't busy).
fn with_app(f: impl FnOnce(&WalletWindow, &mut Ui, &dyn AppPhone)) {
    let parts = APP.with(|a| a.borrow().clone());
    let Some((weak, st, phone)) = parts else {
        return;
    };
    let Some(win) = weak.upgrade() else { return };
    let Ok(mut s) = st.try_borrow_mut() else {
        return;
    };
    f(&win, &mut s, phone.as_ref());
}

/// Join Plenty Connect (Plenty Core 0.33.0's one join flow), from first open and Settings › Plenty Connect: "Use
/// Plenty Connect?" when another Plenty app here is joined, else Scan the QR code and Paste a join link. A scanned or
/// pasted link comes to Wallet's own join screen; "Yes, use Plenty Connect" joins straight away.
pub(crate) fn open_join(win: &WalletWindow, phone: &dyn AppPhone) {
    let syncs: Vec<String> = wallet::sync::SendKind::ALL
        .iter()
        .map(|k| k.words())
        .collect();
    let join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>> =
        Box::new(|link, now| {
            let _ = slint::invoke_from_event_loop(move || {
                with_app(|win, st, phone| {
                    if now {
                        let first = !st.t().own.welcomed;
                        st.join_link = Some(link.clone());
                        join(win, phone, link, None, first);
                    } else {
                        start_link(win, st, phone, link);
                    }
                });
            });
            Ok(())
        });
    if let Some(host) = phone.join_host(syncs, join) {
        join_open(win, host);
    }
}

/// Help: Wallet's questions, then the family's (Plenty Core 0.33.0's HelpScreen).
fn open_help(win: &WalletWindow) {
    let own = vec![
        (w("w_help_q_add"), w("w_help_a_add")),
        (w("w_help_q_id"), w("w_help_a_id")),
        (w("w_help_q_scan"), w("w_help_a_scan")),
    ];
    let items: Vec<HelpItem> = plenty_ui::help::items(&own)
        .into_iter()
        .map(|(q, a)| HelpItem {
            question: q.into(),
            answer: a.into(),
        })
        .collect();
    win.set_help_items(ModelRc::new(VecModel::from(items)));
    win.set_screen(13);
}

/// A card's number was copied: it's cleared after Clear the clipboard's time (Privacy and security), if it's
/// still there then.
pub(crate) fn clip_copied(st: &mut Ui, phone: &dyn AppPhone) {
    let after = st.t().shared.clipboard_clear_ms;
    st.clip = plenty_privacy::clipboard::ClipTimer::new(after);
    st.clip.copied(now_ms());
    if after <= 0 {
        return;
    }
    let _ = phone;
    let ms = u64::try_from(after).unwrap_or(60_000);
    slint::Timer::single_shot(std::time::Duration::from_millis(ms), kept::refresh_ui);
}

/// Clears the copied number when its time is up (the timer, or coming back to the app if Android said not now).
pub(crate) fn clip_due(st: &mut Ui, phone: &dyn AppPhone) {
    if st.clip.due(now_ms()) && phone.clear_copied() {
        st.clip.cleared();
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

fn say(win: &WalletWindow, text: Option<String>) {
    if let Some(t) = text.filter(|t| !t.is_empty()) {
        win.set_can_undo(false);
        win.set_message(t.into());
        win.set_add_message(SharedString::new());
    }
}

fn menu(win: &WalletWindow, items: &[(String, bool, bool)], which: i32) {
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
    win: &WalletWindow,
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
    win: &WalletWindow,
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

/// A line of text asked for (a group's name, a gift card's amount, a join link).
#[allow(clippy::too_many_arguments)]
fn ask_text(
    win: &WalletWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    label: &str,
    now: &str,
    main: &str,
    cancel: &str,
    decimal: bool,
) {
    st.text_for = what.into();
    win.set_text_title(title.into());
    win.set_text_label(label.into());
    win.set_text_hint(SharedString::new());
    win.set_text_text(now.into());
    win.set_text_problem(SharedString::new());
    win.set_text_main(main.into());
    win.set_text_cancel(cancel.into());
    win.set_text_decimal(decimal);
    win.set_dialog(22);
}

/// A picture as Slint shows it.
fn picture_image(bytes: &[u8], max_side: u32) -> Option<slint::Image> {
    let p = plenty_ui::picture::decode(
        bytes,
        &plenty_ui::picture::Read {
            max_side,
            upright: true,
        },
    )
    .ok()?;
    let rgba = p.to_rgba();
    let buf =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, p.width, p.height);
    Some(slint::Image::from_rgba8(buf))
}

/// ARGB pixels as Slint shows them.
fn argb_image(px: &[u32], wd: u32, ht: u32) -> slint::Image {
    let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(wd, ht);
    for (d, s) in buf.make_mut_slice().iter_mut().zip(px.iter()) {
        *d = slint::Rgba8Pixel {
            r: (s >> 16) as u8,
            g: (s >> 8) as u8,
            b: *s as u8,
            a: (s >> 24) as u8,
        };
    }
    slint::Image::from_rgba8(buf)
}

/// A card's barcode drawn for the screen, or None (no barcode, or one that can't be drawn).
fn barcode_image(number: &str, format: &str) -> Option<slint::Image> {
    if number.is_empty() || format.is_empty() || format == wallet::record::NO_BARCODE {
        return None;
    }
    let (wd, ht) = if wallet::barcode::is_square(format) {
        (480, 480)
    } else {
        (900, 300)
    };
    let m = wallet::barcode::encode(number, format, wd, ht)?;
    let (px, w2, h2) = wallet::barcode::to_pixels(&m, 1);
    Some(argb_image(&px, w2 as u32, h2 as u32))
}

// ---------------------------------------------------------------- Settings

/// The pages Wallet fills, or None for Plenty Core to build.
fn own_page(st: &Ui, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    if id == ids::PRIVACY {
        // Plenty Core's own page (App lock, screenshots, Going online with offline mode and the proxy, What this app
        // sent, the clipboard), then Wallet's ID cards and What leaves your phone
        let cx = st.ctx();
        let shared = st.t().shared.clone();
        let mut nav = Nav::default();
        nav.open(ids::PRIVACY);
        let core = nav.page(&shared, &cx, &|_| None);
        return Some(pages::privacy_on(&st.t(), core));
    }
    let client = phone.client();
    let joined = client.as_ref().is_some_and(|c| c.is_joined());
    let a = pages::Allowed {
        notifications: phone.notifications_allowed(),
        camera: phone.camera_allowed(),
    };
    let r = st.wr(phone);
    {
        let t = st.t();
        if let Some(p) = pages::page(&t, id, a, &r) {
            return Some(p);
        }
    }
    if let Some(p) = othersync::page(st, phone, id) {
        return Some(p);
    }
    let t = st.t();
    match id {
        ids::BACKUPS => Some(wallet_logic::data::backups_page(
            &t,
            phone.has_backup_password(),
            joined,
            phone.now(),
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
                    stays_here: vec![
                        w("w_stays_local_cards"),
                        w("w_stays_ids"),
                        w("w_stays_filter"),
                        w("w_stays_reminded"),
                    ],
                    welcome_back: welcome,
                },
            ))
        }
        _ => None,
    }
}

fn show_settings(win: &WalletWindow, st: &Ui, phone: &dyn AppPhone) {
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

fn show_bin(win: &WalletWindow, st: &Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let r = st.region(phone);
    let offset = wallet_logic::phone::tz(phone)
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

fn apply_look(win: &WalletWindow, st: &Ui) {
    let t = st.t();
    let c = &t.shared.choices;
    apply_theme(win, c, true, BAR, ACCENT);
    win.set_long_messages(c.long_messages);
}

/// A Settings value: Wallet's own, What this app sends, a Plenty Connect or Backups choice, or a shared one.
fn set_value(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    key: &str,
    v: &Value,
    row: Option<&Row>,
) {
    if let Some(kind) = row.and_then(Row::sends_kind) {
        let mut t = st.t();
        wallet_logic::connect::set_sends(&mut t, kind, matches!(v, Value::Bool(true)));
        t.save_app();
        phone.run_job(jobs::SYNC, true);
        return;
    }
    match key {
        "sync_minutes" => {
            if let Value::Int(m) = v {
                let mut t = st.t();
                t.own.sync_minutes = *m;
                t.save_app();
                phone.every(jobs::SYNC, *m);
            }
            return;
        }
        "every" => {
            if let Value::Text(e) = v {
                let mut t = st.t();
                t.own.backup_every = e.clone();
                t.save_app();
                drop(t);
                phone.every(jobs::BACKUP, if e == "OFF" { 0 } else { 360 });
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
        "to_connect" => {
            if let Value::Bool(on) = v {
                let mut t = st.t();
                t.own.backup_to_connect = *on;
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
                    &w("ok"),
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
    let needs = {
        let mut t = st.t();
        pages::set(phone, &mut t, key, v)
    };
    if let Some(needs) = needs {
        match needs {
            act::Needs::Nothing => {}
            act::Needs::Unlock => {
                // turning Lock ID cards off asks for the fingerprint first
                let w3 = win.as_weak();
                let k = st.k.clone();
                let key2 = key.to_string();
                let v2 = v.clone();
                phone.unlock(
                    &w("w_unlock_title"),
                    &w("w_lock_ids"),
                    Box::new(move |a| {
                        let _ = slint::invoke_from_event_loop(move || {
                            let Some(win) = w3.upgrade() else { return };
                            if a == 1 || a == -1 {
                                LATER_SET.with(|l| *l.borrow_mut() = Some((key2, v2)));
                                let _ = k;
                                win.invoke_file_in("set:".into());
                            }
                        });
                    }),
                );
            }
            act::Needs::Confirm => {
                confirm(
                    win,
                    st,
                    "ids_phone_only",
                    &w("w_ids_phone_only"),
                    &w("w_ids_phone_only_confirm"),
                    &w("w_ids_phone_only_yes"),
                    &w("cancel"),
                    false,
                );
            }
        }
        if (key == "pass_reminders" || key == "gift_reminders")
            && matches!(v, Value::Bool(true))
            && !phone.notifications_allowed()
        {
            phone.ask("notifications");
        }
        return;
    }
    let changed = {
        let mut t = st.t();
        let c = t.shared.set(key, v);
        if c && key == "plenty_secure_screen" {
            t.shared.screenshots_asked = true;
        }
        if c {
            t.save_app();
        }
        c
    };
    if changed {
        if key == "plenty_secure_screen" {
            phone.secure_screen(st.t().shared.hide_screens);
        }
        if key == "plenty_offline" || key == "plenty_proxy" {
            let problem = {
                let t = st.t();
                apply_outside(&t.shared, st.files.as_deref())
            };
            if problem.is_some() {
                say(win, problem);
            }
        }
        if key == "plenty_widget_style" || key == "plenty_bar_color" || key == "plenty_accent_color"
        {
            phone.widgets_changed();
        }
        apply_look(win, st);
    }
}

thread_local! {
    /// A setting waiting for the unlock (Lock ID cards off).
    static LATER_SET: RefCell<Option<(String, Value)>> = const { RefCell::new(None) };
    /// A file or picture handed back from a picker, for `file_in`.
    static FILE_IN: RefCell<Option<Picked>> = const { RefCell::new(None) };
    /// PDF pages drawn away from the screen, for `file_in`.
    static PAGES_IN: RefCell<Option<(Picked, Vec<PagePicture>)>> = const { RefCell::new(None) };
}

fn ask_password(win: &WalletWindow, title: &str, body: &str, main: &str) {
    win.set_pw_title(title.into());
    win.set_pw_body(body.into());
    win.set_pw_label(w("w_password").into());
    win.set_pw_problem(SharedString::new());
    win.set_pw_main(main.into());
    win.set_pw_cancel(w("cancel").into());
    win.set_pw_text(SharedString::new());
    win.set_dialog(14);
}

fn local_stamp(phone: &dyn Phone) -> String {
    let d = jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| t.to_zoned(wallet_logic::phone::tz(phone)).datetime())
        .unwrap_or_default();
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
    k: &Arc<Mutex<Wallet>>,
) -> Result<(), String> {
    let (made, folder, keep, to_connect) = {
        let t = kept::lock(k);
        (
            wallet_logic::data::backup(phone, &t),
            t.own.backup_folder.clone(),
            wallet_logic::data::keep(&t),
            t.own.backup_to_connect,
        )
    };
    let Some((name, bytes)) = made else {
        return Err(w("plenty_move_failed"));
    };
    let client = client.filter(|c| c.is_joined());
    if folder.is_none() && !(to_connect && client.is_some()) {
        return Err(w("plenty_backups_nowhere"));
    }
    let mut result = Ok(());
    if let Some(tree) = &folder {
        result = into(tree, &bytes, &name, &local_stamp(phone), keep);
    }
    if let (true, Some(c)) = (to_connect, client) {
        if let Err(e) = c.upload(
            &format!("/api/v1/backups?app=wallet&name={name}"),
            &bytes,
            "application/zip",
        ) {
            if result.is_ok() && folder.is_none() {
                result = Err(e.message);
            }
        }
    }
    let mut t = kept::lock(k);
    wallet_logic::data::noted(&mut t, &result, phone.now());
    result
}

/// Pass updates over https, one step at a time (a redirect is handed back, never followed here).
pub struct PassHttp;

impl wallet_logic::passes::Http for PassHttp {
    fn get(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<wallet_logic::passes::Answer, String> {
        use plenty_sync::http::{fetch_step, FetchError, FetchLimits, Step};
        let h: Vec<(&str, &str)> = headers
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let limits = FetchLimits {
            connect: std::time::Duration::from_secs(10),
            total: std::time::Duration::from_secs(30),
            max_bytes: wallet::pkpass::MAX_UPDATE_BYTES,
        };
        match fetch_step(url, limits, &h) {
            Ok(Step::Redirect(next)) => Ok(wallet_logic::passes::Answer {
                status: 302,
                location: Some(next),
                body: Vec::new(),
            }),
            Ok(Step::Page(body)) => Ok(wallet_logic::passes::Answer {
                status: 200,
                location: None,
                body,
            }),
            Err(FetchError::Status(s)) => Ok(wallet_logic::passes::Answer {
                status: s,
                location: None,
                body: Vec::new(),
            }),
            // a 304 has no address to go to, and a redirect away from https is refused: either way nothing new
            Err(FetchError::NotHttps) => Ok(wallet_logic::passes::Answer {
                status: 304,
                location: None,
                body: Vec::new(),
            }),
            Err(e) => Err(e.to_string()),
        }
    }
}

// ---------------------------------------------------------------- Plenty Connect

fn show_join(
    win: &WalletWindow,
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
fn start_join(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    // a pasted message with words round the link reads too (Plenty Core 0.33.0's JoinLink::read)
    let Some(link) = plenty_sync::link::JoinLink::read(text) else {
        say(win, Some(w("plenty_connect_bad_link")));
        return;
    };
    start_link(win, st, phone, link);
}

/// The join screen for a link (scanned, pasted, or opened from outside).
fn start_link(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    link: plenty_sync::link::JoinLink,
) {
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
    win: &WalletWindow,
    phone: &dyn AppPhone,
    link: plenty_sync::link::JoinLink,
    name: Option<String>,
    first_open: bool,
) {
    let Some(c) = phone.client() else {
        say(win, Some(w("plenty_move_failed")));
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
pub(crate) use on;

thread_local! {
    /// What the app does as it's left (false) and comes back (true): App lock's clock, the ID card locked again.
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

/// Where the app was asked to open: `card:<id>` (a reminder's Show pass, the widget, a shortcut), `quick` (the
/// tile), `add` (the Add a card shortcut: the scanner), `settings`.
fn open_at(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, place: &str) {
    if let Some(id) = place.strip_prefix("card:") {
        screens::open_card(win, st, phone, id);
    } else if place == wallet_logic::widgets::QUICK {
        let id = {
            let t = st.t();
            wallet_logic::widgets::quick(&t, phone).map(|c| c.id.clone())
        };
        match id {
            Some(id) => screens::open_card(win, st, phone, &id),
            None => screens::show_main(win, st, phone),
        }
    } else if place == wallet_logic::widgets::ADD {
        adding::open_add(win, st);
        adding::scan(win, st, phone, false);
    } else if place == SETTINGS_PLACE {
        st.nav = Nav::default();
        show_settings(win, st, phone);
        win.set_screen(1);
    }
}

/// Opened again while already open (PlentyActivity's new intent: a file shared in, a reminder's Show pass, the
/// widget, the app-settings button, a join link), handled as at the start; before 0.22.0 the app named Android's
/// NativeActivity and lost these.
fn opened_again(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    let Some(opened) = phone.new_opening() else {
        return;
    };
    let Ok(mut s) = st.try_borrow_mut() else {
        return;
    };
    if !s.t().own.welcomed {
        return;
    }
    if let Some(link) = opened.as_deref().and_then(|p| p.strip_prefix(JOIN_PLACE)) {
        start_join(win, &mut s, phone.as_ref(), link);
        return;
    }
    if let Some(place) = opened.as_deref() {
        open_at(win, &mut s, phone.as_ref(), place);
    }
    let handed = phone.handed();
    let none = handed.is_empty();
    for f in handed {
        adding::bring_file(win, &mut s, phone.as_ref(), f, None);
    }
    if let Some(words) = phone.shared_text().filter(|_| none) {
        adding::new_with_number(win, &mut s, phone.as_ref(), &words);
    }
}

/// Where Android's app-settings button opens the app (the shell's `SETTINGS_ACTION`, through 0.20.4's
/// `SettingsEntry` alias).
pub const SETTINGS_PLACE: &str = "settings";

/// Where a `plentyconnect://join` link opens the app: this, then the link.
pub const JOIN_PLACE: &str = "join_link:";

/// Runs the app in `win`. `files`: the app's files folder (None on a computer); `opened_at`: where it was opened.
pub fn run(
    win: &WalletWindow,
    files: Option<PathBuf>,
    phone: Rc<dyn AppPhone>,
    opened_at: Option<String>,
) {
    phone.log("start 1 kept");
    let k = kept::kept(files.as_deref(), phone.now());
    // reminders planned before first open finishes, so an update from 0.20.4 keeps reminding
    {
        let mut t = kept::lock(&k);
        t.tidy_bin(phone.now());
        t.tidy_files(phone.now());
        phone.log("start 1a tidied");
        wallet_logic::remind::replan(phone.as_ref(), &t);
        phone.log("start 1b reminders");
        wallet_logic::widgets::changed(phone.as_ref(), &t);
        phone.log("start 1c widgets");
        if t.full {
            t.save();
        }
    }
    // offline mode, the proxy and What this app sent (Plenty Core 0.33.0's privacy round)
    let _ = apply_outside(&kept::lock(&k).shared, files.as_deref());
    phone.log("start 2 planned");
    let first = !kept::lock(&k).own.welcomed;
    let st = Rc::new(RefCell::new(Ui {
        k: k.clone(),
        nav: Nav::default(),
        query: String::new(),
        selected: Vec::new(),
        coming: Vec::new(),
        shown: Vec::new(),
        chips: Vec::new(),
        card: None,
        unlocked: false,
        dimmed: false,
        genuine: phone.genuine(),
        files: files.clone(),
        offset_ms: std::cell::Cell::new(0),
        clip: plenty_privacy::clipboard::ClipTimer::new(0),
        photo_tab: 0,
        photo_names: Vec::new(),
        undo: Vec::new(),
        form: None,
        export: None,
        sheet: None,
        sheet_for_form: false,
        choosing: None,
        confirming: None,
        text_for: String::new(),
        group: None,
        found: Vec::new(),
        found_name: None,
        gift: false,
        scan_back_add: false,
        country: phone.country(),
        ss_back: 0,
        ptime: plenty_ui::pick::Time::new(9, 0),
        pdate: plenty_ui::pick::Date::new(2026, 12, 15),
        date_for: String::new(),
        join_link: None,
        importing: None,
        pass_for: String::new(),
        locked_file: None,
        sync_now: SyncNow::Idle,
        welcome: None,
        people: phone.client().map(|c| c.people()).unwrap_or_default(),
        first_day: std::cell::Cell::new(None),
    }));
    phone.log("start 3 screen state");
    let _ = st.borrow().region(phone.as_ref());
    {
        let s = st.borrow();
        apply_look(win, &s);
        let joined = phone.client().is_some_and(|c| c.is_joined());
        if joined {
            phone.every(jobs::SYNC, s.t().own.sync_minutes);
            phone.run_job(jobs::SYNC, true);
        }
        // pass updates every few hours, as Pass updates allows (the job checks the connection)
        phone.every(jobs::PASSES, 180);
        if s.t().own.backup_every != "OFF" {
            phone.every(jobs::BACKUP, 360);
        }
    }
    phone.log("start 4 look and jobs");
    words(win);
    phone.watch_screenshots();
    if st.borrow().t().shared.hide_screens {
        phone.secure_screen(true);
    }
    // first open (one screen), or Use Plenty Connect? when another Plenty app here is joined
    let fo = plenty_ui::first_open::one_screen_join(&w("app_name"), &promise());
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
    if first {
        // Use Plenty Connect? when another Plenty app here is joined is Plenty Core's join flow (0.33.0)
        win.set_screen(2);
    } else {
        phone.log("start 5 the wallet");
        screens::show_main(win, &mut st.borrow_mut(), phone.as_ref());
    }
    phone.log("start 6 shown");
    APP.with(|a| *a.borrow_mut() = Some((win.as_weak(), st.clone(), phone.clone())));
    wire(win, &st, &phone);
    phone.log("start 7 wired");
    othersync::set_screen(win, &st, &phone);
    othersync::schedule(phone.as_ref(), st.borrow().t().own.sync_minutes);
    if let Some(link) = opened_at
        .as_deref()
        .and_then(|p| p.strip_prefix(JOIN_PLACE))
    {
        start_join(win, &mut st.borrow_mut(), phone.as_ref(), link);
    } else if !first {
        if let Some(place) = opened_at.as_deref() {
            open_at(win, &mut st.borrow_mut(), phone.as_ref(), place);
        }
        // files shared to Wallet or opened with it
        phone.log("start 8 handed");
        let handed = phone.handed();
        phone.log(&format!("start 8 handed {}", handed.len()));
        let none = handed.is_empty();
        for f in handed {
            adding::bring_file(win, &mut st.borrow_mut(), phone.as_ref(), f, None);
        }
        if let Some(words) = phone.shared_text().filter(|_| none) {
            adding::new_with_number(win, &mut st.borrow_mut(), phone.as_ref(), &words);
        }
    }
    phone.log("start 9 done");
    // App lock at the start
    let lock = st.borrow().t().lock.clone();
    if lock.locks(now_ms()) {
        open_lock(win, plenty_ui::lock::Purpose::Open, &lock);
    }
}

/// First open's promise (handover §5.7).
fn promise() -> String {
    tx(
        "w_promise",
        "Your cards and passes stay on this phone. Nothing is sent anywhere unless you choose Plenty Connect, and there are no ads or tracking. ID cards stay locked and are never shared.",
    )
}

fn words(win: &WalletWindow) {
    win.set_w_settings(w("w_settings").into());
    win.set_w_more(w("w_more").into());
    win.set_w_sort(w("w_sort_change").into());
    win.set_w_back(w("w_back").into());
    win.set_w_close(w("plenty_core_close").into());
    win.set_w_ok(w("ok").into());
    win.set_w_use(w("plenty_sync_offer_use").into());
    win.set_w_save(w("w_save").into());
    win.set_w_star(w("w_star").into());
    win.set_w_unstar(w("w_unstar").into());
    win.set_w_archive(w("w_archive").into());
    win.set_w_delete(w("w_delete").into());
    win.set_w_edit(w("w_edit").into());
    win.set_w_add_label(w("w_add_first").into());
    win.set_w_shared(w("w_household_on").into());
    win.set_w_throw_title(tx("plenty_core_throw_title", "Throw away your changes?").into());
    win.set_w_throw(tx("plenty_core_throw", "Throw away").into());
    win.set_w_keep_editing(tx("plenty_core_keep_editing", "Keep editing").into());
    win.set_w_take_off(w("w_hist_take_off").into());
    win.set_w_cancel(w("cancel").into());
    win.set_main_title(w("w_wallet").into());
    win.set_search_hint(w("w_search").into());
    win.set_coming_label(w("w_coming_up").into());
    win.set_c_lock_title(w("w_unlock_title").into());
    win.set_c_unlock(w("w_unlock").into());
    win.set_c_bright(SharedString::new());
    win.set_c_history_title(w("w_hist_title").into());
    win.set_c_history_note(wallet::history::note().into());
    win.set_c_notes_title(w("w_notes").into());
    win.set_c_back_title(w("w_pass_back").into());
    win.set_confirm_cancel(w("cancel").into());
    win.set_qr_done(w("plenty_done").into());
    win.set_ss_title(w("plenty_core_screenshots_blocked_title").into());
    win.set_ss_body(fill("plenty_core_screenshots_blocked_body", &[&w("app_name")]).into());
    win.set_ss_question(fill("plenty_core_screenshots_allow_title", &[&w("app_name")]).into());
    win.set_ss_question_body(w("plenty_core_screenshots_allow_body").into());
    win.set_ss_allow(w("plenty_core_screenshots_allow").into());
    win.set_ss_keep_off(w("plenty_core_screenshots_keep_off").into());
}

/// Shows whatever's on screen again (after a hook, a sync, coming back).
fn refresh(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    match win.get_screen() {
        0 => screens::show_main(win, st, phone),
        3 => screens::show_card(win, st, phone),
        1 => show_settings(win, st, phone),
        _ => {}
    }
}

fn wire(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    screens::wire(win, st, phone);
    adding::wire(win, st, phone);
    wire_dialogs(win, st, phone);
    wire_settings(win, st, phone);
    wire_start(win, st, phone);
    // a hook (a reminder, the widget, a sync, a pass update) changed something: show it
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        kept::on_hooked(Box::new(move || {
            let Some(win) = w2.upgrade() else { return };
            let Ok(mut s) = st2.try_borrow_mut() else {
                return;
            };
            clip_due(&mut s, phone2.as_ref());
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
            if win.get_dialog() == 0 && win.get_menu() == 0 {
                refresh(&win, &mut s, phone2.as_ref());
            }
        }));
    }
}

/// A menu's item picked (the menu that was opened: PlentyMenu says it closed before which item).
fn menu_picked(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, which: i32, i: usize) {
    match which {
        1..=7 => screens::menu_picked(win, st, phone, which, i),
        8 => {
            // a group's row: Rename, Remove the group
            let Some(g) = st.group.clone() else { return };
            if i == 0 {
                ask_text(
                    win,
                    st,
                    "rename_group",
                    &w("w_rename"),
                    &w("w_group_name"),
                    &g,
                    &w("w_save"),
                    &w("cancel"),
                    false,
                );
            } else {
                confirm(
                    win,
                    st,
                    "remove_group",
                    &w("w_remove_group"),
                    &w("w_remove_group_info"),
                    &w("w_remove_group"),
                    &w("cancel"),
                    true,
                );
            }
        }
        9 | 10 => adding::menu_picked(win, st, phone, which, i),
        11 => {
            if i == 0 {
                adding::pick(win, phone, "image/*", "picture:");
            } else {
                adding::pick(win, phone, "application/pdf", "add:");
            }
        }
        _ => {}
    }
}

/// Send once: words in a QR code; too big, over the Wi-Fi; else Android's share sheet.
fn send_once(win: &WalletWindow, phone: &dyn AppPhone, title: &str, text: &str) {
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

fn wire_dialogs(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_dialog_back, || {
        let d = win.get_dialog();
        if d == 13 {
            othersync::code_closed();
        }
        if d == 5 {
            let was = st.borrow_mut().confirming.take();
            othersync::cancelled(was.as_deref());
        }
        if d == 1 {
            st.borrow_mut().choosing = None;
        }
        if d == 12 {
            st.borrow_mut().sheet = None;
        }
        win.set_dialog(0);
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
        let what = std::mem::take(&mut s.text_for);
        text_done(&win, &mut s, phone.as_ref(), &what, &text);
    });
    on!(win, st, phone, on_text_cancelled, || {
        let mut s = st.borrow_mut();
        let what = std::mem::take(&mut s.text_for);
        if what == "form_new_group" {
            adding::show_form(&win, &s, phone.as_ref());
        }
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
        adding::time_picked(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_tp_other_pressed, || {
        let _ = (&st, &phone);
    });
    on!(win, st, phone, on_dp_stepped, |p, by| {
        let mut s = st.borrow_mut();
        s.pdate.step(p, by);
        show_date(&win, &s);
    });
    on!(win, st, phone, on_dp_use, || {
        let mut s = st.borrow_mut();
        adding::date_picked(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_sh_place, |i| {
        let mut s = st.borrow_mut();
        if let Some(sheet) = s.sheet.as_mut() {
            if let Some(p) = sheet.place_rows().get(usize::try_from(i).unwrap_or(0)) {
                sheet.set_place(p.place);
            }
        }
        screens::show_sheet(&win, &s);
    });
    on!(win, st, phone, on_sh_right, |row, right| {
        let mut s = st.borrow_mut();
        if let Some(sheet) = s.sheet.as_mut() {
            sheet.set_right(usize::try_from(row).unwrap_or(0), right);
        }
        screens::show_sheet(&win, &s);
    });
    on!(win, st, phone, on_sh_done, || {
        let mut s = st.borrow_mut();
        win.set_dialog(0);
        screens::sheet_done(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_so_another_way, || {
        // the pairing code's Done: the code stops working
        if othersync::code_closed() {
            win.set_dialog(0);
            return;
        }
        win.set_dialog(0);
        let s = st.borrow();
        let text = {
            let t = s.t();
            s.card
                .as_deref()
                .and_then(|id| t.store.get(id))
                .and_then(wallet::share::words_text)
        };
        if let Some(text) = text {
            phone.share_text(&w("w_share"), &text);
        }
    });
    on!(win, st, phone, on_so_closed, || {
        othersync::code_closed();
    });
    on!(win, st, phone, on_pick_done, |data, settings, _format| {
        let mut s = st.borrow_mut();
        win.set_dialog(0);
        if let Some(f) = s.importing.take() {
            adding::import_picked(&win, &mut s, phone.as_ref(), f, data, settings);
        }
    });
    on!(win, st, phone, on_pw_done, |text| {
        let mut s = st.borrow_mut();
        let what = s.pass_for.clone();
        if what == "folder_pw" {
            if text.trim().is_empty() {
                return;
            }
            win.set_dialog(0);
            othersync::folder_password(&win, &s, phone.as_ref(), &text);
        } else if what == "backup_password" {
            if text.trim().is_empty() {
                return;
            }
            win.set_dialog(0);
            let r = phone.set_backup_password(Some(&text));
            say(
                &win,
                Some(r.map(|_| w("plenty_settings_saved")).unwrap_or_else(|e| e)),
            );
            show_settings(&win, &s, phone.as_ref());
        } else if what == "file" {
            let Some(f) = s.locked_file.take() else {
                return;
            };
            win.set_dialog(0);
            adding::bring_file(&win, &mut s, phone.as_ref(), f, Some(text.to_string()));
        } else if what == "catima" {
            win.set_dialog(0);
            adding::export_go(
                &win,
                &mut s,
                phone.as_ref(),
                Some(text.to_string()).filter(|p| !p.is_empty()),
            );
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
        if s.pass_for == "catima" {
            adding::export_go(&win, &mut s, phone.as_ref(), None);
        }
        s.locked_file = None;
    });
}

/// Transfer between devices' copy: to a file, or through the share sheet; locked when a password was given.
fn take_copy(
    win: &WalletWindow,
    st: &Ui,
    phone: &dyn AppPhone,
    kind: &str,
    password: Option<String>,
) {
    let out = {
        let t = st.t();
        wallet_logic::data::export_everything(phone, &t)
    };
    let Some((mut name, mime, plain)) = out else {
        say(win, Some(w("w_nothing_to_export")));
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
        save_then_say(win, phone, &name, &mime, bytes);
    }
}

/// Saves a file where the person picks, then says Saved.
fn save_then_say(win: &WalletWindow, phone: &dyn AppPhone, name: &str, mime: &str, bytes: Vec<u8>) {
    let w3 = win.as_weak();
    phone.save_file(
        name,
        mime,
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

fn show_time(win: &WalletWindow, st: &Ui, phone: &dyn AppPhone) {
    let h24 = st.region(phone).use_24_hour();
    let shown = st.ptime.shown(h24);
    win.set_tp_hour(shown.hour.into());
    win.set_tp_minute(shown.minute.into());
    win.set_tp_h24(h24);
    win.set_tp_pm(shown.pm);
    win.set_tp_words(shown.words.into());
}

fn show_date(win: &WalletWindow, st: &Ui) {
    let shown = st.pdate.shown();
    win.set_dp_day(shown.day.into());
    win.set_dp_month(shown.month.into());
    win.set_dp_year(shown.year.into());
    win.set_dp_words(shown.words.into());
}

/// A line of text given.
fn text_done(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, text: &str) {
    match what {
        "new_group" | "form_new_group" => {
            let made = {
                let mut t = st.t();
                act::new_group(phone, &mut t, text)
            };
            match made {
                Some(g) => {
                    win.set_dialog(0);
                    if what == "form_new_group" {
                        if let Some(f) = st.form.as_mut() {
                            f.form.card.group = g;
                        }
                        adding::show_form(win, st, phone);
                    } else {
                        show_settings(win, st, phone);
                    }
                }
                None => {
                    st.text_for = what.into();
                    win.set_text_problem(w("w_group_name").into());
                }
            }
        }
        "rename_group" => {
            let Some(old) = st.group.take() else { return };
            let done = {
                let mut t = st.t();
                act::rename_group(phone, &mut t, &old, text)
            };
            if done.is_none() {
                st.group = Some(old);
                st.text_for = what.into();
                win.set_text_problem(w("w_group_name").into());
                return;
            }
            win.set_dialog(0);
            show_settings(win, st, phone);
        }
        "gift" => screens::gift_amount(win, st, phone, text),
        _ => win.set_dialog(0),
    }
}

/// A choice made for something of Wallet's.
fn chose_own(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, v: &str) {
    if othersync::chose(win, st, phone, what, v) {
        return;
    }
    if screens::chose(win, st, phone, what, v) {
        return;
    }
    adding::chose(win, st, phone, what, v);
}

fn confirmed(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) {
    if othersync::confirmed(win, st, phone, what) {
        return;
    }
    if screens::confirmed(win, st, phone, what) || adding::confirmed(win, st, phone, what) {
        return;
    }
    match what {
        "ids_phone_only" => {
            {
                let mut t = st.t();
                act::set_unlocked(
                    phone,
                    &mut t,
                    wallet::settings::IDS_PHONE_ONLY,
                    &Value::Bool(true),
                );
            }
            show_settings(win, st, phone);
        }
        "remove_group" => {
            if let Some(g) = st.group.take() {
                let mut t = st.t();
                act::remove_group(phone, &mut t, &g);
            }
            show_settings(win, st, phone);
        }
        "check_now" => {}
        "leave" | "leave_all" => {
            let Some(c) = phone.client() else { return };
            let all = what == "leave_all";
            let k = st.k.clone();
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let r = c.leave(all).map_err(|e| e.message);
                if r.is_ok() {
                    let mut t = kept::lock(&k);
                    wallet_logic::connect::left(&mut t);
                    t.save();
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = weak.upgrade() {
                        win.set_message(
                            r.map(|_| w("plenty_connect_left_keep"))
                                .unwrap_or_else(|e| e)
                                .into(),
                        );
                        win.invoke_tick();
                    }
                });
            });
            phone.every(jobs::SYNC, 0);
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
            t.empty_bin();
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

fn do_action(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, d: plenty_ui::actions::Do) {
    use plenty_ui::actions::{Do, System};
    match d {
        Do::Open(url) => phone.open_link(&url),
        Do::Copy(text) => {
            phone.copy(&text);
            say(win, Some(w("plenty_crash_copied")));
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
        // Help and Send feedback: Plenty Core 0.33.0's own pages
        Do::Help => open_help(win),
        Do::Feedback => {
            win.set_feedback_details(phone.feedback_details().into());
            win.set_feedback_from(win.get_screen());
            win.set_screen(14);
        }
        Do::ResetSettings => {
            {
                // cards stay, and so does the ID card lock (Reset never touches them)
                let mut t = st.t();
                act::reset_settings(phone, &mut t);
            }
            apply_look(win, st);
            phone.secure_screen(st.t().shared.hide_screens);
            show_settings(win, st, phone);
        }
    }
}

fn settings_action(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    row: Option<&Row>,
) {
    if othersync::action(win, st, phone, id) {
        return;
    }
    match id {
        // Transfer between devices' Scan another device's code (joining is Plenty Core's join flow now)
        "move_scan" => {
            let w3 = win.as_weak();
            phone.scan_code(
                &w("plenty_scan_receive_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            win.invoke_file_in(format!("move:{code}").into());
                        }
                    });
                }),
            );
        }
        // What this app sent's Clear this list (Plenty Core 0.33.0's privacy round)
        x if privacy_action(x) => {}
        "sync_now" => {
            st.sync_now = SyncNow::Syncing;
            phone.run_job(jobs::SYNC, true);
        }
        "leave" => confirm(
            win,
            st,
            "leave",
            &w("plenty_connect_leave"),
            &w("plenty_connect_leave_one_confirm").replace("%1$s", &w("plenty_connect")),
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
        "choose_export" => adding::open_export(win, st, phone),
        "choose_import" | "move_from_file" => {
            let w3 = win.as_weak();
            let tag = if id == "move_from_file" {
                "move:"
            } else {
                "import:"
            };
            phone.pick_file(
                "*/*",
                Box::new(move |got| {
                    let Some(got) = got else { return };
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            FILE_IN.with(|f| *f.borrow_mut() = Some(got));
                            win.invoke_file_in(tag.into());
                        }
                    });
                }),
            );
        }
        "move_save" | "move_share" => {
            st.pass_for = format!("copy:{id}");
            ask_password(
                win,
                &w("plenty_protect_title"),
                &w("plenty_protect_body"),
                &w("ok"),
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
                wallet_logic::data::export_everything(phone, &t)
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
            // Plenty Core's words and sizes (0.32.0) with Wallet's own counts between them
            let own: Vec<String> = wallet_logic::data::whats_stored(&st.t())
                .lines()
                .map(str::to_string)
                .collect();
            let (title, body) = plenty_ui::transfer::whats_stored(st.files.as_deref(), &own);
            confirm(win, st, "", &title, &body, &w("ok"), "", false);
        }
        "backup_folder" => {
            let k = st.k.clone();
            let w3 = win.as_weak();
            let phone_every = phone.android().is_empty();
            phone.pick_folder(Box::new(move |tree| {
                let Some(tree) = tree else { return };
                {
                    let mut t = kept::lock(&k);
                    t.own.backup_folder = Some(tree);
                    if t.own.backup_every == "OFF" {
                        t.own.backup_every = "DAILY".into();
                    }
                    t.save_app();
                }
                let _ = phone_every;
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        win.invoke_tick();
                    }
                });
            }));
            phone.every(jobs::BACKUP, 360);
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
                Some(r.map(|_| w("plenty_backups_done")).unwrap_or_else(|e| e)),
            );
        }
        "w_group" => {
            if let Some(g) = row.map(|r| r.title().to_string()) {
                st.group = Some(g);
                menu(
                    win,
                    &[
                        (w("w_rename"), false, false),
                        (w("w_remove_group"), false, true),
                    ],
                    8,
                );
            }
        }
        "w_new_group" => ask_text(
            win,
            st,
            "new_group",
            &w("w_new_group"),
            &w("w_group_name"),
            "",
            &w("w_save"),
            &w("cancel"),
            false,
        ),
        "w_check_now" => screens::check_passes(win, st, phone, None),
        "w_widget_add" => {
            if !phone.add_widget() {
                say(win, Some(w("w_widget_by_hand")));
            }
        }
        // asks Android to add the tile (Android 13 and newer); older phones are told how (Plenty Core 0.33.0)
        "w_tile_add" => {
            let w3 = win.as_weak();
            phone.request_tile(Box::new(move |added| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        match added {
                            Some(true) => say(&win, Some(w("w_tile_added"))),
                            Some(false) => {}
                            None => say(&win, Some(w("w_tile_by_hand"))),
                        }
                    }
                });
            }));
        }
        // Other apps and files' PDF or picture: which one
        pages::OTHER_PICTURE => menu(
            win,
            &[
                (w("w_add_photo"), false, false),
                (w("w_add_pdf"), false, false),
            ],
            11,
        ),
        "w_allow_notifications" | "notifications" => {
            if phone.notifications_allowed() {
                phone.open_system("notifications");
            } else {
                phone.ask("notifications");
            }
        }
        "camera" => {
            if phone.camera_allowed() {
                phone.open_system("app");
            } else {
                phone.ask("camera");
            }
        }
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

fn wire_settings(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_open_settings, || {
        let mut s = st.borrow_mut();
        s.nav = Nav::default();
        show_settings(&win, &s, phone.as_ref());
        win.set_screen(1);
    });
    on!(win, st, phone, on_settings_back, || {
        let mut s = st.borrow_mut();
        if s.nav.back() {
            show_settings(&win, &s, phone.as_ref());
        } else {
            screens::show_main(&win, &mut s, phone.as_ref());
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
            // Transfer between devices' buttons and What's stored (Plenty Core 0.32.0)
            Tapped::Move(m) => {
                settings_action(&win, &mut s, phone.as_ref(), m.id(), Some(row.base()))
            }
            Tapped::Open(url) => phone.open_link(&url),
            // Settings › Plenty Connect's Join Plenty Connect: Plenty Core's one join flow (0.33.0)
            Tapped::Join => open_join(&win, phone.as_ref()),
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
                if key == adding::CARD_COLOUR {
                    adding::colour_picked(&win, &mut s, phone2.as_ref(), c);
                    return;
                }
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
            let ok = {
                let mut t = s.t();
                act::restore(phone.as_ref(), &mut t, &id)
            };
            if !ok {
                say(&win, Some(w("plenty_bin_restore_failed")));
            }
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
            "plenty-wallet-bin.json",
            "application/json",
            text.into_bytes(),
            Box::new(|_| {}),
        );
    });
    // a file or a code handed back from a picker, or a setting after its unlock
    on!(win, st, phone, on_file_in, |tag| {
        let mut s = st.borrow_mut();
        let tag = tag.to_string();
        if tag == "set:" {
            if let Some((key, v)) = LATER_SET.with(|l| l.borrow_mut().take()) {
                {
                    let mut t = s.t();
                    act::set_unlocked(phone.as_ref(), &mut t, &key, &v);
                }
                show_settings(&win, &s, phone.as_ref());
            }
            return;
        }
        if let Some(code) = tag.strip_prefix("move:").filter(|c| !c.is_empty()) {
            // a card sent from a phone nearby (PLENTYWALLET1:), or a Transfer between devices over the Wi-Fi
            if code.starts_with("PLENTYWALLET1:") {
                adding::received(&win, &mut s, phone.as_ref(), code);
                return;
            }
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
                                FILE_IN.with(|f| {
                                    *f.borrow_mut() = Some(Picked {
                                        bytes: got,
                                        ..Picked::default()
                                    })
                                });
                                win.invoke_file_in("move:".into());
                            }
                            Err(e) => win.set_message(e.to_string().into()),
                        }
                    }
                });
            });
            return;
        }
        if adding::file_in(&win, &mut s, phone.as_ref(), &tag)
            || screens::file_in(&win, &mut s, phone.as_ref(), &tag)
        {
            return;
        }
        if let Some(said) = tag.strip_prefix("passes:") {
            {
                let mut t = s.t();
                act::after(phone.as_ref(), &mut t);
            }
            say(&win, Some(said.to_string()));
            refresh(&win, &mut s, phone.as_ref());
            return;
        }
        if tag == "pages:" {
            if let Some((f, pages)) = PAGES_IN.with(|p| p.borrow_mut().take()) {
                adding::pdf_drawn(&win, &mut s, phone.as_ref(), f, pages);
            }
            return;
        }
        let Some(f) = FILE_IN.with(|f| f.borrow_mut().take()) else {
            return;
        };
        match tag.as_str() {
            "import:" => adding::import_file(&win, &mut s, phone.as_ref(), f),
            "move:" | "add:" | "first:" => {
                if tag == "first:" {
                    let mut t = s.t();
                    t.own.welcomed = true;
                    t.save_app();
                }
                adding::bring_file(&win, &mut s, phone.as_ref(), f, None);
                if tag == "first:" {
                    screens::show_main(&win, &mut s, phone.as_ref());
                }
            }
            "picture:" => adding::picture_picked(&win, &mut s, phone.as_ref(), f),
            "front:" | "back:" => adding::photo_picked(&win, &mut s, phone.as_ref(), &tag, f),
            _ => {}
        }
    });
}

fn wire_start(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_fo_start, || {
        let mut s = st.borrow_mut();
        {
            let mut t = s.t();
            t.own.welcomed = true;
            t.save_app();
        }
        screens::show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_fo_backup, || {
        let w3 = win.as_weak();
        phone.pick_file(
            "*/*",
            Box::new(move |got| {
                let Some(got) = got else { return };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        FILE_IN.with(|f| *f.borrow_mut() = Some(got));
                        win.invoke_file_in("first:".into());
                    }
                });
            }),
        );
    });
    on!(win, st, phone, on_fo_join, || {
        let _ = &st;
        open_join(&win, phone.as_ref());
    });
    // Help's More help on the web (the app's page on plentysoftware.org), and Send feedback's Email it and Report
    // on GitHub (Plenty Core 0.33.0)
    on!(win, st, phone, on_help_web, || {
        let app = st.borrow().ctx().app;
        if let Some(plenty_ui::actions::Do::Open(url)) =
            plenty_ui::actions::action("help_web", &app, &phone.android())
        {
            phone.open_link(&url);
        }
    });
    on!(
        win,
        st,
        phone,
        on_feedback_send,
        |email, message, details| {
            let app = st.borrow().ctx().app;
            let form = plenty_ui::feedback::Form::new(&app, &phone.feedback_details());
            let link = if email {
                form.email(message.as_str(), details)
            } else {
                form.github(message.as_str(), details)
            };
            match link {
                Some(l) => phone.open_link(&l),
                None => say(
                    &win,
                    Some(plenty_ui::words::word("plenty_core_feedback_empty").to_string()),
                ),
            }
        }
    );
    on!(win, st, phone, on_fo_link_pressed, || {
        phone.open_link(plenty_ui::first_open::PRIVACY_URL);
    });
    on!(win, st, phone, on_join_back, || {
        let mut s = st.borrow_mut();
        let welcomed = s.t().own.welcomed;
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
            let welcomed = s.t().own.welcomed;
            if welcomed {
                s.nav = Nav::default();
                s.nav.open(ids::CONNECT);
                show_settings(&win, &s, phone.as_ref());
                win.set_screen(1);
            } else {
                {
                    let mut t = s.t();
                    t.own.welcomed = true;
                    t.save_app();
                }
                screens::show_main(&win, &mut s, phone.as_ref());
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
    on!(win, st, phone, on_synced, || {
        let mut s = st.borrow_mut();
        let m = s.t().own.sync_minutes;
        phone.every(jobs::SYNC, m);
        phone.run_job(jobs::SYNC, true);
        if let Some(c) = phone.client() {
            s.people = c.people();
        }
    });
    on!(win, st, phone, on_tick, || {
        if let Ok(mut s) = st.try_borrow_mut() {
            if win.get_menu() == 0 && win.get_dialog() == 0 {
                refresh(&win, &mut s, phone.as_ref());
            }
        }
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
    // leaving the app locks an ID card again; coming back: the lock, everything shown again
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
                    clip_due(&mut s, phone2.as_ref());
                    if win.get_dialog() == 0 && win.get_menu() == 0 {
                        refresh(&win, &mut s, phone2.as_ref());
                    }
                    drop(s);
                    opened_again(&win, &st_life, &phone2);
                } else {
                    if s.unlocked {
                        s.unlocked = false;
                        if win.get_screen() == 3 {
                            screens::show_card(&win, &mut s, phone2.as_ref());
                        }
                    }
                    if !win.get_lock_shown() {
                        let mut t = s.t();
                        t.lock.left(now);
                        t.save_app();
                    }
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
