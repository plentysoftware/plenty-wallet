//! Add to your wallet (its own screen), the scanner, pictures and PDF tickets, files handed in or picked, New card
//! and Edit card with Save pinned at the bottom, and Choose what to export (handover §5.5, §5.6, §9).

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use wallet::data::Format;
use wallet::record::{Card, Incoming, CARD, COLOURS, ID, PASS};
use wallet::views;
use wallet_logic::act::{self, Form, Saved};
use wallet_logic::data::Brought;
use wallet_logic::{count, fill, w};

use crate::{
    ask_password, ask_text, barcode_image, choose, confirm, menu, on, say, strings, tx, AppPhone,
    PagePicture, Picked, Tick, Ui, WalletWindow, FILE_IN, PAGES_IN,
};

/// The colour wheel's key, told apart from Make it yours's colours.
pub(crate) const CARD_COLOUR: &str = "w_card_colour";

/// New card or Edit card.
pub(crate) struct FormSt {
    pub(crate) form: Form,
    start: Form,
    /// The barcode follows the number ("· guessed").
    guessed: bool,
    /// "Found the barcode on the photo".
    found: bool,
    /// After Save: back to the card's screen (Edit card) or the new card.
    from_card: bool,
}

/// Choose what to export.
pub(crate) struct ExportSt {
    format: Format,
    /// The cards listed, by id, and which are ticked.
    ids: Vec<String>,
    ticked: Vec<String>,
    settings: bool,
    /// Your Plenty Connect details (0.20.4's tick, back in 0.22.0): joined, the household and the sync interval.
    connect: bool,
}

thread_local! {
    static SCANNED: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

// ---------------------------------------------------------------- Add to your wallet

/// Add to your wallet: From the card, From a file.
pub(crate) fn open_add(win: &WalletWindow, st: &mut Ui) {
    use plenty_ui::settings::make::{chooser_row, section};
    let page = plenty_ui::settings::make::page(
        "w_add",
        &w("w_add_title"),
        "",
        vec![
            section(
                Some(&w("w_from_the_card")),
                vec![
                    chooser_row(&w("w_add_scan"), &w("w_add_scan_info"), "scan", "add_scan"),
                    chooser_row(
                        &w("w_add_photo"),
                        &w("w_add_photo_info"),
                        "photo",
                        "add_photo",
                    ),
                    chooser_row(
                        &w("w_add_type"),
                        &w("w_add_type_info"),
                        "keyboard",
                        "add_type",
                    ),
                    chooser_row(&w("w_add_gift"), &w("w_add_gift_info"), "gift", "add_gift"),
                    chooser_row(&w("w_add_id"), &w("w_add_id_info"), "id", "add_id"),
                ],
            ),
            section(
                Some(&w("w_from_a_file")),
                vec![
                    chooser_row(
                        &w("w_add_pass"),
                        &w("w_add_pass_info"),
                        "ticket",
                        "add_pass",
                    ),
                    chooser_row(&w("w_add_pdf"), &w("w_add_pdf_info"), "file", "add_pdf"),
                    chooser_row(
                        &w("w_add_other_app"),
                        &w("w_add_other_app_info"),
                        "import",
                        "add_other",
                    ),
                ],
            ),
        ],
    );
    win.set_add_title(w("w_add_title").into());
    win.set_add_sections(crate::settings_sections(&page));
    win.set_add_note(w("w_add_share_hint").into());
    win.set_add_message(SharedString::new());
    st.scan_back_add = false;
    win.set_screen(4);
}

fn add_row(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, s: i32, r: i32) {
    match (s, r) {
        (0, 0) => scan(win, st, phone, false),
        (0, 1) => pick(win, phone, "image/*", "picture:"),
        (0, 2) => {
            let c = Card::new("", phone.now());
            open_form(win, st, phone, None, Some(Incoming::bare(c)));
        }
        (0, 3) => scan(win, st, phone, true),
        (0, 4) => {
            let mut c = Card::new("", phone.now());
            c.kind = ID.into();
            c.format = wallet::record::NO_BARCODE.into();
            open_form(win, st, phone, None, Some(Incoming::bare(c)));
        }
        (1, 0) => pick(win, phone, "*/*", "add:"),
        (1, 1) => pick(win, phone, "application/pdf", "add:"),
        (1, 2) => pick(win, phone, "*/*", "add:"),
        _ => {}
    }
}

pub(crate) fn pick(win: &WalletWindow, phone: &dyn AppPhone, mime: &str, tag: &'static str) {
    let w3 = win.as_weak();
    phone.pick_file(
        mime,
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

/// Words shared to Wallet (a card's number copied from a message or a page): New card with that number and the
/// barcode guessed from it, as 0.20.4 did (under 300 letters; anything longer isn't a number).
pub(crate) fn new_with_number(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, words: &str) {
    let words = words.trim();
    if words.is_empty() || words.chars().count() >= 300 {
        return;
    }
    let mut c = Card::new("", phone.now());
    c.number = words.to_string();
    c.format = wallet::barcode::guess(words);
    open_form(win, st, phone, None, Some(Incoming::bare(c)));
}

/// Take a photo with the phone's camera app; it comes back as a picked picture would. The camera permission is asked
/// for first (Android refuses the camera app to an app that has the permission in its list but not allowed).
fn take_photo(win: &WalletWindow, phone: &dyn AppPhone, tag: &'static str) {
    if !phone.camera_allowed() {
        phone.ask("camera");
        return;
    }
    let w3 = win.as_weak();
    phone.take_photo(Box::new(move |got| {
        let Some(bytes) = got else { return };
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = w3.upgrade() {
                FILE_IN.with(|f| {
                    *f.borrow_mut() = Some(Picked {
                        bytes,
                        name: "photo.jpg".into(),
                        mime: "image/jpeg".into(),
                        address: String::new(),
                    })
                });
                win.invoke_file_in(tag.into());
            }
        });
    }));
}

/// Scan the barcode (the Add a card shortcut too): the camera, then New card with the number and format.
pub(crate) fn scan(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, gift: bool) {
    st.gift = gift;
    if !phone.camera_allowed() {
        phone.ask("camera");
    }
    let w3 = win.as_weak();
    phone.scan_barcode(
        &w("w_scan_prompt"),
        Box::new(move |got| {
            let Some(got) = got else { return };
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w3.upgrade() {
                    SCANNED.with(|s| *s.borrow_mut() = Some(got));
                    win.invoke_file_in("scanned:".into());
                }
            });
        }),
    );
}

