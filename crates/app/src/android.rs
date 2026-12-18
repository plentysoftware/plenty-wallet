//! On Android: the app's start, the shell's hooks (reminders, the widget, the family door, background jobs) and the
//! phone's side of [`wallet_logic::phone::Phone`] and [`crate::AppPhone`], all through Plenty Core's shell.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use plenty_shell::phone::Phone as ShellPhone;
use plenty_shell::remind::Reminder;
use plenty_sync::calendar_bridge::Zone as _;
use plenty_sync::{AppInfo, Client, SystemClock};
use wallet_logic::phone::{jobs, Note, Phone};

use crate::kept;
use crate::{Picked, WalletWindow};

/// The background job that draws the widget again.
const WIDGETS_JOB: &str = "widgets";
/// The widget's class (0.20.4's name, so placed widgets stay).
const WIDGET_CLASS: &str = "org.plentysoftware.wallet.WalletWidget";
/// The most read from one file handed in or picked (a .pkpasses bundle's limit).
const MAX_FILE: u64 = 200 * 1024 * 1024;
/// The most pages of a PDF read for tickets.
const MAX_PAGES: usize = 40;

/// The app is on the screen now.
static OPEN: AtomicBool = AtomicBool::new(false);
/// Plenty Connect's client, made once.
static CLIENT: OnceLock<Option<Arc<Client>>> = OnceLock::new();

fn now() -> i64 {
    crate::now_ms()
}

/// The client: its details in a plenty-store in the app's own folder (`connect`), signing with the Keystore key
/// 0.20.4 made (`plenty-connect-wallet`), the same install and phone group as 0.20.4, so a joined phone stays joined.
fn client(p: &ShellPhone) -> Option<Arc<Client>> {
    CLIENT
        .get_or_init(|| {
            let files = p.files()?;
            let store = Arc::new(plenty_store::Store::open(&files.join("connect")).ok()?);
            // 0.20.4's join details come across once (the takeover read them)
            let k = kept::kept(Some(&files), now());
            {
                let mut t = kept::lock(&k);
                if !t.old_connect.is_empty() {
                    let old = std::mem::take(&mut t.old_connect);
                    let n = plenty_sync::client::take_over(store.as_ref(), &old).unwrap_or(0);
                    p.log(&format!("connect: took over {n} details"));
                    t.save_app();
                }
            }
            let key = plenty_shell::android::KeystoreKey::for_phone(
                p,
                &plenty_shell::key_alias(wallet_logic::APP),
            )
            .ok()?;
            let info = AppInfo {
                app: wallet_logic::APP.into(),
                version: wallet_logic::VERSION.into(),
                group: plenty_shell::phone::group(p),
                install: plenty_shell::phone::install(p),
            };
            Some(Arc::new(Client::new(
                info,
                Arc::new(plenty_sync::http::UreqHttp::new()),
                Arc::new(key),
                store,
                Arc::new(SystemClock),
            )))
        })
        .clone()
}

/// The shell's phone, as Wallet's screens and hooks ask of it (a hook's is handed to it; the app may not be open).
struct Android<'a>(&'a ShellPhone);
use Android as Hook;

