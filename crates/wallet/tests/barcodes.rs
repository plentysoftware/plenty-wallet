//! Test vectors: what ZXing 3.5.3 (the library Plenty Wallet 0.20.4 draws with) draws for each format, with
//! 0.20.4's settings, at one dot a module (`vectors/zxing-3.5.3.json`, made by
//! `tools/barcode-vectors/ZxingVectors.java` from ZXing itself). The engine must draw the same dots, and refuse
//! the same numbers. If they disagree, the engine is wrong: never edit the vectors to pass.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::HashSet;

use wallet::barcode::{self, encode, FORMATS};

const VECTORS: &str = include_str!("vectors/zxing-3.5.3.json");

#[test]
fn every_format_draws_exactly_as_zxing_3_5_3() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    let mut formats = HashSet::new();
    let mut drawn = 0;
    for case in v["vectors"].as_array().unwrap() {
        let format = case["format"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        formats.insert(format.to_string());
        let ok = case["ok"].as_bool().unwrap();
        let got = encode(text, format, 0, 0);
        assert_eq!(got.is_some(), ok, "{format} {text:?}: drawable");
        assert_eq!(
            barcode::can_draw(text, format),
            ok,
            "{format} {text:?}: can_draw"
        );
        let Some(m) = got else { continue };
        drawn += 1;
        assert_eq!(
            (m.width as u64, m.height as u64),
            (
                case["width"].as_u64().unwrap(),
                case["height"].as_u64().unwrap()
            ),
            "{format} {text:?}: size"
        );
        for (y, row) in case["rows"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                m.row_text(y as u32),
                row.as_str().unwrap(),
                "{format} {text:?}: row {y}"
            );
        }
        // a 1D code's rows are all the same
        if !barcode::is_two_d(format) {
            for y in 1..m.height {
                assert_eq!(m.row_text(y), m.row_text(0));
            }
        }
    }
    // all thirteen formats are covered
    for (k, _) in FORMATS.iter().take(13) {
        assert!(formats.contains(*k), "{k} has no vector");
    }
    assert!(drawn >= 25);
}

#[test]
fn every_format_drawn_is_read_back() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["vectors"].as_array().unwrap() {
        if !case["ok"].as_bool().unwrap() {
            continue;
        }
        let format = case["format"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        // ZXing reads ITF of 6, 8, 10, 12 or 14 digits only (or 0.20.4's "1234" would come back too)
        if format == "ITF" && ![6, 8, 10, 12, 14].contains(&text.len()) && text.len() <= 14 {
            continue;
        }
        let m = encode(text, format, 0, 0).unwrap();
        // a 1D code drawn one dot tall is made taller to be read, as on the screen, with room either side (UPC-E
        // isn't read with only 0.20.4's margin, by ZXing either)
        let m = if barcode::is_two_d(format) {
            m
        } else {
            let row: Vec<bool> = std::iter::repeat_n(false, 10)
                .chain(m.dots.clone())
                .chain(std::iter::repeat_n(false, 10))
                .collect();
            barcode::Matrix {
                width: m.width + 20,
                height: 40,
                dots: (0..40).flat_map(|_| row.clone()).collect(),
            }
        };
        let (px, w, h) = barcode::to_pixels(&m, 3);
        let found = barcode::find(&px, w, h);
        let f = found
            .first()
            .unwrap_or_else(|| panic!("{format} {text:?}: not found"));
        assert_eq!(f.format, format, "{text:?}");
        // ZXing reads back what the code holds: EAN/UPC with its check digit, Codabar with its start and stop
        match format {
            "EAN_13" | "EAN_8" | "UPC_A" | "UPC_E" => {
                assert!(f.text.starts_with(&text[..text.len().min(7)]))
            }
            "CODABAR" => assert!(f.text.contains("40156")),
            // lower case goes as Code 39's "full ASCII", which ZXing (and so 0.20.4) reads back as it's coded
            "CODE_39" if text == "abc" => assert_eq!(f.text, "+A+B+C"),
            _ => assert_eq!(f.text, text, "{format}"),
        }
    }
}
