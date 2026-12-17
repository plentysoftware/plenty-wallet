//! Bringing files in, Your data and Backups (0.20.4's `WalletImport`, `WalletData` and Plenty Core's pages):
//!
//! - **Bringing in** (Add, Choose what to import, a file handed in): Plenty Wallet's own backup, Catima (with its
//!   password), .pkpass and .pkpasses, PassAndroid, a spreadsheet, a PDF ticket or a picture (the phone draws PDF
//!   pages and reads pictures; the engine finds the barcodes). The kind comes from what's in the file, never its
//!   name. Already there: skipped.
//! - **Choose what to export**: Wallet's own picker (the kind of file, each card, Also put in your settings and your
//!   Plenty Connect details); ID cards only when ticked, after the unlock.
//! - **Export everything**, **Transfer between devices** and **Backups**: the Plenty Wallet backup inside Plenty
//!   Core's file, with settings; an ID card leaves out while "Keep ID cards on this phone only" is on.

use std::io::Cursor;

use plenty_backup::everything::{self, Entry, Info, Part};
use plenty_backup::schedule::{self, Every};
use plenty_store::takeover;
use serde_json::{json, Map, Value};
use wallet::barcode::Found;
use wallet::data::Format;
use wallet::import::{self, Problem};
use wallet::record::{Card, Incoming, Outgoing};

use crate::keep::Wallet;
use crate::phone::Phone;
use crate::w;

/// What bringing a file in came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Brought {
    /// Cards added: how many, and the words ("Added 3 cards", "That's already in your wallet.").
    Added(usize, String),
    /// It has a password: ask for it (wrong: the one given didn't work).
    NeedsPassword(bool),
    /// A PDF: the phone draws its pages, then [`tickets`].
    Pdf,
    /// A picture: the phone reads it, then [`picture`].
    Image,
    /// Words for the problem.
    Problem(String),
}

/// Brings a file in.
pub fn bring_in(
    phone: &dyn Phone,
    t: &mut Wallet,
    bytes: &[u8],
    name: Option<&str>,
    mime: Option<&str>,
    password: Option<&str>,
) -> Brought {
    // Plenty Core's own Export everything file (and a locked one is Plenty Core's to open first)
    let mut data = Vec::new();
    if let Ok(Some(o)) = everything::open(Cursor::new(bytes), &mut data) {
        let mut n = 0;
        let mut said = Vec::new();
        if !data.is_empty() {
            match read(phone, t, &data, Some("wallet.zip"), None, None) {
                Ok(list) => {
                    n = add_brought(phone, t, list, &data);
                    said.extend(import::added_words(n));
                }
                Err(b) => return b,
            }
        }
        if let Some(s) = o
            .files
            .get("settings.json")
            .and_then(|b| serde_json::from_slice::<Value>(b).ok())
        {
            let k = take_settings(phone, t, &s);
            said.push(
                plenty_ui::words::word("plenty_everything_did_settings")
                    .replace("%1$d", &k.to_string()),
            );
        }
        return Brought::Added(n, said.join("\n"));
    }
    if let Ok(v @ Value::Object(_)) = serde_json::from_slice::<Value>(bytes) {
        if v.get("plenty_settings").is_some() {
            let k = take_settings(phone, t, &v);
            return Brought::Added(
                0,
                plenty_ui::words::word("plenty_everything_did_settings")
                    .replace("%1$d", &k.to_string()),
            );
        }
    }
    match read(phone, t, bytes, name, mime, password) {
        Ok(list) => {
            let n = add_brought(phone, t, list, bytes);
            Brought::Added(n, import::added_words(n).unwrap_or_default())
        }
        Err(b) => b,
    }
}

/// A Plenty Wallet backup's files (None: some other kind of file).
fn wallet_backup(bytes: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    if !wallet::zipfile::is_zip(bytes) {
        return None;
    }
    let files = wallet::zipfile::unzip(bytes, wallet::zipfile::BUNDLE_LIMIT, None).ok()?;
    wallet::backup::is_backup(&files).then_some(files)
}