impl Phone for Android<'_> {
    fn now(&self) -> i64 {
        now()
    }
    fn zone(&self) -> String {
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn phone_24(&self) -> Option<bool> {
        Some(plenty_shell::phone::uses_24_hour(self.0))
    }
    fn files(&self) -> Option<PathBuf> {
        self.0.files()
    }
    fn plan_reminders(&self, list: &[Reminder]) -> Result<(), String> {
        plenty_shell::remind::plan(self.0, list)
    }
    fn make_channel(&self, id: &str, name: &str, loud: bool) {
        let _ = plenty_shell::notify::channel(self.0, id, name, loud);
    }
    fn notify(&self, n: &Note) {
        let _ = plenty_shell::notify::show(
            self.0,
            &plenty_shell::notify::Note {
                id: n.id,
                channel: n.channel.clone(),
                title: n.title.clone(),
                text: n.text.clone(),
                actions: Vec::new(),
            },
        );
    }
    fn notifications_allowed(&self) -> bool {
        plenty_shell::notify::allowed(self.0)
    }
    fn widgets_changed(&self) {
        // drawn by a background job, never here: drawing asks the widget hook, which reads what's kept, and the
        // caller may hold it (a deadlock on this thread)
        let _ = plenty_shell::background::schedule(
            self.0,
            WIDGETS_JOB,
            plenty_shell::background::When::Once(0),
            false,
        );
    }
    fn set_shortcuts(&self, list: &[plenty_shell::shortcut::Shortcut]) {
        let _ = plenty_shell::shortcut::set(self.0, list);
    }
    fn set_tile(&self, line: &str) {
        let _ = plenty_shell::widget::set_tile(self.0, line);
    }
    fn run_job(&self, job: &str, network: bool) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(0),
            network,
        );
    }
    fn run_later(&self, job: &str, secs: i64) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(secs.max(0)),
            false,
        );
    }
    fn every(&self, job: &str, minutes: i64) {
        if minutes > 0 {
            let _ = plenty_shell::background::schedule(
                self.0,
                &format!("{job}_every"),
                plenty_shell::background::When::Every(minutes.max(15)),
                job != jobs::BACKUP,
            );
        }
    }
    fn on_wifi(&self) -> bool {
        // Pass updates' "On Wi-Fi": Wi-Fi or another connection that isn't metered (before 0.22.0 any connection)
        plenty_shell::media::unmetered(self.0)
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
}