/// A barcode scanned: a card sent from a phone nearby comes straight in; anything else starts New card.
fn scanned(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((format, text)) = SCANNED.with(|s| s.borrow_mut().take()) else {
        return;
    };
    if text.starts_with(wallet::share::SEND_PREFIX) {
        received(win, st, phone, &text);
        return;
    }
    // the Scan button beside New card's or Edit card's number: the number and its barcode go into the form
    if win.get_screen() == 6 {
        form_from_screen(win, st);
        if let Some(f) = st.form.as_mut() {
            f.form.card.number = text;
            f.form.card.format = wallet::barcode::normalise(&format);
            f.guessed = false;
        }
        show_form(win, st, phone);
        return;
    }
    let mut c = Card::new("", phone.now());
    c.number = text;
    c.format = wallet::barcode::normalise(&format);
    let gift = st.gift;
    open_form(win, st, phone, None, Some(Incoming::bare(c)));
    if gift {
        ask_text(
            win,
            st,
            "gift",
            &w("w_gift_how_much"),
            &w("w_balance"),
            "",
            &w("w_save"),
            &w("w_later"),
            true,
        );
        win.set_text_hint(w("w_gift_how_much_text").into());
    }
}

/// A card sent from a phone nearby (`PLENTYWALLET1:`): added, never an ID card.
pub(crate) fn received(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    let cards = wallet::share::read_send_text(text, 30 * 1024 * 1024, phone.now());
    let said = match cards {
        Some(list) if !list.is_empty() => {
            let n = {
                let mut t = st.t();
                act::add(phone, &mut t, list)
            };
            wallet::import::added_words(n).unwrap_or_else(|| w("w_already_have"))
        }
        _ => w("plenty_move_not_understood"),
    };
    crate::screens::show_main(win, st, phone);
    say(win, Some(said));
}

/// A picture picked (From a photo or screenshot): its barcodes found; several: Which barcode?; none: No barcode
/// found.
pub(crate) fn picture_picked(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, f: Picked) {
    win.set_add_message(w("w_looking").into());
    let found = find_in_picture(&f.bytes);
    win.set_add_message(SharedString::new());
    let name = Some(f.name.clone()).filter(|n| !n.is_empty());
    match found.len() {
        0 => {
            confirm(
                win,
                st,
                "",
                &w("w_no_barcode_title"),
                &w("w_no_barcode_text"),
                &w("ok"),
                "",
                false,
            );
        }
        1 => {
            let list = wallet_logic::data::picture(&found, name.as_deref(), phone.now());
            if let Some(i) = list.into_iter().next() {
                open_form(win, st, phone, None, Some(i));
            }
        }
        _ => {
            st.found = found.clone();
            st.found_name = name;
            let options = found
                .iter()
                .enumerate()
                .map(|(i, x)| (i.to_string(), x.row()))
                .collect();
            choose(win, st, "which", &w("w_which_barcode"), options, "0");
        }
    }
}

fn find_in_picture(bytes: &[u8]) -> Vec<wallet::barcode::Found> {
    let Ok(p) = plenty_ui::picture::decode(
        bytes,
        &plenty_ui::picture::Read {
            max_side: 2400,
            upright: true,
        },
    ) else {
        return Vec::new();
    };
    wallet::barcode::find(&p.pixels, p.width as usize, p.height as usize)
}