/// The card a bin entry holds, and its JSON.
fn binned_card(data: &str, now: i64) -> Option<(Card, Map<String, Value>)> {
    let Ok(Value::Object(o)) = serde_json::from_str::<Value>(data) else {
        return None;
    };
    Some((Card::from_json(&o, None, now), o))
}

fn same_card(a: &Card, b: &Card) -> bool {
    a.name == b.name && a.number == b.number && a.kind == b.kind
}

/// Adds what a file brought. From a Plenty Wallet backup, a card in this phone's bin stays there (never live
/// again), and the backup's bin goes back to the bin.
fn add_brought(phone: &dyn Phone, t: &mut Wallet, list: Vec<Incoming>, bytes: &[u8]) -> usize {
    let Some(files) = wallet_backup(bytes) else {
        return crate::act::add(phone, t, list);
    };
    let now = phone.now();
    let binned: Vec<Card> = t
        .bin
        .iter()
        .filter_map(|e| binned_card(&e.data, now).map(|(c, _)| c))
        .collect();
    let list: Vec<Incoming> = list
        .into_iter()
        .filter(|i| !binned.iter().any(|b| same_card(b, &i.card)))
        .collect();
    let n = crate::act::add(phone, t, list);
    if bin_back(t, &files, now) > 0 {
        t.save_app();
    }
    n
}

/// The bin for a backup (Declan, 17 December 2026: every app's backup carries the bin): `bin.json` (the entries,
/// as kept) and each binned card's photos and pass as `bin/<name>`, which 0.20.4 and older builds leave out. An ID
/// card stays out while ID cards are kept on this phone only, as it does from the cards.
fn bin_files(t: &Wallet) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut entries = Vec::new();
    for e in &t.bin {
        let Some((c, o)) = binned_card(&e.data, e.at) else {
            continue;
        };
        if c.is_id() && t.settings.ids_phone_only {
            continue;
        }
        for k in ["frontFile", "backFile", "passFile"] {
            let Some(f) = o.get(k).and_then(Value::as_str) else {
                continue;
            };
            if let Some(b) = t.read_bin_file(f) {
                files.push((format!("bin/{f}"), b));
            }
        }
        entries.push(crate::keep::bin_json(e));
    }
    if entries.is_empty() {
        return Vec::new();
    }
    files.insert(
        0,
        (
            "bin.json".into(),
            Value::Array(entries).to_string().into_bytes(),
        ),
    );
    files
}

/// Puts a backup's bin entries back in the bin with the time each was deleted, with their photos and pass: never
/// live, never twice (one with the same id in the bin, or the same card live here, stays out), and not once it has
/// waited 30 days. How many.
fn bin_back(t: &mut Wallet, files: &[(String, Vec<u8>)], now: i64) -> usize {
    let Some(b) = wallet::zipfile::get(files, "bin.json").filter(|_| t.shared.use_bin) else {
        return 0;
    };
    let Ok(entries) = takeover::read_bin(&String::from_utf8_lossy(b)) else {
        return 0;
    };
    let mut n = 0;
    for e in entries {
        let Some((c, o)) = binned_card(&e.data, now) else {
            continue;
        };
        let here = t.bin.iter().any(|h| h.id == e.id);
        let live = t.store.all().iter().any(|i| same_card(i, &c));
        if here || live || e.kind != wallet::store::BIN_KIND || now - e.at >= 30 * 86_400_000 {
            continue;
        }
        for k in ["frontFile", "backFile", "passFile"] {
            let Some(f) = o.get(k).and_then(Value::as_str) else {
                continue;
            };
            if let Some(bytes) = wallet::zipfile::get(files, &format!("bin/{f}")) {
                t.put_bin_file(f, bytes);
            }
        }
        t.bin.push(e);
        n += 1;
    }
    t.bin.sort_by_key(|e| std::cmp::Reverse(e.at));
    n
}

