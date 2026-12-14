//! The barcodes Plenty Wallet reads and shows (0.20.4's `Barcodes`): the thirteen formats by ZXing's names, any
//! spelling read on import, the guess for a typed number, whether a number can be drawn, drawing it, and finding
//! barcodes in a picture. Drawing and reading are `rxing` (Apache-2.0), a pure-Rust port of the ZXing library
//! 0.20.4 used, with 0.20.4's settings; `tests/barcodes.rs` checks every format against ZXing 3.5.3's own output.

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

use rxing::common::{GlobalHistogramBinarizer, HybridBinarizer};
use rxing::multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader};
use rxing::{
    BarcodeFormat, Binarizer, BinaryBitmap, DecodeHints, EncodeHints, Luma8LuminanceSource,
    LuminanceSource, MultiFormatReader, MultiFormatWriter, Writer,
};

use crate::record::NO_BARCODE;
use crate::words::{fill, w};

/// Every format, in the order the picker shows them, with the key of its name in the words. Last: no barcode.
pub const FORMATS: [(&str, &str); 14] = [
    ("QR_CODE", "w_bc_qr_code"),
    ("CODE_128", "w_bc_code_128"),
    ("EAN_13", "w_bc_ean_13"),
    ("PDF_417", "w_bc_pdf_417"),
    ("AZTEC", "w_bc_aztec"),
    ("DATA_MATRIX", "w_bc_data_matrix"),
    ("CODE_39", "w_bc_code_39"),
    ("CODE_93", "w_bc_code_93"),
    ("EAN_8", "w_bc_ean_8"),
    ("UPC_A", "w_bc_upc_a"),
    ("UPC_E", "w_bc_upc_e"),
    ("ITF", "w_bc_itf"),
    ("CODABAR", "w_bc_codabar"),
    (NO_BARCODE, "w_bc_none"),
];

/// The 2D codes.
pub const TWO_D: [&str; 4] = ["QR_CODE", "PDF_417", "AZTEC", "DATA_MATRIX"];

/// A 2D code (a ticket's, usually).
pub fn is_two_d(format: &str) -> bool {
    TWO_D.contains(&format)
}

/// QR, Aztec and Data Matrix are square; PDF417 is wide and short.
pub fn is_square(format: &str) -> bool {
    matches!(format, "QR_CODE" | "AZTEC" | "DATA_MATRIX")
}

/// What people call a format ("EAN-13"); a name it doesn't know as it is.
pub fn label(format: &str) -> String {
    FORMATS
        .iter()
        .find(|(k, _)| *k == format)
        .map(|(_, word)| w(word))
        .unwrap_or_else(|| format.to_string())
}

/// Every format's name, for Other apps and files ("QR code · Code 128 · …").
pub fn all_labels() -> Vec<String> {
    FORMATS.iter().map(|(_, word)| w(word)).collect()
}

/// A barcode as a screen reader says it: "EAN-13 barcode: 9300601482214".
pub fn spoken(format: &str, caption: &str) -> String {
    fill("w_barcode_of", &[&label(format), caption])
}

/// Any spelling of a format (ZXing's, Apple's `PKBarcodeFormatQR`, Catima's) to ZXing's name, or
/// [`NO_BARCODE`].
pub fn normalise(name: &str) -> String {
    let n = name.trim();
    if FORMATS.iter().any(|(k, _)| *k == n) {
        return n.to_string();
    }
    let key: String = n
        .strip_prefix("PKBarcodeFormat")
        .unwrap_or(n)
        .to_uppercase()
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .collect();
    match key.as_str() {
        "QR" | "QRCODE" => "QR_CODE",
        "PDF417" => "PDF_417",
        "AZTEC" => "AZTEC",
        "DATAMATRIX" => "DATA_MATRIX",
        "CODE128" => "CODE_128",
        "CODE39" => "CODE_39",
        "CODE93" => "CODE_93",
        "EAN13" => "EAN_13",
        "EAN8" => "EAN_8",
        "UPCA" => "UPC_A",
        "UPCE" => "UPC_E",
        "ITF" | "I2OF5" | "ITF14" => "ITF",
        "CODABAR" => "CODABAR",
        _ => NO_BARCODE,
    }
    .to_string()
}

/// An EAN or UPC: its last digit checks the others.
pub fn ean_check_ok(digits: &str) -> bool {
    let d: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.is_empty() || d.len() != digits.chars().count() {
        return false;
    }
    let Some((last, body)) = d.split_last() else {
        return false;
    };
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(i, v)| v * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    (10 - sum % 10) % 10 == *last
}