/// Brings a file in (Add, Choose what to import, a file handed in, Transfer between devices): every kind, read by
/// what's in it; a locked one asks for its password; a PDF has its pages drawn; a picture has its barcodes found.
pub(crate) fn bring_file(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    f: Picked,
    password: Option<String>,
) {
    let got = {
        let mut t = st.t();
        wallet_logic::data::bring_in(
            phone,
            &mut t,
            &f.bytes,
            Some(f.name.as_str()).filter(|n| !n.is_empty()),
            Some(f.mime.as_str()).filter(|m| !m.is_empty()),
            password.as_deref(),
        )
    };
    match got {
        Brought::Added(_, said) => {
            crate::apply_look(win, st);
            if win.get_screen() == 1 {
                crate::show_settings(win, st, phone);
            } else {
                crate::screens::show_main(win, st, phone);
            }
            say(win, Some(said));
        }
        Brought::NeedsPassword(wrong) => {
            st.locked_file = Some(f);
            st.pass_for = "file".into();
            ask_password(
                win,
                &wallet::import::Problem::password_title(wrong),
                &w("w_password_text"),
                &w("w_import"),
            );
            if wrong {
                win.set_pw_problem(w("w_password_wrong").into());
            }
        }
        Brought::Pdf => {
            if f.address.is_empty() {
                say(win, Some(w("w_cant_open")));
                return;
            }
            win.set_add_message(w("w_preparing").into());
            say(win, Some(w("w_preparing")));
            let w3 = win.as_weak();
            let address = f.address.clone();
            phone.pdf_pages(
                &address,
                1400,
                Box::new(move |r| {
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(win) = w3.upgrade() else { return };
                        match r {
                            Ok(pages) => {
                                PAGES_IN.with(|p| *p.borrow_mut() = Some((f, pages)));
                                win.invoke_file_in("pages:".into());
                            }
                            Err(e) => win.set_message(e.into()),
                        }
                    });
                }),
            );
        }
        Brought::Image => picture_picked(win, st, phone, f),
        Brought::Problem(said) => say(win, Some(said)),
    }
}

/// A PDF's pages drawn: every ticket in it, each with its page.
pub(crate) fn pdf_drawn(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    f: Picked,
    pages: Vec<PagePicture>,
) {
    let found: Vec<(Vec<wallet::barcode::Found>, Option<Vec<u8>>)> = pages
        .into_iter()
        .map(|(wd, ht, px)| {
            let codes = wallet::barcode::find(&px, wd as usize, ht as usize);
            let picture = if codes.is_empty() {
                None
            } else {
                plenty_ui::picture::Picture::from_argb(wd, ht, px)
                    .and_then(|p| p.fitted(1600).to_jpeg(85).ok())
            };
            (codes, picture)
        })
        .collect();
    let got = {
        let mut t = st.t();
        wallet_logic::data::tickets(
            phone,
            &mut t,
            &found,
            Some(f.name.as_str()).filter(|n| !n.is_empty()),
        )
    };
    crate::screens::show_main(win, st, phone);
    match got {
        Brought::Added(_, said) | Brought::Problem(said) => say(win, Some(said)),
        _ => {}
    }
}

/// Choose what to import: whatever kind of file it is, read and brought in (a Plenty Core file with its settings
/// too).
pub(crate) fn import_file(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, f: Picked) {
    bring_file(win, st, phone, f, None);
}

/// The data-and-settings choice made for a file (kept for Plenty Core's import dialog).
pub(crate) fn import_picked(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    f: Picked,
    _data: bool,
    _settings: bool,
) {
    bring_file(win, st, phone, f, None);
}

// ---------------------------------------------------------------- New card, Edit card

/// Opens New card (`new`: what's filled in already) or Edit card (`edit`).
pub(crate) fn open_form(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    edit: Option<Card>,
    new: Option<Incoming>,
) {
    let editing = edit.is_some();
    let form = match (edit, new) {
        (Some(c), _) => Form {
            card: c,
            editing: true,
            ..Form::default()
        },
        (None, Some(i)) => Form {
            card: i.card,
            front: i.front,
            back: i.back,
            pass: i.pass,
            editing: false,
        },
        (None, None) => Form {
            card: Card::new("", phone.now()),
            ..Form::default()
        },
    };
    let guessed = !editing && form.card.number.is_empty();
    phone.private_keyboard(true);
    st.form = Some(FormSt {
        start: form.clone(),
        form,
        guessed,
        found: false,
        from_card: editing,
    });
    win.set_fm_asking(false);
    win.set_fm_message(SharedString::new());
    show_form(win, st, phone);
    win.set_screen(6);
}

fn colour_words(i: usize) -> String {
    fill("w_colour_n", &[&(i + 1).to_string()])
}