fn read(
    phone: &dyn Phone,
    t: &Wallet,
    bytes: &[u8],
    name: Option<&str>,
    mime: Option<&str>,
    password: Option<&str>,
) -> Result<Vec<Incoming>, Brought> {
    let r = t.region(phone);
    let lang = phone.language();
    let cx = import::Context {
        language: &lang,
        region: &r,
        now: phone.now(),
    };
    import::read(bytes, name, mime, password, &cx).map_err(|p| match p {
        Problem::NeedsPassword { wrong } => Brought::NeedsPassword(wrong),
        Problem::Words(s) => Brought::Problem(s),
        Problem::Pdf => Brought::Pdf,
        Problem::Image => Brought::Image,
    })
}

/// A PDF's tickets, from its pages (the barcodes found on each, and the page as a picture): one pass per ticket,
/// each with its page. Added beside what's here; the words.
pub fn tickets(
    phone: &dyn Phone,
    t: &mut Wallet,
    pages: &[(Vec<Found>, Option<Vec<u8>>)],
    file_name: Option<&str>,
) -> Brought {
    let found = import::tickets_in_pages(pages);
    if found.is_empty() {
        return Brought::Problem(w("w_no_barcode_text"));
    }
    let cards = import::tickets_to_cards(
        &found,
        &import::title(file_name),
        &t.settings.groups,
        phone.now(),
    );
    let n = crate::act::add(phone, t, cards);
    Brought::Added(
        n,
        if n == 0 {
            w("w_already_have")
        } else {
            import::tickets_added_words(n)
        },
    )
}

/// The cards a picture's barcodes make (the first, or the one picked in "Which barcode?"), for New card.
pub fn picture(found: &[Found], file_name: Option<&str>, now: i64) -> Vec<Incoming> {
    import::cards_from_picture(found, file_name, now)
}

/// Settings as a settings file (`plenty_settings`): the shared ones and Wallet's.
pub fn settings_json(t: &Wallet) -> Value {
    let mut o = Map::new();
    o.insert("plenty_settings".into(), json!(1));
    o.insert("app".into(), json!(crate::APP_ID));
    o.insert("Prefs".into(), Value::Object(t.shared.to_prefs()));
    o.insert(
        wallet::settings::FILE.into(),
        Value::Object(t.settings.to_map()),
    );
    Value::Object(o)
}

/// Takes settings from a settings file, a copy from another device or a Transfer: every shared one (but this
/// phone's screenshots and lock) and every Wallet one the rules accept (the ID card settings only turn on).
pub fn take_settings(phone: &dyn Phone, t: &mut Wallet, v: &Value) -> usize {
    let Some(o) = v.as_object() else { return 0 };
    let mut n = 0;
    if let Some(p) = o.get("Prefs").and_then(Value::as_object) {
        for (k, val) in p {
            let value = match val {
                Value::Bool(b) => plenty_ui::settings::Value::Bool(*b),
                Value::Number(x) => plenty_ui::settings::Value::Int(x.as_i64().unwrap_or(0)),
                Value::String(s) => plenty_ui::settings::Value::Text(s.clone()),
                _ => continue,
            };
            if k == "plenty_secure_screen" || k == "plenty_screenshots_asked" {
                continue;
            }
            if t.shared.set(k, &value) {
                n += 1;
            }
        }
    }
    if let Some(m) = o.get(wallet::settings::FILE).and_then(Value::as_object) {
        n += m.len();
        crate::act::apply_settings_file(phone, t, m);
    }
    n
}

/// The cards with their photos and pass, read from the phone, for a file.
pub fn outgoing(t: &Wallet, cards: &[&Card]) -> Vec<Outgoing> {
    cards
        .iter()
        .map(|c| Incoming {
            card: (*c).clone(),
            front: (!c.front.is_empty())
                .then(|| t.read_file(&c.front))
                .flatten(),
            back: (!c.back.is_empty()).then(|| t.read_file(&c.back)).flatten(),
            pass: (!c.pass.is_empty()).then(|| t.read_file(&c.pass)).flatten(),
        })
        .collect()
}

