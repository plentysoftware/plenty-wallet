//! Bringing anything in (0.20.4's `Sniff` and `WalletImport`): the kind of file from its content (not its name),
//! then its cards and passes, or plain words saying why not. PDF tickets and pictures need the phone to turn pages
//! and pictures into pixels (Android's PDF reader, the picture decoder); the engine then finds the barcodes and
//! makes the tickets.

use crate::barcode::{self, Found};
use crate::catima::{self, CatimaProblem};
use crate::format::Region;
use crate::pkpass;
use crate::record::{self, Card, Incoming};
use crate::words::{fill, w};
use crate::zipfile;
use crate::{backup, sheet};

/// The most a file brought in may be (the family's `PlentyFiles.MAX_BYTES`, 200 MB).
pub const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
/// The most pages of a PDF looked at for tickets.
pub const MAX_PDF_PAGES: usize = 20;

/// What kind of file it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One .pkpass.
    Pass,
    /// A .pkpasses bundle or a PassAndroid export.
    PassBundle,
    /// Plenty Wallet's own backup.
    WalletBackup,
    /// Catima's backup (or its catima.csv).
    Catima,
    /// A spreadsheet.
    Csv,
    /// A PDF (tickets).
    Pdf,
    /// A picture (a barcode).
    Image,
    /// None of these.
    Unknown,
}

/// The kind of file, from its content first (0.20.4's `Sniff.kind`); the name and type only help.
pub fn kind(bytes: &[u8], name: Option<&str>, mime: Option<&str>) -> Kind {
    let n = name.unwrap_or_default().to_lowercase();
    let m = mime.unwrap_or_default().to_lowercase();
    if bytes.len() > 4 && bytes.starts_with(b"%PDF") {
        return Kind::Pdf;
    }
    if m.starts_with("image/")
        || [".png", ".jpg", ".jpeg", ".webp"]
            .iter()
            .any(|e| n.ends_with(e))
    {
        return Kind::Image;
    }
    if zipfile::is_zip(bytes) {
        // a zip whose names can't be read: Catima's locked backup, as 0.20.4 took it
        let Some(names) = zipfile::names(bytes) else {
            return Kind::Catima;
        };
        return if names.iter().any(|x| x == "pass.json") {
            Kind::Pass
        } else if names.iter().any(|x| x == "wallet.json") {
            Kind::WalletBackup
        } else if names.iter().any(|x| x.ends_with("catima.csv")) {
            Kind::Catima
        } else if names
            .iter()
            .any(|x| x.to_lowercase().ends_with(".pkpass") || x.ends_with("/pass.json"))
        {
            Kind::PassBundle
        } else if names.iter().any(|x| x.ends_with(".csv")) {
            Kind::Catima
        } else {
            Kind::Unknown
        };
    }
    let head = pkpass::text(bytes.get(..bytes.len().min(200)).unwrap_or_default());
    let start = head.trim_start();
    if start.starts_with("2\r") || start.starts_with("2\n") {
        return Kind::Catima;
    }
    if n.ends_with(".csv") || m.contains("csv") || start.contains(',') {
        return if start.to_lowercase().starts_with("_id,") || start.contains("store,") {
            Kind::Catima
        } else {
            Kind::Csv
        };
    }
    Kind::Unknown
}

/// Why a file couldn't be brought in, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// It has a password: ask for it ("This backup has a password"), or say the one given didn't work.
    NeedsPassword {
        /// A password was given and didn't work.
        wrong: bool,
    },
    /// Plain words for the dialog ("Can't bring that in").
    Words(String),
    /// A PDF: the phone turns its pages into pictures, then [`tickets_in_pages`].
    Pdf,
    /// A picture: the phone decodes it, then [`barcode::find`] and [`cards_from_picture`].
    Image,
}

impl Problem {
    /// The password dialog's title.
    pub fn password_title(wrong: bool) -> String {
        w(if wrong {
            "w_password_wrong"
        } else {
            "w_password_title"
        })
    }
}

/// What the person and phone settings bring to a file.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    /// The phone's language ("en"), for a pass's translation.
    pub language: &'a str,
    /// Format and the zone.
    pub region: &'a Region,
    /// Now (ms), for cards made.
    pub now: i64,
}