/// The form on screen.
pub(crate) fn show_form(win: &WalletWindow, st: &Ui, phone: &dyn AppPhone) {
    let Some(f) = &st.form else { return };
    let c = &f.form.card;
    let r = st.wr(phone);
    let (name_label, name_hint) = views::name_field(c);
    win.set_fm_title(
        w(if f.form.editing {
            "w_edit_card"
        } else {
            "w_new_card"
        })
        .into(),
    );
    win.set_fm_is_id(c.is_id());
    win.set_fm_is_pass(c.is_pass());
    win.set_fm_pass_file(!c.pass.is_empty());
    win.set_fm_kind_label(w("w_f_kind").into());
    win.set_fm_kind(c.kind_words().into());
    win.set_fm_scan(w("w_add_scan").into());
    win.set_fm_editing(f.form.editing);
    win.set_fm_name_label(name_label.into());
    win.set_fm_name_hint(name_hint.into());
    win.set_fm_name(c.name.clone().into());
    win.set_fm_name_problem(SharedString::new());
    win.set_fm_s_barcode(w("w_s_barcode").into());
    win.set_fm_number_label(w("w_f_number").into());
    win.set_fm_number_hint(w("w_f_number_hint").into());
    win.set_fm_number(c.number.clone().into());
    win.set_fm_format_label(w("w_f_format").into());
    win.set_fm_format(views::format_row(c, f.guessed).into());
    win.set_fm_shown_label(w("w_f_shown").into());
    win.set_fm_shown_hint(w("w_f_shown_hint").into());
    win.set_fm_shown(c.shown.clone().into());
    let preview = barcode_image(&c.number, &c.format);
    win.set_fm_has_preview(preview.is_some());
    win.set_fm_preview(preview.unwrap_or_default());
    win.set_fm_s_colour(w("w_s_colour").into());
    win.set_fm_colours(ModelRc::new(VecModel::from(
        COLOURS
            .iter()
            .map(|x| {
                let a = u32::from_ne_bytes(x.to_ne_bytes());
                slint::Color::from_argb_u8(0xFF, (a >> 16) as u8, (a >> 8) as u8, a as u8)
            })
            .collect::<Vec<_>>(),
    )));
    win.set_fm_colours_spoken(strings((0..COLOURS.len()).map(colour_words).collect()));
    win.set_fm_colour(
        COLOURS
            .iter()
            .position(|x| *x == c.colour)
            .map(|i| i as i32)
            .unwrap_or(-1),
    );
    win.set_fm_colour_wheel(tx("plenty_core_colour_wheel", "Another colour").into());
    win.set_fm_s_group(w("w_s_details").into());
    win.set_fm_group_label(w("w_f_group").into());
    win.set_fm_group(
        if c.group.is_empty() {
            w("w_no_group")
        } else {
            c.group.clone()
        }
        .into(),
    );
    win.set_fm_balance_label(w("w_balance").into());
    win.set_fm_balance(c.balance.clone().into());
    win.set_fm_unit_label(w("w_f_unit").into());
    win.set_fm_unit(views::unit_words(&c.unit).into());
    win.set_fm_s_dates(w("w_s_dates").into());
    win.set_fm_from_label(w("w_valid_from").into());
    win.set_fm_from(date_words(c.from, &r).into());
    win.set_fm_expiry_label(w("w_expires").into());
    win.set_fm_expiry(date_words(c.expiry, &r).into());
    win.set_fm_when_label(w("w_when").into());
    win.set_fm_when(
        c.when_at
            .map(|at| wallet::format::when_text(at, phone.now(), &r))
            .unwrap_or_else(|| w("w_not_set"))
            .into(),
    );
    win.set_fm_where_label(w("w_where").into());
    win.set_fm_where_hint(w("w_f_where_hint").into());
    win.set_fm_where(c.where_.clone().into());
    win.set_fm_s_photos(w("w_s_photos").into());
    win.set_fm_front_label(w("w_front").into());
    win.set_fm_back_label(tx("w_back_photo", "Back").into());
    let has = |kept: &str, new: &Option<Vec<u8>>| match new {
        Some(b) => !b.is_empty(),
        None => !kept.is_empty(),
    };
    win.set_fm_front(
        w(if has(&c.front, &f.form.front) {
            "w_photo_change"
        } else {
            "w_photo_add"
        })
        .into(),
    );
    win.set_fm_back(
        w(if has(&c.back, &f.form.back) {
            "w_photo_change"
        } else {
            "w_photo_add"
        })
        .into(),
    );
    win.set_fm_found(
        if f.found {
            w("w_found_on_photo")
        } else {
            String::new()
        }
        .into(),
    );
    win.set_fm_notes_label(w("w_notes").into());
    win.set_fm_notes_hint(w("w_f_note_hint").into());
    win.set_fm_notes(c.note.clone().into());
    win.set_fm_s_sharing(w("w_s_sharing").into());
    win.set_fm_where_kept_label(w("w_where_kept").into());
    let shared_words = plenty_ui::share::label(Some(&c.share), |id| {
        st.people
            .iter()
            .find(|(p, _)| p == id)
            .map(|(_, n)| n.clone())
    });
    win.set_fm_where_kept(views::where_kept(c, &shared_words).into());
    win.set_fm_who_label(w("w_household_off").into());
    win.set_fm_who(shared_words.into());
    win.set_fm_id_line(st.t().settings.id_line().into());
    win.set_fm_delete(w("w_delete").into());
}

fn date_words(at: Option<i64>, r: &wallet::format::Region) -> String {
    at.map(|a| wallet::format::date(a, r))
        .unwrap_or_else(|| w("w_not_set"))
}

/// What's typed, into the form.
fn form_from_screen(win: &WalletWindow, st: &mut Ui) {
    let Some(f) = st.form.as_mut() else { return };
    let c = &mut f.form.card;
    c.name = win.get_fm_name().to_string();
    c.number = win.get_fm_number().trim().to_string();
    c.shown = win.get_fm_shown().to_string();
    c.balance = win.get_fm_balance().trim().to_string();
    c.where_ = win.get_fm_where().to_string();
    c.note = win.get_fm_notes().to_string();
    if let Some(col) = usize::try_from(win.get_fm_colour())
        .ok()
        .and_then(|i| COLOURS.get(i))
    {
        c.colour = *col;
    }
}