fn backup_into(
    p: &ShellPhone,
    tree: &str,
    bytes: &[u8],
    name: &str,
    local: &str,
    keep: usize,
) -> Result<(), String> {
    use plenty_sync::phone::folder::Folder;
    let folder = plenty_shell::files::TreeFolder::new(p, tree);
    let password = plenty_shell::secret::backup_password(p);
    plenty_backup::schedule::run(
        bytes,
        "wallet",
        name,
        local,
        password.as_deref(),
        keep,
        |n| folder.write(None, n),
        || {
            folder
                .list(None)
                .map(|l| l.into_iter().map(|f| f.name).collect())
        },
        |n| folder.remove(None, n),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// A picked or handed-in file, read with the limit.
fn read_picked(p: &ShellPhone, address: &str) -> Option<Picked> {
    let bytes = plenty_shell::files::read(p, address).ok()?;
    if bytes.len() as u64 > MAX_FILE {
        return None;
    }
    let name = plenty_shell::files::display_name(p, address)
        .unwrap_or_else(|| plenty_shell::inbound::name_from_address(address));
    Some(Picked {
        bytes,
        name,
        mime: String::new(),
        address: address.to_string(),
    })
}

impl crate::AppPhone for Android<'static> {
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn copy_sensitive(&self, text: &str) {
        let _ = plenty_shell::files::copy_sensitive(self.0, "Plenty Wallet", text);
    }
    fn clear_copied(&self) -> bool {
        !matches!(
            plenty_shell::files::clear_copied(self.0),
            plenty_shell::files::Cleared::Later
        )
    }
    fn genuine(&self) -> Option<bool> {
        plenty_shell::privacy_round::genuine(self.0)
    }
    fn join_host(
        &self,
        syncs: Vec<String>,
        join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
    ) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        let p: &'static ShellPhone = self.0;
        Some(Rc::new(
            plenty_shell::join::ShellJoin::new(
                p,
                &wallet_logic::w("app_name"),
                move || client(p).is_some_and(|c| c.is_joined() && !c.needs_rejoin()),
                join,
            )
            .with_syncs(syncs),
        ))
    }
    fn feedback_details(&self) -> String {
        let a = plenty_shell::crash::about(self.0);
        plenty_ui::feedback::details(
            &a.name,
            Some(&a.version),
            None,
            &a.android,
            a.api,
            &a.maker,
            &a.model,
        )
    }
    fn request_tile(&self, then: Box<dyn FnOnce(Option<bool>) + Send>) {
        use plenty_shell::widget::TileAnswer;
        let r = plenty_shell::widget::request_tile(self.0, "", move |a| {
            then(match a {
                TileAnswer::Added | TileAnswer::AlreadyAdded => Some(true),
                TileAnswer::NotAdded => Some(false),
                TileAnswer::Unsupported | TileAnswer::Failed => None,
            })
        });
        let _ = r;
    }
    fn shared_text(&self) -> Option<String> {
        plenty_shell::widget::opened_text(self.0)
    }
    fn new_opening(&self) -> Option<Option<String>> {
        plenty_shell::widget::took_new_intent(self.0).then(|| opened_place(self.0))
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn secure_while(&self, on: bool) {
        let _ = plenty_shell::screen::secure_while(self.0, on);
        // and kept out of a recording or a shared screen (Android 15 and newer: the privacy round)
        let _ = plenty_shell::shield::sensitive(self.0, on);
    }
    fn private_keyboard(&self, on: bool) {
        let _ = plenty_shell::shield::private_keyboard(self.0, on);
    }
    fn full_brightness(&self, on: bool) {
        let _ = plenty_shell::screen::brightness(self.0, on.then_some(1.0));
    }
    fn keep_on(&self, on: bool) {
        let _ = plenty_shell::screen::keep_on(self.0, on);
    }
    fn watch_screenshots(&self) {
        let _ = plenty_shell::files::watch_screenshots(self.0);
    }
    fn screenshot_tried(&self) -> bool {
        plenty_shell::files::screenshot_tried(self.0)
    }
    fn can_notice_screenshots(&self) -> bool {
        plenty_shell::files::can_notice_screenshots(self.0)
    }
    fn first_day(&self, country: Option<&str>) -> Option<i32> {
        plenty_shell::phone::first_day(self.0, country)
    }
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Wallet", text);
    }
    fn share_text(&self, title: &str, words: &str) {
        let _ = plenty_shell::files::share_text(self.0, title, words);
    }
    fn share_file(&self, name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let path = plenty_shell::files::shared_file(self.0, name)
            .ok_or_else(|| wallet_logic::w("plenty_move_failed"))?;
        std::fs::write(&path, bytes).map_err(|_| wallet_logic::w("plenty_move_failed"))?;
        plenty_shell::files::share_file(self.0, &path, mime, "Plenty Wallet")
    }
    fn save_file(
        &self,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let p = self.0;
        let pick = plenty_shell::files::Pick::Create(mime.into(), name.into());
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(
                got.is_some_and(|address| plenty_shell::files::write(p, &address, &bytes).is_ok()),
            );
        });
    }
    fn pick_file(&self, mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        let p = self.0;
        // a photo only through Android's photo picker, never the file picker, whose Recents shows people's own file
        // names (Plenty Core 0.32.0)
        let pick = if mime.starts_with("image/") {
            plenty_shell::files::Pick::Image
        } else {
            plenty_shell::files::Pick::Open(mime.into())
        };
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(got.and_then(|address| read_picked(p, &address)));
        });
    }
    fn take_photo(&self, then: crate::GotFile) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Photo, move |got| {
            let bytes = got.as_deref().and_then(|path| {
                let b = std::fs::read(path).ok();
                let _ = std::fs::remove_file(path);
                b
            });
            then(bytes.filter(|b| !b.is_empty() && b.len() as u64 <= MAX_FILE));
        });
    }
    fn pick_folder(&self, then: crate::GotText) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Folder, then);
    }
    fn scan_code(&self, prompt: &str, then: crate::GotText) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Code(prompt.into()),
            then,
        );
    }
    fn scan_barcode(&self, prompt: &str, then: crate::GotCode) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Barcode(prompt.into()),
            move |got| {
                then(
                    plenty_shell::scan::Scanned::from_answer(got.as_deref())
                        .map(|s| (s.format, s.text)),
                );
            },
        );
    }
    fn pdf_pages(
        &self,
        address: &str,
        width: u32,
        then: Box<dyn FnOnce(Result<Vec<crate::PagePicture>, String>) + Send>,
    ) {
        let p = self.0;
        let address = address.to_string();
        std::thread::spawn(move || {
            let sizes = match plenty_shell::pdf::sizes(p, &address) {
                Ok(s) => s,
                Err(e) => {
                    then(Err(e.words().to_string()));
                    return;
                }
            };
            let mut out = Vec::new();
            for i in 0..sizes.len().min(MAX_PAGES) {
                match plenty_shell::pdf::page(p, &address, i, width) {
                    Ok(pic) => out.push((pic.width, pic.height, pic.pixels)),
                    Err(e) => {
                        then(Err(e.words().to_string()));
                        return;
                    }
                }
            }
            then(Ok(out));
        });
    }
    fn unlock(&self, title: &str, subtitle: &str, then: Box<dyn FnOnce(i32) + Send>) {
        let r = plenty_shell::biometric::unlock(self.0, title, subtitle, move |a| {
            then(match a {
                plenty_shell::biometric::Unlock::Yes => 1,
                plenty_shell::biometric::Unlock::No => 0,
                plenty_shell::biometric::Unlock::NoLock => -1,
            });
        });
        if r.is_err() {
            self.0.log("unlock: the prompt couldn't open");
        }
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let _ = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(match a {
                plenty_shell::biometric::Answer::Yes => 1,
                plenty_shell::biometric::Answer::No => 0,
                plenty_shell::biometric::Answer::NotHere => -1,
            });
        });
    }
    fn ask(&self, permission: &str) {
        let p = match permission {
            "notifications" => plenty_shell::permission::NOTIFICATIONS,
            "camera" => plenty_shell::permission::CAMERA,
            _ => return,
        };
        let _ = plenty_shell::permission::ask(self.0, &[p]);
    }
    fn camera_allowed(&self) -> bool {
        plenty_shell::permission::has(self.0, plenty_shell::permission::CAMERA)
    }
    fn pin_shortcut(&self, s: &plenty_shell::shortcut::Shortcut) -> bool {
        plenty_shell::shortcut::pin(self.0, s)
    }
    fn add_widget(&self) -> bool {
        plenty_shell::widget::can_pin(self.0)
            && plenty_shell::widget::request_pin(self.0, WIDGET_CLASS)
    }
    fn calendar_chooser(&self, e: &plenty_shell::calendar::NewEvent, title: &str) -> bool {
        plenty_shell::calendar::add_with_chooser(self.0, e, title).is_ok()
    }
    fn calendar_on_server(&self, e: &plenty_sync::calendar_bridge::Event) -> bool {
        let Some(c) = client(self.0).filter(|c| c.is_joined()) else {
            return false;
        };
        let zone = plenty_shell::zone::PhoneZone::new(self.0);
        plenty_sync::calendar_bridge::add(&c, e, &zone, None)
    }
    fn handed(&self) -> Vec<Picked> {
        let all = plenty_shell::inbound::handed(self.0);
        self.0.log(&format!("handed: {} in", all.len()));
        all.into_iter()
            .filter_map(|h| {
                let bytes = match plenty_shell::inbound::read_handed(self.0, &h, MAX_FILE) {
                    Ok(b) => b,
                    Err(_) => {
                        self.0.log("handed: one couldn't be read");
                        return None;
                    }
                };
                Some(Picked {
                    bytes,
                    name: h.name,
                    mime: h.mime,
                    address: h.address,
                })
            })
            .collect()
    }
    fn has_backup_password(&self) -> bool {
        plenty_shell::secret::has_backup_password(self.0)
    }
    fn set_backup_password(&self, password: Option<&str>) -> Result<(), String> {
        plenty_shell::secret::set_backup_password(self.0, password)
    }
    fn backup_into(
        &self,
        tree: &str,
        bytes: &[u8],
        name: &str,
        local: &str,
        keep: usize,
    ) -> Result<(), String> {
        backup_into(self.0, tree, bytes, name, local, keep)
    }
    fn nearby(&self) -> Option<(String, String)> {
        let host = plenty_shell::net::local_address(self.0)?.to_string();
        Some((host, plenty_shell::phone::package(self.0)?))
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn client(&self) -> Option<Arc<Client>> {
        client(self.0)
    }
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        plenty_shell::family::joined_here(self.0)
    }
    fn code_from(&self, package: &str) -> Result<plenty_sync::link::JoinLink, String> {
        let answer = plenty_shell::family::ask(self.0, package, "code", None, None);
        plenty_sync::family::code_from(answer.as_ref())
    }
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        sync_keep(self.0)
    }
    fn other_sync(
        &self,
        listen_ms: i64,
        manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(other_sync_here(p, listen_ms, manual)));
    }
    fn pair(
        &self,
        scanned: Option<String>,
        show: Box<dyn Fn(String) + Send + Sync>,
        check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        stop: Arc<AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        use plenty_sync::phone::runner::{pair_scan, pair_show, PairProblem};
        let p = self.0;
        std::thread::spawn(move || {
            let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
                then(Err(PairProblem::NoWifi));
                return;
            };
            let name = plenty_shell::phone::device_name(p);
            let ask = |n: &str, c: &str| check(n.to_string(), c.to_string());
            let r = match scanned {
                Some(text) => pair_scan(&keep, wallet_logic::APP, &name, &wifi, &text, &ask, &now),
                None => pair_show(
                    &keep,
                    wallet_logic::APP,
                    &name,
                    &wifi,
                    &|l| show(l.to_string()),
                    &ask,
                    &stop,
                    &now,
                ),
            };
            if r.is_ok() {
                p.log("other sync: paired");
            }
            then(r);
        });
    }
    fn pair_offers(
        &self,
        mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_offers(p, &mine)));
    }
    fn pair_used_by(&self, id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_used_by(p, &id)));
    }
    fn unpair_everywhere(&self, id: String) {
        let p = self.0;
        std::thread::spawn(move || plenty_shell::family::unpair_everywhere(p, &id));
    }
    fn stop_folder(&self) {
        if let Some(keep) = sync_keep(self.0) {
            let tree = keep.status().folder;
            let folder = tree
                .as_deref()
                .map(|t| plenty_shell::files::TreeFolder::new(self.0, t));
            plenty_sync::phone::runner::stop_folder(
                &keep,
                wallet_logic::APP,
                folder
                    .as_ref()
                    .map(|f| f as &dyn plenty_sync::phone::folder::Folder),
            );
        }
    }
    fn app_label(&self, package: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, package)
    }
}