/// The cards and passes in a file: a .pkpass, a .pkpasses bundle or PassAndroid export, our own backup, a Catima
/// backup (with `password` if it has one), or a spreadsheet.
pub fn read(
    bytes: &[u8],
    name: Option<&str>,
    mime: Option<&str>,
    password: Option<&str>,
    cx: &Context,
) -> Result<Vec<Incoming>, Problem> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(Problem::Words(w("w_cant_open")));
    }
    match kind(bytes, name, mime) {
        Kind::Pass => pass_incoming(bytes, cx)
            .map(|i| vec![i])
            .ok_or_else(|| Problem::Words(w("w_cant_open"))),
        Kind::PassBundle => {
            let passes =
                pkpass::split_bundle(bytes).map_err(|_| Problem::Words(w("w_cant_open")))?;
            let cards: Vec<Incoming> = passes.iter().filter_map(|b| pass_incoming(b, cx)).collect();
            if cards.is_empty() {
                Err(Problem::Words(w("w_no_passes")))
            } else {
                Ok(cards)
            }
        }
        Kind::WalletBackup => {
            let files = zipfile::unzip(bytes, MAX_FILE_BYTES, None)
                .map_err(|_| Problem::Words(w("w_cant_open")))?;
            Ok(backup::read(&files, cx.now))
        }
        Kind::Catima => match catima::read(bytes, password, cx.now) {
            Ok(c) if c.is_empty() => Err(Problem::Words(w("w_no_cards_in_file"))),
            Ok(c) => Ok(c),
            Err(CatimaProblem::NeedsPassword) => Err(Problem::NeedsPassword {
                wrong: password.is_some_and(|p| !p.is_empty()),
            }),
            Err(CatimaProblem::NotCatima) => Err(Problem::Words(w("w_no_cards_in_file"))),
        },
        Kind::Csv => {
            let cards = sheet::read(&pkpass::text(bytes), &cx.region.tz, cx.now);
            if cards.is_empty() {
                Err(Problem::Words(w("w_no_cards_in_file")))
            } else {
                Ok(cards)
            }
        }
        Kind::Pdf => Err(Problem::Pdf),
        Kind::Image => Err(Problem::Image),
        Kind::Unknown => Err(Problem::Words(w("w_unknown_file"))),
    }
}

/// One .pkpass as a card with its pass kept.
pub fn pass_incoming(bytes: &[u8], cx: &Context) -> Option<Incoming> {
    let p = pkpass::parse(bytes, cx.language, cx.region).ok()?;
    Some(Incoming {
        card: p.to_card("", cx.now),
        front: None,
        back: None,
        pass: Some(bytes.to_vec()),
    })
}

/// A file's name made into a title: "Cowboys_v_Broncos-tickets.pdf" → "Cowboys v Broncos tickets" (at most 80).
pub fn title(file_name: Option<&str>) -> String {
    let n = file_name.unwrap_or_default();
    let n = n.rsplit('/').next().unwrap_or_default();
    let n = match n.rfind('.') {
        Some(p) => n.get(..p).unwrap_or(n),
        None => n,
    };
    let spaced: String = n
        .chars()
        .map(|c| if c == '_' || c == '-' { ' ' } else { c })
        .collect();
    let one: Vec<&str> = spaced.split_whitespace().collect();
    crate::json::take_utf16(&one.join(" "), 80)
}

/// A picture's name as a card's name, unless it's just what the camera or a screenshot called it.
pub fn picture_name(file_name: Option<&str>) -> String {
    let t = title(file_name);
    let low = t.to_lowercase();
    let camera = [
        "screenshot",
        "img",
        "pxl",
        "image",
        "photo",
        "dsc",
        "signal",
        "whatsapp image",
    ]
    .iter()
    .any(|p| {
        low.strip_prefix(p).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_')
        })
    });
    let digits = !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == ' ');
    if camera || digits || t.is_empty() {
        String::new()
    } else {
        t
    }
}

/// A ticket found in a PDF: its barcode, its page's picture (kept as the pass's front) and the page's number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// Its barcode.
    pub found: Found,
    /// The page as a picture.
    pub page: Option<Vec<u8>>,
    /// The page's number, from 1.
    pub page_number: usize,
}

/// Every ticket in a PDF's pages (each page's barcodes, and its picture): one per barcode, the same barcode twice
/// counted once.
pub fn tickets_in_pages(pages: &[(Vec<Found>, Option<Vec<u8>>)]) -> Vec<Ticket> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (i, (found, picture)) in pages.iter().take(MAX_PDF_PAGES).enumerate() {
        for f in barcode::tickets_on(found) {
            if seen.insert((f.format.clone(), f.text.clone())) {
                out.push(Ticket {
                    found: f,
                    page: picture.clone(),
                    page_number: i + 1,
                });
            }
        }
    }
    out
}

/// "Ticket 2 (page 3)", a row in the PDF's list.
pub fn ticket_row(n: usize, t: &Ticket) -> String {
    fill(
        "w_ticket_pick_row",
        &[&n.to_string(), &t.page_number.to_string()],
    )
}