fn changed(st: &Ui) -> bool {
    st.form.as_ref().is_some_and(|f| f.form != f.start)
}

fn close_form(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    phone.private_keyboard(false);
    let back_to = st
        .form
        .take()
        .filter(|f| f.from_card)
        .map(|f| f.form.card.id);
    match back_to {
        Some(id) => crate::screens::open_card(win, st, phone, &id),
        None => crate::screens::show_main(win, st, phone),
    }
}

fn save(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    form_from_screen(win, st);
    let Some(f) = st.form.as_ref() else { return };
    let form = f.form.clone();
    let saved = {
        let mut t = st.t();
        act::save_form(phone, &mut t, form)
    };
    match saved {
        Saved::Done(id) => {
            st.form = None;
            phone.private_keyboard(false);
            crate::screens::open_card(win, st, phone, &id);
        }
        Saved::NeedsName => {
            win.set_fm_name_problem(w("w_needs_name").into());
            win.set_fm_message(w("w_needs_name").into());
        }
        Saved::CantDraw => {
            let label = st
                .form
                .as_ref()
                .map(|f| wallet::barcode::label(&f.form.card.format))
                .unwrap_or_default();
            confirm(
                win,
                st,
                "use_code128",
                &w("w_cant_draw_title"),
                &fill("w_cant_draw", &[&label]),
                &w("w_use_code128"),
                &w("cancel"),
                false,
            );
        }
        Saved::AlreadyThere => win.set_fm_message(w("w_already_have").into()),
    }
}

fn form_row(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) {
    form_from_screen(win, st);
    let Some(c) = st.form.as_ref().map(|f| f.form.card.clone()) else {
        return;
    };
    match what {
        "format" => {
            let options = wallet::barcode::FORMATS
                .iter()
                .map(|(code, word)| ((*code).to_string(), w(word)))
                .collect();
            choose(win, st, "format", &w("w_f_format"), options, &c.format);
        }
        "group" => {
            let mut options = vec![(String::new(), w("w_no_group"))];
            let groups = {
                let t = st.t();
                t.store.groups(&t.settings.groups)
            };
            options.extend(groups.into_iter().map(|g| (g.clone(), g)));
            options.push(("\u{0}new".into(), w("w_new_group")));
            choose(win, st, "group", &w("w_f_group"), options, &c.group);
        }
        "scan" => scan(win, st, phone, false),
        "kind" => {
            let options = [CARD, PASS, ID]
                .iter()
                .map(|k| {
                    let mut x = c.clone();
                    x.kind = (*k).to_string();
                    ((*k).to_string(), x.kind_words())
                })
                .collect();
            choose(win, st, "kind", &w("w_f_kind"), options, &c.kind);
        }
        "unit" => {
            let home = st.t().region(phone).currency;
            let options = views::units(&home)
                .into_iter()
                .map(|u| (u.clone(), views::unit_words(&u)))
                .collect();
            choose(win, st, "unit", &w("w_f_unit"), options, &c.unit);
        }
        "from" | "expiry" | "when" => {
            let at = match what {
                "from" => c.from,
                "expiry" => c.expiry,
                _ => c.when_at,
            }
            .unwrap_or_else(|| phone.now());
            let z = jiff::Timestamp::from_millisecond(at)
                .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
                .to_zoned(wallet_logic::phone::tz(phone));
            st.pdate =
                plenty_ui::pick::Date::new(i32::from(z.year()), z.month() as u32, z.day() as u32);
            st.ptime = plenty_ui::pick::Time::new(z.hour() as u32, z.minute() as u32);
            st.date_for = what.into();
            win.set_dp_title(
                w(match what {
                    "from" => "w_valid_from",
                    "expiry" => "w_expires",
                    _ => "w_when",
                })
                .into(),
            );
            crate::show_date(win, st);
            win.set_dialog(21);
        }
        "front" | "back" => {
            st.date_for = what.into();
            // Take a photo with the phone's camera app (Plenty Core's Pick::Photo), or choose one
            let mut items = vec![
                (w("w_photo_take"), false, false),
                (w("w_photo_choose"), false, false),
            ];
            let has = if what == "front" {
                !c.front.is_empty()
            } else {
                !c.back.is_empty()
            };
            if has {
                items.push((w("w_clear"), false, true));
            }
            menu(win, &items, 9);
        }
        "wheel" => crate::open_colour(
            win,
            &w("w_s_colour"),
            CARD_COLOUR,
            &COLOURS
                .iter()
                .map(|x| u32::from_ne_bytes(x.to_ne_bytes()))
                .collect::<Vec<_>>(),
            u32::from_ne_bytes(c.colour.to_ne_bytes()),
        ),
        "where_kept" | "who" => crate::screens::open_sheet_for_form(win, st, phone),
        "delete" => {
            let id = c.id.clone();
            st.form = None;
            let d = {
                let mut t = st.t();
                act::delete(phone, &mut t, &[id])
            };
            st.undo = d.bin_ids;
            crate::screens::leave_card(win, st, phone);
            if d.count > 0 {
                win.set_message(tx("plenty_core_moved_to_bin", "Moved to the bin").into());
                win.set_can_undo(!st.undo.is_empty());
            }
        }
        _ => {}
    }
}