/// Other ways to sync's place (0.20.4's `<no-backup>/plenty_sync`, sealed by `plenty_sync_keys`), made once; 0.20.4's
/// status settings (`plenty_connect_othersync`) taken over the first time, so its pairings and folder carry over.
fn sync_keep(p: &ShellPhone) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
    static KEEP: OnceLock<Arc<plenty_sync::phone::keep::Keep>> = OnceLock::new();
    if let Some(k) = KEEP.get() {
        return Some(k.clone());
    }
    let dir = p.no_backup()?.join("plenty_sync");
    let sealer = plenty_shell::secret::KeystoreSealer::sync(p).ok()?;
    let keep = plenty_sync::phone::keep::Keep::new(dir, Box::new(sealer));
    if !keep.has_status() {
        let xml = p
            .files()
            .and_then(|f| {
                f.parent()
                    .map(|d| d.join("shared_prefs/plenty_connect_othersync.xml"))
            })
            .and_then(|f| std::fs::read_to_string(f).ok());
        let prefs: serde_json::Map<String, serde_json::Value> = xml
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default();
        keep.take_over(&prefs);
    }
    Some(KEEP.get_or_init(|| Arc::new(keep)).clone())
}

/// One sync with your other devices and the folder, here and now (a background job, or Sync now's thread).
fn other_sync_here(
    p: &ShellPhone,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let k = kept::kept(p.files().as_deref(), now());
    let open = |tree: &str| -> Option<Box<dyn plenty_sync::phone::folder::Folder + '_>> {
        Some(Box::new(plenty_shell::files::TreeFolder::new(p, tree)))
    };
    let password = || plenty_shell::secret::backup_password(p);
    let name = plenty_shell::phone::device_name(p);
    let joined = client(p).is_some_and(|c| c.is_joined());
    let ran = wallet_logic::devices::run(
        &Hook(p),
        &k,
        &keep,
        &wifi,
        &open,
        &password,
        &name,
        joined,
        listen_ms,
        manual,
    );
    if ran.changed > 0 {
        kept::refresh_ui();
    }
    ran
}