/// The likeliest barcode for a number someone typed in.
pub fn guess(number: &str) -> String {
    let n = number.trim();
    let len = crate::json::len_utf16(n);
    if n.is_empty() {
        NO_BARCODE
    } else if len == 13 && ean_check_ok(n) {
        "EAN_13"
    } else if len == 8 && ean_check_ok(n) {
        "EAN_8"
    } else if len == 12 && ean_check_ok(n) {
        "UPC_A"
    } else if len > 40 || n.chars().any(|c| u32::from(c) > 127) {
        "QR_CODE"
    } else if n.chars().all(|c| (32..=126).contains(&u32::from(c))) {
        "CODE_128"
    } else {
        "QR_CODE"
    }
    .to_string()
}

/// A drawn barcode: dark (true) and light dots, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matrix {
    /// Dots across.
    pub width: u32,
    /// Dots down.
    pub height: u32,
    /// `width × height` dots, row by row.
    pub dots: Vec<bool>,
}

impl Matrix {
    /// Whether the dot at (x, y) is dark (outside is light).
    pub fn get(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let i = usize::try_from(u64::from(y) * u64::from(self.width) + u64::from(x))
            .unwrap_or(usize::MAX);
        self.dots.get(i).copied().unwrap_or(false)
    }

    /// One row as "1" and "0".
    pub fn row_text(&self, y: u32) -> String {
        (0..self.width)
            .map(|x| if self.get(x, y) { '1' } else { '0' })
            .collect()
    }
}

fn rx_format(format: &str) -> Option<BarcodeFormat> {
    Some(match format {
        "QR_CODE" => BarcodeFormat::QR_CODE,
        "CODE_128" => BarcodeFormat::CODE_128,
        "EAN_13" => BarcodeFormat::EAN_13,
        "PDF_417" => BarcodeFormat::PDF_417,
        "AZTEC" => BarcodeFormat::AZTEC,
        "DATA_MATRIX" => BarcodeFormat::DATA_MATRIX,
        "CODE_39" => BarcodeFormat::CODE_39,
        "CODE_93" => BarcodeFormat::CODE_93,
        "EAN_8" => BarcodeFormat::EAN_8,
        "UPC_A" => BarcodeFormat::UPC_A,
        "UPC_E" => BarcodeFormat::UPC_E,
        "ITF" => BarcodeFormat::ITF,
        "CODABAR" => BarcodeFormat::CODABAR,
        _ => return None,
    })
}

fn our_format(f: &BarcodeFormat) -> Option<&'static str> {
    FORMATS
        .iter()
        .map(|(k, _)| *k)
        .find(|k| rx_format(k).as_ref() == Some(f))
}

/// The barcode drawn at about `width × height` (square codes use the smaller side, PDF417 is a third as tall as
/// it's wide), with 0.20.4's margins (1 dot for 2D codes but none for Aztec, as ZXing 3.5.3 draws it; 8 for the
/// rest, shared between the two sides) and UTF-8 for a number that isn't plain
/// ASCII. `0 × 0` gives the smallest, one dot a module. Nothing for [`NO_BARCODE`], an empty number, or a number
/// the format can't hold.
pub fn encode(number: &str, format: &str, width: u32, height: u32) -> Option<Matrix> {
    if format == NO_BARCODE || number.is_empty() {
        return None;
    }
    let f = rx_format(format)?;
    let hints = EncodeHints {
        // ZXing 3.5.3 draws Aztec with no margin, whatever it's asked
        Margin: Some(
            match format {
                "AZTEC" => "0",
                f if is_two_d(f) => "1",
                _ => "8",
            }
            .to_string(),
        ),
        CharacterSet: number
            .chars()
            .any(|c| u32::from(c) > 127)
            .then(|| "UTF-8".to_string()),
        ..EncodeHints::default()
    };
    let (w, h) = if is_square(format) {
        let s = width.min(height);
        (s, s)
    } else if format == "PDF_417" {
        (width, width / 3)
    } else {
        (width, height)
    };
    let w = i32::try_from(w).ok()?;
    let h = i32::try_from(h).ok()?;
    let m = catch_unwind(AssertUnwindSafe(|| {
        MultiFormatWriter.encode_with_hints(number, &f, w, h, &hints)
    }))
    .ok()?
    .ok()?;
    let (mw, mh) = (m.width(), m.height());
    let mut dots = Vec::with_capacity(usize::try_from(u64::from(mw) * u64::from(mh)).ok()?);
    for y in 0..mh {
        for x in 0..mw {
            dots.push(m.get(x, y));
        }
    }
    Some(Matrix {
        width: mw,
        height: mh,
        dots,
    })
}