/// The colour wheel's colour, for the card.
pub(crate) fn colour_picked(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, c: u32) {
    if let Some(f) = st.form.as_mut() {
        f.form.card.colour = i32::from_ne_bytes((c | 0xFF00_0000).to_ne_bytes());
    }
    show_form(win, st, phone);
}

pub(crate) fn date_picked(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let (y, m, d) = (st.pdate.year, st.pdate.month, st.pdate.day);
    let Ok(day) = jiff::civil::Date::new(
        i16::try_from(y).unwrap_or(2026),
        i8::try_from(m).unwrap_or(1),
        i8::try_from(d).unwrap_or(1),
    ) else {
        return;
    };
    let tz = wallet_logic::phone::tz(phone);
    let what = st.date_for.clone();
    if what == "when" {
        // a pass's day, then its time
        win.set_tp_title(w("w_when").into());
        win.set_tp_other(SharedString::new());
        crate::show_time(win, st, phone);
        win.set_dialog(20);
        return;
    }
    let at = wallet::format::start_of(day, &tz);
    if let Some(f) = st.form.as_mut() {
        match what.as_str() {
            "from" => f.form.card.from = at,
            _ => f.form.card.expiry = at,
        }
    }
    show_form(win, st, phone);
}

pub(crate) fn time_picked(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let (y, m, d) = (st.pdate.year, st.pdate.month, st.pdate.day);
    let at = jiff::civil::DateTime::new(
        i16::try_from(y).unwrap_or(2026),
        i8::try_from(m).unwrap_or(1),
        i8::try_from(d).unwrap_or(1),
        i8::try_from(st.ptime.hour).unwrap_or(9),
        i8::try_from(st.ptime.minute).unwrap_or(0),
        0,
        0,
    )
    .ok()
    .and_then(|dt| dt.to_zoned(wallet_logic::phone::tz(phone)).ok())
    .map(|z| z.timestamp().as_millisecond());
    if let Some(f) = st.form.as_mut() {
        f.form.card.when_at = at;
    }
    show_form(win, st, phone);
}

/// A photo picked for the front or back: made smaller, and a barcode on it fills in the number when there's none.
pub(crate) fn photo_picked(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    tag: &str,
    f: Picked,
) {
    let jpeg = plenty_ui::picture::decode(
        &f.bytes,
        &plenty_ui::picture::Read {
            max_side: 2000,
            upright: true,
        },
    )
    .ok()
    .and_then(|p| p.to_jpeg(85).ok());
    let Some(jpeg) = jpeg else {
        say(win, Some(w("w_cant_open")));
        return;
    };
    let found = find_in_picture(&f.bytes);
    if let Some(fs) = st.form.as_mut() {
        if tag == "front:" {
            fs.form.front = Some(jpeg);
        } else {
            fs.form.back = Some(jpeg);
        }
        if fs.form.card.number.is_empty() {
            if let Some(code) = found.first() {
                fs.form.card.number = code.text.clone();
                fs.form.card.format = code.format.clone();
                fs.found = true;
                fs.guessed = false;
            }
        }
    }
    show_form(win, st, phone);
}

/// The menus: 9 a photo's (Choose a picture, Clear).
pub(crate) fn menu_picked(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    which: i32,
    i: usize,
) {
    if which != 9 {
        return;
    }
    let what = st.date_for.clone();
    let tag = if what == "front" { "front:" } else { "back:" };
    if i == 0 {
        take_photo(win, phone, tag);
    } else if i == 1 {
        pick(win, phone, "image/*", tag);
    } else {
        if let Some(f) = st.form.as_mut() {
            if what == "front" {
                f.form.front = Some(Vec::new());
            } else {
                f.form.back = Some(Vec::new());
            }
        }
        show_form(win, st, phone);
    }
}

/// A choice made for the form, or Which barcode?.
pub(crate) fn chose(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, v: &str) {
    match what {
        "which" => {
            let i: usize = v.parse().unwrap_or(0);
            let found: Vec<wallet::barcode::Found> = st.found.get(i).cloned().into_iter().collect();
            let name = st.found_name.take();
            st.found.clear();
            let list = wallet_logic::data::picture(&found, name.as_deref(), phone.now());
            if let Some(inc) = list.into_iter().next() {
                open_form(win, st, phone, None, Some(inc));
            }
        }
        "format" => {
            if let Some(f) = st.form.as_mut() {
                f.form.card.format = v.to_string();
                f.guessed = false;
            }
            show_form(win, st, phone);
        }
        "group" => {
            if v == "\u{0}new" {
                ask_text(
                    win,
                    st,
                    "form_new_group",
                    &w("w_new_group"),
                    &w("w_group_name"),
                    "",
                    &w("w_save"),
                    &w("cancel"),
                    false,
                );
                return;
            }
            if let Some(f) = st.form.as_mut() {
                f.form.card.group = v.to_string();
            }
            show_form(win, st, phone);
        }
        "unit" => {
            if let Some(f) = st.form.as_mut() {
                f.form.card.unit = v.to_string();
            }
            show_form(win, st, phone);
        }
        // Kind (0.20.4's chips): an ID card is never shared, so it's kept private
        "kind" => {
            if let Some(f) = st.form.as_mut() {
                f.form.card.kind = v.to_string();
                if f.form.card.is_id() {
                    f.form.card.share = "private".into();
                }
            }
            show_form(win, st, phone);
        }
        "export_format" => {}
        _ => {}
    }
}