/// Wallet's background jobs: a sync (Plenty Connect, then your other devices and the folder), pass updates, a
/// backup when one is due, and drawing the widget.
fn background_hook(job: &str, p: &ShellPhone) -> bool {
    let files = p.files();
    let k = kept::kept(files.as_deref(), now());
    // offline mode, the proxy and What this app sent hold for a job run without the app open too
    crate::apply_outside(&kept::lock(&k).shared, files.as_deref());
    let phone = Hook(p);
    if job == WIDGETS_JOB {
        let _ = plenty_shell::widget::refresh_all(p);
        return true;
    }
    if job.starts_with(jobs::SYNC) {
        let c = client(p);
        let joined = c.as_ref().is_some_and(|c| c.is_joined());
        if let Some(c) = c.filter(|c| c.is_joined()) {
            kept::sync(&phone, &c, &k);
        }
        if sync_keep(p).is_some_and(|keep| keep.is_set_up(now())) {
            other_sync_here(p, plenty_sync::phone::runner::QUICK_MS, false);
        }
        let due = wallet_logic::data::due(&kept::lock(&k), joined, now());
        if due {
            let _ = crate::back_up(
                &phone,
                client(p),
                &|t, b, n, l, keep| backup_into(p, t, b, n, l, keep),
                &k,
            );
        }
        kept::refresh_ui();
    } else if job.starts_with(jobs::PASSES) {
        let n = wallet_logic::passes::check_all(&phone, &crate::PassHttp, &k, false);
        if n > 0 {
            kept::refresh_ui();
        }
    } else if job.starts_with(jobs::BACKUP) {
        let joined = client(p).is_some_and(|c| c.is_joined());
        let due = wallet_logic::data::due(&kept::lock(&k), joined, now());
        if due {
            let _ = crate::back_up(
                &phone,
                client(p),
                &|t, b, n, l, keep| backup_into(p, t, b, n, l, keep),
                &k,
            );
        }
    } else if job == wallet_logic::devices::JOB {
        other_sync_here(p, plenty_sync::phone::runner::BACKGROUND_MS, false);
        if let Some(keep) = sync_keep(p) {
            let minutes = kept::lock(&k).own.sync_minutes;
            wallet_logic::devices::schedule(&phone, &keep, minutes);
        }
        kept::refresh_ui();
    }
    true
}