/// Can `number` be drawn as `format`? (EAN needs its digits and check digit, ITF an even count, Code 39 its
/// characters...) Asked the way 0.20.4 asked: drawn at 400 × 200.
pub fn can_draw(number: &str, format: &str) -> bool {
    encode(number, format, 400, 200).is_some()
}

/// A barcode found in a picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Found {
    /// What it holds.
    pub text: String,
    /// Its format, by ZXing's name.
    pub format: String,
}

impl Found {
    /// A row in "Which barcode?": "QR code · <the first 28 characters>…".
    pub fn row(&self) -> String {
        let n = self.text.chars().count();
        let first: String = self.text.chars().take(28).collect();
        format!(
            "{} · {first}{}",
            label(&self.format),
            if n > 28 { "…" } else { "" }
        )
    }
}

fn decode_with<B: Binarizer>(bitmap: &mut BinaryBitmap<B>, hints: &DecodeHints) -> Vec<Found> {
    let mut reader = GenericMultipleBarcodeReader::new(MultiFormatReader::default());
    let found = catch_unwind(AssertUnwindSafe(|| {
        reader.decode_multiple_with_hints(bitmap, hints)
    }));
    match found {
        Ok(Ok(results)) => results
            .iter()
            .filter_map(|r| {
                Some(Found {
                    text: r.getText().to_string(),
                    format: our_format(r.getBarcodeFormat())?.to_string(),
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Finds barcodes in a picture (a photo of a card, a screenshot, a page of a PDF ticket), given as ARGB pixels
/// row by row, as 0.20.4 did: both ways of telling dark from light, then the picture turned light-on-dark; each
/// barcode once, the 2D code on a ticket first, then the longest. A picture that doesn't add up finds nothing.
pub fn find(pixels: &[u32], width: usize, height: usize) -> Vec<Found> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(pixels.len()) {
        return Vec::new();
    }
    let hints = DecodeHints {
        TryHarder: Some(true),
        ReturnCodabarStartEnd: Some(true),
        PossibleFormats: Some(
            FORMATS
                .iter()
                .filter_map(|(k, _)| rx_format(k))
                .collect::<HashSet<_>>(),
        ),
        ..DecodeHints::default()
    };
    // ZXing's grey: green counted twice
    let luma: Vec<u8> = pixels
        .iter()
        .map(|p| {
            let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            u8::try_from((r + 2 * g + b) / 4).unwrap_or(0)
        })
        .collect();
    let (Ok(w), Ok(h)) = (u32::try_from(width), u32::try_from(height)) else {
        return Vec::new();
    };
    for inverted in [false, true] {
        for global in [false, true] {
            let Ok(mut source) = Luma8LuminanceSource::new(luma.clone(), w, h) else {
                return Vec::new();
            };
            if inverted {
                source.invert();
            }
            let found = if global {
                decode_with(
                    &mut BinaryBitmap::new(GlobalHistogramBinarizer::new(source)),
                    &hints,
                )
            } else {
                decode_with(&mut BinaryBitmap::new(HybridBinarizer::new(source)), &hints)
            };
            if !found.is_empty() {
                let mut seen = HashSet::new();
                let mut out: Vec<Found> = found
                    .into_iter()
                    .filter(|f| seen.insert(f.clone()))
                    .collect();
                out.sort_by(|a, b| {
                    is_two_d(&b.format)
                        .cmp(&is_two_d(&a.format))
                        .then(crate::json::len_utf16(&b.text).cmp(&crate::json::len_utf16(&a.text)))
                });
                return out;
            }
        }
    }
    Vec::new()
}

/// The tickets on one page: usually its best barcode (a ticket often has a QR code and a plain barcode of the same
/// thing), but every 2D code when a page holds several tickets.
pub fn tickets_on(found: &[Found]) -> Vec<Found> {
    let two_d: Vec<Found> = found
        .iter()
        .filter(|f| is_two_d(&f.format))
        .cloned()
        .collect();
    if two_d.len() > 1 {
        two_d
    } else {
        found.iter().take(1).cloned().collect()
    }
}

/// A drawn barcode as ARGB pixels, `scale` pixels a dot, black on white (for tests and pictures to share).
pub fn to_pixels(m: &Matrix, scale: u32) -> (Vec<u32>, usize, usize) {
    let s = scale.max(1);
    let (w, h) = (m.width * s, m.height * s);
    let mut px = Vec::with_capacity(usize::try_from(u64::from(w) * u64::from(h)).unwrap_or(0));
    for y in 0..h {
        for x in 0..w {
            px.push(if m.get(x / s, y / s) {
                0xFF00_0000
            } else {
                0xFFFF_FFFF
            });
        }
    }
    (
        px,
        usize::try_from(w).unwrap_or(0),
        usize::try_from(h).unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings() {
        assert_eq!(normalise("PKBarcodeFormatQR"), "QR_CODE");
        assert_eq!(normalise("PKBarcodeFormatPDF417"), "PDF_417");
        assert_eq!(normalise("PKBarcodeFormatAztec"), "AZTEC");
        assert_eq!(normalise("PKBarcodeFormatCode128"), "CODE_128");
        assert_eq!(normalise("ean-13"), "EAN_13");
        assert_eq!(normalise("upc a"), "UPC_A");
        assert_eq!(normalise("ITF14"), "ITF");
        assert_eq!(normalise(" EAN_8 "), "EAN_8");
        assert_eq!(normalise("NONE"), NO_BARCODE);
        assert_eq!(normalise("MAXICODE"), NO_BARCODE);
        assert_eq!(normalise(""), NO_BARCODE);
    }

    #[test]
    fn guesses() {
        assert!(ean_check_ok("9300601482214"));
        assert!(!ean_check_ok("9300601482215"));
        assert!(!ean_check_ok("93006a1482214"));
        assert!(!ean_check_ok(""));
        assert_eq!(guess("9300601482214"), "EAN_13");
        assert_eq!(guess("96385074"), "EAN_8");
        assert_eq!(guess("036000291452"), "UPC_A");
        assert_eq!(guess("FRESH-0042"), "CODE_128");
        assert_eq!(guess("Café"), "QR_CODE");
        assert_eq!(guess(&"x".repeat(41)), "QR_CODE");
        assert_eq!(guess("a\tb"), "QR_CODE");
        assert_eq!(guess("  "), NO_BARCODE);
    }

    #[test]
    fn words_for_formats() {
        assert_eq!(label("EAN_13"), "EAN-13");
        assert_eq!(label("NONE"), "No barcode, just the number");
        assert_eq!(label("MAXICODE"), "MAXICODE");
        assert_eq!(
            spoken("EAN_13", "9300601482214"),
            "EAN-13 barcode: 9300601482214"
        );
        assert_eq!(all_labels().len(), 14);
        let f = Found {
            text: "x".repeat(30),
            format: "QR_CODE".into(),
        };
        assert_eq!(f.row(), format!("QR code · {}…", "x".repeat(28)));
    }

    #[test]
    fn sizes_as_0_20_4_asked() {
        let q = encode("PLENTY", "QR_CODE", 400, 200).unwrap();
        assert_eq!((q.width, q.height), (200, 200));
        let p = encode("PLENTY", "PDF_417", 600, 600).unwrap();
        assert!(p.width >= p.height);
        assert!(encode("", "QR_CODE", 10, 10).is_none());
        assert!(encode("1", NO_BARCODE, 10, 10).is_none());
        assert!(!can_draw("12345", "EAN_13"));
        assert!(can_draw("9300601482214", "EAN_13"));
        assert!(!can_draw("1", NO_BARCODE));
    }

    #[test]
    fn found_again_in_a_picture() {
        for (format, text) in [
            ("QR_CODE", "https://plentysoftware.org"),
            ("EAN_13", "9300601482214"),
            ("CODE_128", "FRESH-0042"),
        ] {
            let m = encode(text, format, 0, 0).unwrap();
            let (px, w, h) = to_pixels(&m, 4);
            let found = find(&px, w, h);
            assert_eq!(
                found.first().map(|f| (f.format.as_str(), f.text.as_str())),
                Some((format, text)),
                "{format}"
            );
        }
        assert!(find(&[0xFFFF_FFFF; 100], 10, 10).is_empty());
        assert!(find(&[0; 3], 2, 2).is_empty());
        assert!(find(&[], 0, 0).is_empty());
    }

    #[test]
    fn tickets_on_a_page() {
        let qr = |t: &str| Found {
            text: t.into(),
            format: "QR_CODE".into(),
        };
        let bar = Found {
            text: "1".into(),
            format: "CODE_128".into(),
        };
        assert_eq!(tickets_on(&[qr("a"), qr("b"), bar.clone()]).len(), 2);
        assert_eq!(tickets_on(&[qr("a"), bar.clone()]), [qr("a")]);
        assert!(tickets_on(&[]).is_empty());
    }
}
