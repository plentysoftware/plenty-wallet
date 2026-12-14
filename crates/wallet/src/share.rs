//! Sharing a card with someone (0.20.4's `WalletData.sendText`, `plainText` and `CardMenu.share`): Send to a phone
//! nearby (the card, photos and pass as Plenty Wallet's own file inside a QR code starting `PLENTYWALLET1:`), the
//! pass file, a picture of the barcode, or the words. Never an ID card, in any way.

use crate::backup;
use crate::record::{Card, Incoming, Outgoing, PRIVATE};

/// What starts a card sent to a phone nearby.
pub const SEND_PREFIX: &str = "PLENTYWALLET1:";

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base 64 with padding and no line breaks (Android's `Base64.NO_WRAP`).
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                let idx = usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0);
                out.push(char::from(B64.get(idx).copied().unwrap_or(b'A')));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Base 64 read back (padding optional); nothing for anything else.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let t = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(t.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in t.bytes() {
        let v = u32::try_from(B64.iter().position(|b| *b == c)?).ok()?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xFF).ok()?);
        }
    }
    Some(out)
}

/// What Send to a phone nearby sends: the card as Plenty Wallet's own file (who it's shared with, where it's kept
/// and how often it's used left behind), in base 64 after [`SEND_PREFIX`]. Nothing for an ID card.
pub fn send_text(o: &Outgoing) -> Option<String> {
    if o.card.is_id() {
        return None;
    }
    let mut clean = o.card.clone();
    clean.share = PRIVATE.into();
    clean.local = false;
    clean.used = 0;
    clean.uses = 0;
    let zip = backup::write(&[Incoming {
        card: clean,
        front: o.front.clone(),
        back: o.back.clone(),
        pass: o.pass.clone(),
    }])?;
    Some(format!("{SEND_PREFIX}{}", base64(&zip)))
}

/// A card sent from a phone nearby: its cards (never an ID card), yours and private. Nothing when it isn't one
/// (a plain number someone sent starts a new card instead).
pub fn read_send_text(text: &str, max_bytes: u64, now: i64) -> Option<Vec<Incoming>> {
    let t = text.trim();
    let body = t.strip_prefix(SEND_PREFIX)?;
    let bytes = unbase64(body)?;
    if bytes.len() as u64 > max_bytes {
        return None;
    }
    let files = crate::zipfile::unzip(&bytes, max_bytes, None).ok()?;
    Some(
        backup::read(&files, now)
            .into_iter()
            .filter(|i| !i.card.is_id())
            .map(|mut i| {
                i.card.share = PRIVATE.into();
                i.card.local = false;
                i.card.owner.clear();
                i
            })
            .collect(),
    )
}

/// The words "Send another way" shares: the name and number (never an ID card's number).
pub fn plain_text(c: &Card) -> String {
    let mut parts = vec![c.name.clone()];
    if !c.is_id() {
        parts.push(c.caption().to_string());
    }
    parts.retain(|p| !p.is_empty());
    parts.join("\n")
}

/// "The name and number as words": name, what's under the barcode, and the note. Nothing for an ID card.
pub fn words_text(c: &Card) -> Option<String> {
    if c.is_id() {
        return None;
    }
    let parts: Vec<&str> = [c.name.as_str(), c.caption(), c.note.as_str()]
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .collect();
    Some(parts.join("\n"))
}

/// A file name from a card's name (0.20.4's `safe`): `\ / : * ? " < > |` made "_", at most 60, "Card" when blank.
pub fn safe_file_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let s = crate::json::take_utf16(&s, 60);
    if s.trim().is_empty() {
        "Card".into()
    } else {
        s
    }
}

/// The ways to share a card, in the menu's order (none for an ID card).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Send to a phone nearby.
    SendOnce,
    /// The pass (.pkpass).
    Pass,
    /// A picture of the barcode.
    Picture,
    /// The name and number as words.
    Words,
}