pub(crate) fn confirmed(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "use_code128" => {
            if let Some(f) = st.form.as_mut() {
                f.form.card.format = "CODE_128".into();
                f.guessed = false;
            }
            show_form(win, st, phone);
        }
        "export_go_now" => export_start(win, st, phone),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- Choose what to export

/// Choose what to export: the kind of file, then tick what goes in.
pub(crate) fn open_export(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let (ids, ticked) = {
        let t = st.t();
        let all = t.store.all();
        let mine: Vec<&Card> = all.iter().copied().filter(|c| c.is_mine()).collect();
        (
            mine.iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
            wallet::data::ticked_at_first(&mine, t.settings.ids_phone_only),
        )
    };
    st.export = Some(ExportSt {
        format: Format::Plenty,
        ids,
        ticked,
        settings: false,
        connect: false,
    });
    win.set_ex_format(0);
    show_export(win, st, phone);
    win.set_screen(10);
}

fn show_export(win: &WalletWindow, st: &Ui, phone: &dyn AppPhone) {
    let Some(e) = &st.export else { return };
    let t = st.t();
    win.set_ex_title(w("w_export_pick_title").into());
    win.set_ex_intro(w("w_export_pick_intro").into());
    win.set_ex_kind_label(w("w_export_as").into());
    win.set_ex_formats(strings(Format::ALL.iter().map(|f| f.words().0).collect()));
    win.set_ex_format_lines(strings(Format::ALL.iter().map(|f| f.words().1).collect()));
    win.set_ex_what_label(w("w_export_what").into());
    win.set_ex_all(w("w_select_all").into());
    win.set_ex_none(w("w_select_none").into());
    let ticks: Vec<Tick> = e
        .ids
        .iter()
        .filter_map(|id| t.store.get(id))
        .map(|c| {
            let why = wallet::data::why_not(c, e.format, !c.pass.is_empty() && t.has_file(&c.pass));
            let line = why.clone().unwrap_or_else(|| {
                if wallet::data::id_opt_in(c, t.settings.ids_phone_only) {
                    w("w_export_id_opt_in")
                } else {
                    views::face_line(c)
                }
            });
            Tick {
                name: c.name.clone().into(),
                line: line.into(),
                on: why.is_none() && e.ticked.contains(&c.id),
                enabled: why.is_none(),
            }
        })
        .collect();
    let n = ticks.iter().filter(|x| x.on).count();
    win.set_ex_ticks(ModelRc::new(VecModel::from(ticks)));
    let plenty = e.format == Format::Plenty;
    win.set_ex_show_also(plenty);
    win.set_ex_also_label(w("w_export_also").into());
    win.set_ex_settings_label(w("w_export_settings").into());
    win.set_ex_settings_line(w("w_export_settings_info").into());
    win.set_ex_settings(e.settings);
    win.set_ex_connect_label(w("w_export_connect").into());
    win.set_ex_connect_line(w("w_export_connect_info").into());
    // only when this phone is joined: the details tell the other phone to join the same household
    let joined = phone.client().is_some_and(|c| c.is_joined());
    win.set_ex_show_connect(plenty && joined);
    win.set_ex_connect(e.connect && joined);
    win.set_ex_warn(
        if wallet::data::warn_unlocked(e.format, phone.has_backup_password()) {
            w("w_export_unlocked_text")
        } else {
            String::new()
        }
        .into(),
    );
    let (label, can) = wallet::data::button(
        n,
        e.format,
        plenty && e.settings,
        plenty && e.connect && joined,
    );
    win.set_ex_button(label.into());
    win.set_ex_can(can);
}

/// The ticked cards that can go in this kind of file.
fn ticked_cards(st: &Ui) -> Vec<String> {
    let Some(e) = &st.export else {
        return Vec::new();
    };
    let t = st.t();
    e.ticked
        .iter()
        .filter(|id| {
            t.store.get(id).is_some_and(|c| {
                wallet::data::why_not(c, e.format, !c.pass.is_empty() && t.has_file(&c.pass))
                    .is_none()
            })
        })
        .cloned()
        .collect()
}

/// Export: an ID card asks for the unlock first; Catima asks for its optional password.
fn export_ask(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(format) = st.export.as_ref().map(|e| e.format) else {
        return;
    };
    if format == Format::Catima {
        st.pass_for = "catima".into();
        ask_password(
            win,
            &w("w_password_optional"),
            &w("w_catima_password_text"),
            &w("w_export"),
        );
        win.set_pw_cancel(tx("plenty_protect_skip", "Skip").into());
        return;
    }
    export_go(win, st, phone, None);
}

fn export_start(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let ids = ticked_cards(st);
    let any_id = {
        let t = st.t();
        ids.iter().filter_map(|id| t.store.get(id)).any(Card::is_id)
    };
    if any_id {
        let w3 = win.as_weak();
        phone.unlock(
            &w("w_unlock_title"),
            &w("w_kind_id_plural"),
            Box::new(move |a| {
                if a != 1 {
                    return;
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        win.invoke_file_in("export:".into());
                    }
                });
            }),
        );
        return;
    }
    export_ask(win, st, phone);
}