/// Choose what to export: the cards ticked (by id) as this kind of file, and for a Plenty Wallet backup the
/// settings and Plenty Connect details ticked too (as Plenty Core's Export everything). (name, type, bytes), or
/// nothing when nothing could go.
#[allow(clippy::too_many_arguments)]
pub fn export(
    phone: &dyn Phone,
    t: &Wallet,
    format: Format,
    ticked: &[String],
    with_settings: bool,
    connect: Option<Vec<u8>>,
    catima_password: Option<&str>,
) -> Option<(String, String, Vec<u8>)> {
    let all = t.store.all();
    let cards: Vec<&Card> = wallet::data::exported(&all, t.settings.ids_phone_only, Some(ticked))
        .into_iter()
        .filter(|c| {
            wallet::data::why_not(c, format, t.has_file(&c.pass) && !c.pass.is_empty()).is_none()
        })
        .collect();
    let tz = crate::phone::tz(phone);
    let out = outgoing(t, &cards);
    if format != Format::Plenty || (!with_settings && connect.is_none()) {
        if cards.is_empty() {
            return None;
        }
        let bytes = wallet::data::write(format, &out, catima_password, &tz)?;
        return Some((
            wallet::data::file_name(format, &cards, phone.now(), &tz),
            wallet::data::mime(format, cards.len() == 1).into(),
            bytes,
        ));
    }
    everything_file(phone, t, &out, with_settings, connect, false)
}

fn everything_file(
    phone: &dyn Phone,
    t: &Wallet,
    out: &[Outgoing],
    with_settings: bool,
    connect: Option<Vec<u8>>,
    with_bin: bool,
) -> Option<(String, String, Vec<u8>)> {
    let tz = crate::phone::tz(phone);
    let mut parts = Vec::new();
    let bin = if with_bin { bin_files(t) } else { Vec::new() };
    if !out.is_empty() || !bin.is_empty() {
        let data = wallet::backup::write_with(out, bin)?;
        let name = format!(
            "data/{}",
            wallet::data::file_name(Format::Plenty, &[], phone.now(), &tz)
        );
        parts.push(Part::new(
            everything::DATA,
            &[everything::DATA],
            move || Ok(Entry::bytes(&name, data)),
        ));
    }
    if with_settings {
        let settings = settings_json(t).to_string().into_bytes();
        parts.push(Part::new(
            everything::SETTINGS,
            &[everything::SETTINGS],
            move || Ok(Entry::bytes("settings.json", settings)),
        ));
    }
    if let Some(c) = connect {
        parts.push(Part::new(
            everything::CONNECT,
            &[everything::CONNECT],
            move || Ok(Entry::bytes("connect.json", c)),
        ));
    }
    if parts.is_empty() {
        return None;
    }
    let info = Info {
        app: crate::APP_ID.into(),
        app_name: w("app_name"),
        version: Some(crate::VERSION.into()),
        made: phone.now(),
    };
    let mut buf = Cursor::new(Vec::new());
    everything::write(&mut buf, parts, &info).ok()?;
    let day = jiff::Timestamp::from_millisecond(phone.now())
        .map(|ts| ts.to_zoned(tz).strftime("%Y-%m-%d").to_string())
        .unwrap_or_default();
    Some((
        everything::file_name("wallet", &day),
        "application/octet-stream".into(),
        buf.into_inner(),
    ))
}

/// Export everything and Transfer between devices: every card of yours (an ID card left out while it's kept on
/// this phone) and the settings.
pub fn export_everything(phone: &dyn Phone, t: &Wallet) -> Option<(String, String, Vec<u8>)> {
    let all = t.store.all();
    let cards = wallet::data::exported(&all, t.settings.ids_phone_only, None);
    everything_file(phone, t, &outgoing(t, &cards), true, None, true)
}