/// A button on a notification: Wallet's reminders' Show pass opens the app straight away (a reminder button that
/// opens a place), so nothing comes back here.
fn notification_hook(_action: &str, _note: i32, _p: &ShellPhone) {}

/// The reminder hook: one that came never comes again; plan the next ones.
fn reminder_hook(event: &plenty_shell::remind::Event, p: &ShellPhone) {
    let files = p.files();
    let k = kept::kept(files.as_deref(), now());
    let phone = Hook(p);
    let mut t = kept::lock(&k);
    wallet_logic::remind::event(&phone, &mut t, event);
    drop(t);
    kept::refresh_ui();
}

/// The widget (0.20.4's layout): today's pass first, then the most used cards, never an ID card.
fn widget_hook(
    _widget: i32,
    _tap: Option<&str>,
    p: &ShellPhone,
) -> Option<plenty_shell::widget::WidgetView> {
    let files = p.files();
    let k = kept::kept(files.as_deref(), now());
    let phone = Hook(p);
    let t = kept::lock(&k);
    Some(wallet_logic::widgets::widget(&t, &phone))
}

/// Wallet's family door: other Plenty apps here ask whether it's joined, ask it to sync, for a join code, to join
/// or leave.
struct WalletDoor<'a>(&'a ShellPhone);