/// The ways this card can be shared: the pass only when it has one, the picture only with a barcode.
pub fn ways(c: &Card, has_pass_file: bool) -> Vec<Way> {
    if c.is_id() {
        return Vec::new();
    }
    let mut v = vec![Way::SendOnce];
    if has_pass_file {
        v.push(Way::Pass);
    }
    if c.has_barcode() {
        v.push(Way::Picture);
    }
    v.push(Way::Words);
    v
}

impl Way {
    /// Its words.
    pub fn words(self) -> String {
        crate::words::w(match self {
            Way::SendOnce => "w_send_once",
            Way::Pass => "w_share_pass",
            Way::Picture => "w_share_picture",
            Way::Words => "w_share_text",
        })
    }
}

/// The picture of a barcode to share: drawn at 600 × 600 (square codes) or 1000 × 360, with the words under it
/// cut to 40.
pub fn picture_size(format: &str) -> (u32, u32) {
    if crate::barcode::is_square(format) {
        (600, 600)
    } else {
        (1000, 360)
    }
}

/// The words printed under a shared barcode picture.
pub fn picture_caption(c: &Card) -> String {
    crate::json::take_utf16(c.caption(), 40)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::ID;

    #[test]
    fn base64_both_ways() {
        for (raw, enc) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(raw), enc);
            assert_eq!(unbase64(enc).unwrap(), raw);
        }
        assert!(unbase64("not base64!").is_none());
    }

    #[test]
    fn send_to_a_phone_nearby() {
        let mut c = Card::new("Gym", 0);
        c.number = "123".into();
        c.share = "household".into();
        c.uses = 9;
        c.local = true;
        let t = send_text(&Incoming {
            card: c.clone(),
            front: Some(b"F".to_vec()),
            back: None,
            pass: None,
        })
        .unwrap();
        assert!(t.starts_with("PLENTYWALLET1:UEs"));
        let back = read_send_text(&t, 200 * 1024 * 1024, 0).unwrap();
        assert_eq!(back.len(), 1);
        let b = &back[0].card;
        assert_eq!(
            (b.name.as_str(), b.share.as_str(), b.local, b.uses),
            ("Gym", "private", false, 0)
        );
        assert_eq!(back[0].front.as_deref(), Some(&b"F"[..]));
        assert!(read_send_text("12345", 1000, 0).is_none());
        assert!(read_send_text("PLENTYWALLET1:!!", 1000, 0).is_none());
        assert!(read_send_text(&t, 10, 0).is_none());
        c.kind = ID.into();
        assert!(send_text(&Incoming::bare(c.clone())).is_none());
        // an ID card that came in anyway is left out
        let mut sneaky = Incoming::bare(c);
        sneaky.card.kind = ID.into();
        let zip = backup::write(&[sneaky]).unwrap();
        assert!(
            read_send_text(&format!("{SEND_PREFIX}{}", base64(&zip)), 1 << 20, 0)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn words_and_ways() {
        let mut c = Card::new("Gym", 0);
        c.number = "123".into();
        c.format = "CODE_128".into();
        c.note = "Front desk".into();
        assert_eq!(plain_text(&c), "Gym\n123");
        assert_eq!(words_text(&c).as_deref(), Some("Gym\n123\nFront desk"));
        assert_eq!(
            ways(&c, true),
            [Way::SendOnce, Way::Pass, Way::Picture, Way::Words]
        );
        assert_eq!(
            ways(&c, false)
                .iter()
                .map(|w| w.words())
                .collect::<Vec<_>>(),
            [
                "Send to a phone nearby",
                "A picture of the barcode",
                "The name and number as words"
            ]
        );
        assert_eq!(picture_size("QR_CODE"), (600, 600));
        assert_eq!(picture_size("EAN_13"), (1000, 360));
        c.kind = ID.into();
        assert_eq!(plain_text(&c), "Gym");
        assert!(words_text(&c).is_none() && ways(&c, true).is_empty());
        assert_eq!(safe_file_name("A/B: \"c\"?"), "A_B_ _c__");
        assert_eq!(safe_file_name("   "), "Card");
        assert_eq!(safe_file_name(&"x".repeat(70)).len(), 60);
    }
}