/// A backup: (name, bytes), the Plenty Wallet backup (`plenty-wallet-YYYY-MM-DD-HHmm.zip`, 0.20.4's), with every
/// card of yours (an ID card left out while it's kept on this phone).
pub fn backup(phone: &dyn Phone, t: &Wallet) -> Option<(String, Vec<u8>)> {
    let all = t.store.all();
    let cards = wallet::data::exported(&all, t.settings.ids_phone_only, None);
    let tz = crate::phone::tz(phone);
    let bytes = wallet::backup::write_with(&outgoing(t, &cards), bin_files(t))?;
    Some((
        wallet::data::file_name(Format::Plenty, &cards, phone.now(), &tz),
        bytes,
    ))
}

/// Backups: how often (OFF, DAILY, WEEKLY).
pub fn every(t: &Wallet) -> Every {
    Every::from_name(&t.own.backup_every)
}

/// How many stay in the folder (Plenty Core's 7 a day or 4 a week, or the person's choice).
pub fn keep(t: &Wallet) -> usize {
    schedule::default_keep(every(t), t.own.backup_keep)
}

/// Whether a scheduled backup is due now: one is set, and there's somewhere for it to go.
pub fn due(t: &Wallet, joined: bool, now_ms: i64) -> bool {
    let somewhere = t.own.backup_folder.is_some() || (joined && t.own.backup_to_connect);
    somewhere && schedule::due(every(t), t.own.backup_last, now_ms)
}

/// Notes how a backup went: its time, or its problem.
pub fn noted(t: &mut Wallet, made: &Result<(), String>, now_ms: i64) {
    match made {
        Ok(()) => {
            t.own.backup_last = now_ms;
            t.own.backup_problem = None;
        }
        Err(e) => t.own.backup_problem = Some(e.clone()),
    }
    t.save_app();
}

/// The Backups page (Plenty Core's).
pub fn backups_page(
    t: &Wallet,
    password: bool,
    joined: bool,
    now_ms: i64,
) -> plenty_ui::settings::Page {
    plenty_ui::settings::backups(&plenty_ui::settings::Backups {
        folder: t.own.backup_folder.as_deref().map(folder_name),
        every: t.own.backup_every.clone(),
        password,
        joined,
        to_connect: t.own.backup_to_connect,
        last: t.own.backup_last,
        now: now_ms,
        problem: t.own.backup_problem.clone(),
        keep: keep(t),
    })
}

/// A picked folder's name from its address (`…/tree/primary%3ADocuments%2FBackups` is "Backups").
pub fn folder_name(tree: &str) -> String {
    let id = tree.rsplit('/').next().unwrap_or(tree);
    let id = id
        .replace("%3A", ":")
        .replace("%2F", "/")
        .replace("%20", " ");
    let name = id.rsplit(['/', ':']).find(|s| !s.is_empty()).unwrap_or("");
    if name.is_empty() || name == "primary" {
        "Phone storage".into()
    } else {
        name.to_string()
    }
}