impl plenty_sync::family::Door for WalletDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        let c = client(self.0);
        let k = kept::kept(self.0.files().as_deref(), now());
        let t = kept::lock(&k);
        plenty_sync::family::Status {
            joined: c.as_ref().is_some_and(|c| c.is_joined()),
            server: c.as_ref().and_then(|c| c.server_id()),
            house: c.as_ref().and_then(|c| c.server_name()),
            person: c.as_ref().and_then(|c| c.person_name()),
            device: c.as_ref().and_then(|c| c.device_name()),
            last_sync: t.own.last_sync,
            problem: t.own.last_problem.clone(),
            can: Vec::new(),
            group: plenty_shell::phone::group(self.0),
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, resync: bool) {
        if resync {
            let k = kept::kept(self.0.files().as_deref(), now());
            let mut t = kept::lock(&k);
            t.own.since = 0;
            t.save_app();
        }
        Hook(self.0).run_job(jobs::SYNC, true);
    }
    fn code(&self, app: &str) -> Result<Option<String>, String> {
        let c = client(self.0).ok_or_else(|| "not joined".to_string())?;
        let codes = c.join_codes(&[app]).map_err(|e| e.message)?;
        Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l))
    }
    fn join(
        &self,
        link: &plenty_sync::link::JoinLink,
        device: &str,
        interval: Option<i32>,
    ) -> Result<(), String> {
        let c = client(self.0).ok_or_else(|| "no client".to_string())?;
        let name = if device.is_empty() {
            plenty_shell::phone::device_name(self.0)
        } else {
            device.to_string()
        };
        c.join(link, &name, None).map_err(|e| e.message)?;
        if let Some(m) = interval {
            self.interval(m);
        }
        Hook(self.0).run_job(jobs::SYNC, true);
        Ok(())
    }
    fn leave(&self) {
        if let Some(c) = client(self.0) {
            let _ = c.leave(false);
        }
        let k = kept::kept(self.0.files().as_deref(), now());
        let mut t = kept::lock(&k);
        wallet_logic::connect::left(&mut t);
        t.save();
        kept::refresh_ui();
    }
    fn pairings(&self) -> Vec<plenty_sync::family::Pairing> {
        sync_keep(self.0)
            .map(|k| plenty_sync::phone::runner::pairings(&k, now()))
            .unwrap_or_default()
    }
    fn unpair(&self, id: &str) -> bool {
        sync_keep(self.0)
            .and_then(|k| k.remove_pair(id, true, now()))
            .is_some()
    }
    fn interval(&self, minutes: i32) {
        let k = kept::kept(self.0.files().as_deref(), now());
        let mut t = kept::lock(&k);
        t.own.sync_minutes = i64::from(minutes);
        t.save_app();
        Hook(self.0).every(jobs::SYNC, i64::from(minutes));
    }
}

/// Where the app was asked to open: a reminder, the widget, a shortcut or the tile; a plentyconnect://join link (the
/// server's QR code, opened by the camera); Android's app-settings button.
fn opened_place(phone: &ShellPhone) -> Option<String> {
    plenty_shell::widget::opened_at(phone, &[])
        .or_else(|| {
            plenty_shell::widget::opened_link(phone, "plentyconnect")
                .map(|l| format!("{}{l}", crate::JOIN_PLACE))
        })
        .or_else(|| {
            (plenty_shell::widget::opened_action(phone).as_deref()
                == Some(plenty_shell::widget::SETTINGS_ACTION))
            .then(|| crate::SETTINGS_PLACE.to_string())
        })
}

fn door_hook(p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    Some(Box::new(WalletDoor(p)))
}

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    let listened = slint::android::init_with_event_listener(app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        match e {
            PollEvent::Main(MainEvent::Stop) => {
                OPEN.store(false, Ordering::Relaxed);
                crate::lifecycle(false)
            }
            PollEvent::Main(MainEvent::Start) | PollEvent::Main(MainEvent::Resume { .. }) => {
                OPEN.store(true, Ordering::Relaxed);
                crate::lifecycle(true)
            }
            _ => {}
        }
    });
    if listened.is_err() {
        return;
    }
    // the process's phone, given this screen's handle (Android may start the screen again in the same process)
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    OPEN.store(true, Ordering::Relaxed);
    let files = phone.files();
    let opened = opened_place(phone);
    if let Ok(w) = WalletWindow::new() {
        crate::run(&w, files, Rc::new(Android(phone)), opened);
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
    widget: widget_hook,
    reminder: reminder_hook,
}