/// One pass per ticket: "Title", or "Title · 1 of 4" when there are several; in "Tickets" when that group is
/// yours.
pub fn tickets_to_cards(
    tickets: &[Ticket],
    title: &str,
    groups: &[String],
    now: i64,
) -> Vec<Incoming> {
    let base = if title.is_empty() {
        w("w_ticket")
    } else {
        title.to_string()
    };
    let group = groups
        .iter()
        .find(|g| g.eq_ignore_ascii_case("Tickets"))
        .cloned()
        .unwrap_or_default();
    let total = tickets.len().to_string();
    tickets
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let name = if tickets.len() > 1 {
                fill("w_ticket_n_of", &[&base, &(n + 1).to_string(), &total])
            } else {
                base.clone()
            };
            let mut c = Card::new(&name, now);
            c.number = t.found.text.clone();
            c.format = t.found.format.clone();
            c.kind = record::PASS.into();
            c.group = group.clone();
            Incoming {
                card: c,
                front: t.page.clone(),
                back: None,
                pass: None,
            }
        })
        .collect()
}

/// A picture's barcodes as new cards: named from the picture (or "New card"), a pass when it's a 2D code.
pub fn cards_from_picture(found: &[Found], file_name: Option<&str>, now: i64) -> Vec<Incoming> {
    let name = Some(picture_name(file_name))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| w("w_new_card"));
    found
        .iter()
        .map(|f| {
            let mut c = Card::new(&name, now);
            c.number = f.text.clone();
            c.format = f.format.clone();
            c.kind = if barcode::is_two_d(&f.format) {
                record::PASS
            } else {
                record::CARD
            }
            .into();
            Incoming::bare(c)
        })
        .collect()
}

/// What to say after adding: a single card opens; none added: "That's already in your wallet."; else
/// "Added 3 cards".
pub fn added_words(added: usize) -> Option<String> {
    if added == 0 {
        Some(w("w_already_have"))
    } else {
        Some(crate::words::count("w_imported", added as i64))
    }
}

/// "Added 3 tickets".
pub fn tickets_added_words(added: usize) -> String {
    crate::words::count("w_added_tickets", added as i64)
}