/// What's stored, for its dialog: cards, passes, ID cards, photos, the bin.
pub fn whats_stored(t: &Wallet) -> String {
    let all = t.store.all();
    let passes = all.iter().filter(|c| c.is_pass()).count();
    let ids = all.iter().filter(|c| c.is_id()).count();
    let photos = all
        .iter()
        .map(|c| usize::from(!c.front.is_empty()) + usize::from(!c.back.is_empty()))
        .sum::<usize>();
    format!(
        "{}\n{} passes and tickets\n{} ID cards\n{} photos\n{} in the recycle bin",
        crate::count("w_n_cards", all.len() as i64),
        passes,
        ids,
        photos,
        t.bin.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use wallet::record::ID;

    #[test]
    fn a_backup_comes_back_and_skips_whats_there() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut c = Card::new("FreshMart", 1);
        c.number = "9300601482214".into();
        c.format = "EAN_13".into();
        t.store.put(c);
        let mut id = Card::new("Licence", 1);
        id.kind = ID.into();
        t.store.put(id);
        let (name, bytes) = backup(&p, &t).unwrap();
        assert!(name.starts_with("plenty-wallet-2026-12-14-"));
        // the same cards again: already there
        let b = bring_in(&p, &mut t, &bytes, Some(&name), None, None);
        assert_eq!(
            b,
            Brought::Added(0, "That's already in your wallet.".into())
        );
        let mut fresh = Wallet::default();
        let b = bring_in(&p, &mut fresh, &bytes, Some(&name), None, None);
        assert!(matches!(b, Brought::Added(2, _)));
        // with ID cards kept on this phone, a backup leaves them out
        t.settings.ids_phone_only = true;
        let (_, bytes) = backup(&p, &t).unwrap();
        let mut other = Wallet::default();
        assert!(matches!(
            bring_in(&p, &mut other, &bytes, None, None, None),
            Brought::Added(1, _)
        ));
    }

    #[test]
    fn the_bin_goes_in_the_backup_and_comes_back_to_the_bin() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut c = Card::new("FreshMart", 1);
        c.number = "9300601482214".into();
        t.store.put(c);
        let gone = Card::new("Library", 1);
        let gone_id = gone.id.clone();
        t.store.put(gone);
        let (_, older) = backup(&p, &t).unwrap();
        let d = crate::act::delete(&p, &mut t, &[gone_id]);
        assert_eq!(d.bin_ids.len(), 1);
        let (_, bytes) = backup(&p, &t).unwrap();
        let mut fresh = Wallet::default();
        let b = bring_in(&p, &mut fresh, &bytes, None, None, None);
        assert!(matches!(b, Brought::Added(1, _)), "{b:?}");
        assert_eq!(fresh.store.all().len(), 1, "the binned one isn't live");
        assert_eq!(fresh.bin.len(), 1, "back in the bin");
        assert_eq!(fresh.bin[0].id, d.bin_ids[0]);
        assert_eq!(fresh.bin[0].at, t.bin[0].at, "with the time it was deleted");
        bring_in(&p, &mut fresh, &bytes, None, None, None);
        assert_eq!(
            (fresh.store.all().len(), fresh.bin.len()),
            (1, 1),
            "never twice"
        );
        // an older backup with it still in leaves it in the bin
        let b = bring_in(&p, &mut t, &older, None, None, None);
        assert!(matches!(b, Brought::Added(0, _)), "{b:?}");
        assert_eq!((t.store.all().len(), t.bin.len()), (1, 1));
    }

    #[test]
    fn export_everything_carries_settings_and_kinds_are_told_apart() {
        let p = Fake::new();
        let mut t = Wallet::default();
        t.store.put(Card::new("Gym", 1));
        t.settings.sort = "name".into();
        let (name, _, bytes) = export_everything(&p, &t).unwrap();
        assert!(name.contains("wallet"));
        let mut other = Wallet::default();
        let b = bring_in(&p, &mut other, &bytes, Some(&name), None, None);
        assert!(matches!(b, Brought::Added(1, _)));
        assert_eq!(other.settings.sort, "name");
        assert_eq!(
            bring_in(&p, &mut other, b"%PDF-1.4 x", Some("t.pdf"), None, None),
            Brought::Pdf
        );
        assert!(matches!(
            bring_in(&p, &mut other, b"nonsense", Some("x.bin"), None, None),
            Brought::Problem(_)
        ));
    }

    #[test]
    fn choose_what_to_export_takes_only_whats_ticked() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut a = Card::new("A", 1);
        a.id = "a".into();
        t.store.put(a);
        let mut b = Card::new("B", 1);
        b.id = "b".into();
        t.store.put(b);
        let (name, mime, bytes) =
            export(&p, &t, Format::Csv, &["a".into()], false, None, None).unwrap();
        assert!(name.ends_with(".csv"));
        assert_eq!(mime, "text/csv");
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\nA,") || text.contains("A,"));
        assert!(!text.contains("\nB,"));
        assert!(export(&p, &t, Format::Pkpass, &["a".into()], false, None, None).is_none());
        assert_eq!(
            folder_name("content://x/tree/primary%3ADocuments%2FBackups"),
            "Backups"
        );
        assert!(whats_stored(&t).starts_with("2 cards"));
    }
}