/// Makes the file and saves it where the person picks.
pub(crate) fn export_go(
    win: &WalletWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    catima_password: Option<String>,
) {
    let ids = ticked_cards(st);
    let Some((format, settings, connect)) = st
        .export
        .as_ref()
        .map(|e| (e.format, e.settings, e.connect))
    else {
        return;
    };
    // connect.json as Plenty Core's Export everything reads it (`everything::connect_after`): joined, the household
    // and the sync interval, never the keys
    let connect = phone
        .client()
        .filter(|c| connect && format == Format::Plenty && c.is_joined())
        .map(|c| {
            serde_json::json!({
                "joined": true,
                "house": c.server_name().unwrap_or_default(),
                "interval": st.t().own.sync_minutes,
            })
            .to_string()
            .into_bytes()
        });
    let out = {
        let t = st.t();
        wallet_logic::data::export(
            phone,
            &t,
            format,
            &ids,
            settings && format == Format::Plenty,
            connect,
            catima_password.as_deref(),
        )
    };
    match out {
        Some((name, mime, bytes)) => crate::save_then_say(win, phone, &name, &mime, bytes),
        None => say(win, Some(w("w_nothing_to_export"))),
    }
}

pub(crate) fn wire(win: &WalletWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_add_tapped, || {
        let mut s = st.borrow_mut();
        open_add(&win, &mut s);
        let _ = &phone;
    });
    on!(win, st, phone, on_add_back, || {
        let mut s = st.borrow_mut();
        crate::screens::show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_add_row, |sec, r| {
        let mut s = st.borrow_mut();
        add_row(&win, &mut s, phone.as_ref(), sec, r);
    });
    on!(win, st, phone, on_form_back, || {
        let mut s = st.borrow_mut();
        form_from_screen(&win, &mut s);
        if changed(&s) {
            win.set_fm_asking(true);
        } else {
            close_form(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_form_thrown, || {
        let mut s = st.borrow_mut();
        win.set_fm_asking(false);
        close_form(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_form_save, || {
        let mut s = st.borrow_mut();
        save(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_form_row, |what| {
        let mut s = st.borrow_mut();
        form_row(&win, &mut s, phone.as_ref(), &what);
    });
    on!(win, st, phone, on_form_number_edited, |t| {
        let mut s = st.borrow_mut();
        if let Some(f) = s.form.as_mut() {
            f.form.card.number = t.trim().to_string();
            if f.guessed {
                f.form.card.format = wallet::barcode::guess(&f.form.card.number);
            }
            let c = f.form.card.clone();
            let guessed = f.guessed;
            win.set_fm_format(views::format_row(&c, guessed).into());
            let preview = barcode_image(&c.number, &c.format);
            win.set_fm_has_preview(preview.is_some());
            win.set_fm_preview(preview.unwrap_or_default());
        }
        let _ = &phone;
    });
    // Choose what to export
    on!(win, st, phone, on_ex_back, || {
        let mut s = st.borrow_mut();
        s.export = None;
        crate::show_settings(&win, &s, phone.as_ref());
        win.set_screen(1);
    });
    on!(win, st, phone, on_ex_format_chosen, |i| {
        let mut s = st.borrow_mut();
        if let Some(e) = s.export.as_mut() {
            e.format = Format::ALL
                .get(usize::try_from(i).unwrap_or(0))
                .copied()
                .unwrap_or(Format::Plenty);
        }
        show_export(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ex_ticked, |i, on| {
        let mut s = st.borrow_mut();
        if let Some(e) = s.export.as_mut() {
            if let Some(id) = e.ids.get(usize::try_from(i).unwrap_or(usize::MAX)).cloned() {
                e.ticked.retain(|x| *x != id);
                if on {
                    e.ticked.push(id);
                }
            }
        }
        show_export(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ex_select, |all| {
        let mut s = st.borrow_mut();
        if let Some(e) = s.export.as_mut() {
            e.ticked = if all { e.ids.clone() } else { Vec::new() };
        }
        show_export(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ex_extras, || {
        let mut s = st.borrow_mut();
        let on = win.get_ex_settings();
        let connect = win.get_ex_connect();
        if let Some(e) = s.export.as_mut() {
            e.settings = on;
            e.connect = connect;
        }
        show_export(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_ex_go, || {
        let mut s = st.borrow_mut();
        let warn = s
            .export
            .as_ref()
            .is_some_and(|e| wallet::data::warn_unlocked(e.format, phone.has_backup_password()));
        if warn {
            confirm(
                &win,
                &mut s,
                "export_go_now",
                &w("w_export_unlocked_title"),
                &w("w_export_unlocked_text"),
                &w("w_export"),
                &w("cancel"),
                false,
            );
            return;
        }
        export_start(&win, &mut s, phone.as_ref());
    });
    let _ = count;
    let _ = PASS;
}

/// The two steps that come back through `file_in`: a scan, and an export after its unlock.
pub(crate) fn file_in(win: &WalletWindow, st: &mut Ui, phone: &dyn AppPhone, tag: &str) -> bool {
    match tag {
        "scanned:" => scanned(win, st, phone),
        "export:" => export_ask(win, st, phone),
        _ => return false,
    }
    true
}