/// The zone files read in (for callers that only have a zone).
pub fn context(region: &Region, now: i64) -> Context<'_> {
    Context {
        language: "en",
        region,
        now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cx(r: &Region) -> Context<'_> {
        context(r, 9)
    }

    fn pass(v: serde_json::Value) -> Vec<u8> {
        zipfile::zip(
            &[("pass.json".into(), serde_json::to_vec(&v).unwrap())],
            None,
        )
        .unwrap()
    }

    #[test]
    fn kinds_from_content() {
        assert_eq!(kind(b"%PDF-1.7 ...", Some("x.csv"), None), Kind::Pdf);
        assert_eq!(kind(b"\x89PNG....", None, Some("image/png")), Kind::Image);
        assert_eq!(kind(b"....", Some("Screenshot.JPG"), None), Kind::Image);
        assert_eq!(kind(&pass(json!({})), Some("x.zip"), None), Kind::Pass);
        let z = |n: &str| zipfile::zip(&[(n.into(), b"x".to_vec())], None).unwrap();
        assert_eq!(kind(&z("wallet.json"), None, None), Kind::WalletBackup);
        assert_eq!(kind(&z("backup/catima.csv"), None, None), Kind::Catima);
        assert_eq!(kind(&z("a.PKPASS"), None, None), Kind::PassBundle);
        assert_eq!(kind(&z("p1/pass.json"), None, None), Kind::PassBundle);
        assert_eq!(kind(&z("cards.csv"), None, None), Kind::Catima);
        assert_eq!(kind(&z("x.txt"), None, None), Kind::Unknown);
        assert_eq!(kind(b"PK\x03\x04broken", None, None), Kind::Catima);
        assert_eq!(kind(b"2\r\n\r\n_id", None, None), Kind::Catima);
        assert_eq!(kind(b"_id,store,note", None, None), Kind::Catima);
        assert_eq!(kind(b"Name,Number", None, None), Kind::Csv);
        assert_eq!(kind(b"just words", Some("cards.csv"), None), Kind::Csv);
        assert_eq!(kind(b"just words", None, None), Kind::Unknown);
        assert_eq!(kind(b"", None, None), Kind::Unknown);
    }

    #[test]
    fn reading_files() {
        let r = Region::default();
        let one = pass(
            json!({"eventTicket": {"primaryFields": [{"key": "e", "value": "Home game"}]}, "barcode": {"format": "PKBarcodeFormatQR", "message": "T1"}}),
        );
        let got = read(&one, None, None, None, &cx(&r)).unwrap();
        assert_eq!(
            (got[0].card.name.as_str(), got[0].card.made),
            ("Home game", 9)
        );
        assert_eq!(got[0].pass.as_deref(), Some(&one[..]));
        let bundle = zipfile::zip(
            &[
                ("a.pkpass".into(), one.clone()),
                ("b.pkpass".into(), b"junk".to_vec()),
            ],
            None,
        )
        .unwrap();
        assert_eq!(read(&bundle, None, None, None, &cx(&r)).unwrap().len(), 1);
        let empty = zipfile::zip(&[("a.pkpass".into(), b"junk".to_vec())], None).unwrap();
        assert_eq!(
            read(&empty, None, None, None, &cx(&r)),
            Err(Problem::Words("There are no passes in that file.".into()))
        );
        assert_eq!(
            read(b"Name,Number\n", None, None, None, &cx(&r)),
            Err(Problem::Words("There are no cards in that file.".into()))
        );
        assert_eq!(
            read(b"Name,Number\nGym,1\n", None, None, None, &cx(&r))
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            read(b"%PDF-1", None, None, None, &cx(&r)),
            Err(Problem::Pdf)
        );
        assert_eq!(
            read(b"x", Some("a.png"), None, None, &cx(&r)),
            Err(Problem::Image)
        );
        assert!(
            matches!(read(b"hello", None, None, None, &cx(&r)), Err(Problem::Words(s)) if s.starts_with("Plenty Wallet doesn't know this kind of file"))
        );
        let locked = catima::write(&[Incoming::bare(Card::new("A", 0))], Some("pw")).unwrap();
        assert_eq!(
            read(&locked, None, None, None, &cx(&r)),
            Err(Problem::NeedsPassword { wrong: false })
        );
        assert_eq!(
            read(&locked, None, None, Some("no"), &cx(&r)),
            Err(Problem::NeedsPassword { wrong: true })
        );
        assert_eq!(
            read(&locked, None, None, Some("pw"), &cx(&r))
                .unwrap()
                .len(),
            1
        );
        assert_eq!(Problem::password_title(true), "That password didn't work");
        let b = backup::write(&[Incoming::bare(Card::new("Mine", 0))]).unwrap();
        assert_eq!(
            read(&b, None, None, None, &cx(&r)).unwrap()[0].card.name,
            "Mine"
        );
    }

    #[test]
    fn tickets_and_pictures() {
        assert_eq!(
            title(Some("/x/Cowboys_v_Broncos-tickets.pdf")),
            "Cowboys v Broncos tickets"
        );
        assert_eq!(title(None), "");
        assert_eq!(picture_name(Some("Screenshot_20261214-093000.png")), "");
        assert_eq!(picture_name(Some("PXL_20261214.jpg")), "");
        assert_eq!(picture_name(Some("20261214 093000.jpg")), "");
        assert_eq!(
            picture_name(Some("Imagination library card.jpg")),
            "Imagination library card"
        );
        assert_eq!(picture_name(Some("Gym card.png")), "Gym card");
        let qr = |t: &str| Found {
            text: t.into(),
            format: "QR_CODE".into(),
        };
        let pages = vec![
            (vec![qr("A"), qr("B")], Some(b"P1".to_vec())),
            (vec![], None),
            (
                vec![
                    qr("A"),
                    Found {
                        text: "9".into(),
                        format: "CODE_128".into(),
                    },
                ],
                Some(b"P3".to_vec()),
            ),
        ];
        let t = tickets_in_pages(&pages);
        assert_eq!(t.len(), 2);
        assert_eq!(ticket_row(2, &t[1]), "Ticket 2 (page 1)");
        let cards = tickets_to_cards(&t, "Home game", &["Shopping".into(), "tickets".into()], 0);
        assert_eq!(cards[1].card.name, "Home game · 2 of 2");
        assert_eq!(
            (cards[0].card.kind.as_str(), cards[0].card.group.as_str()),
            ("pass", "tickets")
        );
        assert_eq!(cards[0].front.as_deref(), Some(&b"P1"[..]));
        let solo = tickets_to_cards(&t[..1], "", &[], 0);
        assert_eq!(
            (solo[0].card.name.as_str(), solo[0].card.group.as_str()),
            ("Ticket", "")
        );
        let pic = cards_from_picture(
            &[
                qr("X"),
                Found {
                    text: "1".into(),
                    format: "EAN_13".into(),
                },
            ],
            Some("IMG_1.jpg"),
            0,
        );
        assert_eq!(
            (
                pic[0].card.name.as_str(),
                pic[0].card.kind.as_str(),
                pic[1].card.kind.as_str()
            ),
            ("New card", "pass", "card")
        );
        assert_eq!(
            added_words(0).as_deref(),
            Some("That's already in your wallet.")
        );
        assert_eq!(added_words(3).as_deref(), Some("Added 3 cards"));
        assert_eq!(tickets_added_words(2), "Added 2 tickets");
    }
}
