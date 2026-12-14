//! Catima's backups (0.20.4's `CatimaFormat`): a .zip, with or without Catima's own password (AES), holding
//! `catima.csv` (version 2: "2", groups, cards, card-group pairs, split by blank lines) and `card_<id>_front.png`
//! / `_back.png`. Both ways, the same columns and rules as 0.20.4.

use crate::balance::Dec;
use crate::barcode;
use crate::csv::{line, parse};
use crate::pkpass::text;
use crate::record::{colour_for, Card, Incoming, Outgoing, NO_BARCODE};
use crate::zipfile::{self, ZipProblem};

/// The most a file brought in may unpack to (the family's `PlentyFiles.MAX_BYTES`, 200 MB).
pub const MAX_UNZIPPED: u64 = 200 * 1024 * 1024;

/// Why a Catima file couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatimaProblem {
    /// It has a password and none, or the wrong one, was given.
    NeedsPassword,
    /// It isn't a Catima backup (or it's broken or too big).
    NotCatima,
}

/// The cards in a Catima backup (a zip, or its catima.csv on its own), opened with `password` if it has one.
pub fn read(
    bytes: &[u8],
    password: Option<&str>,
    now: i64,
) -> Result<Vec<Incoming>, CatimaProblem> {
    if !zipfile::is_zip(bytes) {
        return Ok(read_csv(&text(bytes), &[], now));
    }
    let files = zipfile::unzip(bytes, MAX_UNZIPPED, password).map_err(|p| match p {
        ZipProblem::NeedsPassword => CatimaProblem::NeedsPassword,
        _ => CatimaProblem::NotCatima,
    })?;
    // Zip4j's names: the part after the last "/"
    let files: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(n, d)| (n.rsplit('/').next().unwrap_or_default().to_string(), d))
        .collect();
    let csv = zipfile::get(&files, "catima.csv")
        .or_else(|| {
            files
                .iter()
                .find(|(n, _)| n.ends_with(".csv"))
                .map(|(_, d)| d.as_slice())
        })
        .ok_or(CatimaProblem::NotCatima)?;
    Ok(read_csv(&text(csv), &files, now))
}

/// The cards in a catima.csv, with their photos from `images`.
pub fn read_csv(text: &str, images: &[(String, Vec<u8>)], now: i64) -> Vec<Incoming> {
    let rows = parse(text);
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let version = first.first().map(|s| s.trim().to_string());
    let mut parts: Vec<Vec<Vec<String>>> = Vec::new();
    if version.as_deref() == Some("2") {
        let mut current: Vec<Vec<String>> = Vec::new();
        for r in rows.iter().skip(1) {
            if r.iter().all(String::is_empty) {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            } else {
                current.push(r.clone());
            }
        }
        if !current.is_empty() {
            parts.push(current);
        }
    } else {
        parts.push(rows.iter().filter(|r| !r.is_empty()).cloned().collect());
    }
    let Some(card_part) = parts
        .iter()
        .find(|p| p.first().is_some_and(|h| h.iter().any(|c| c == "store")))
    else {
        return Vec::new();
    };
    let mut group_of: Vec<(String, String)> = Vec::new();
    if let Some(pairs) = parts.iter().find(|p| {
        p.first().is_some_and(|h| {
            let low: Vec<String> = h.iter().map(|c| c.to_lowercase()).collect();
            low.iter().any(|c| c == "cardid") && low.iter().any(|c| c == "groupid")
        })
    }) {
        for r in pairs.iter().skip(1) {
            if let (Some(card), Some(group)) = (r.first(), r.get(1)) {
                if !group_of.iter().any(|(c, _)| c == card) {
                    group_of.push((card.clone(), group.clone()));
                }
            }
        }
    }
    let Some(head) = card_part.first() else {
        return Vec::new();
    };
    let col = |r: &Vec<String>, name: &str| -> String {
        head.iter()
            .position(|h| h == name)
            .and_then(|i| r.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    let image = |name: &str| zipfile::get(images, name).map(<[u8]>::to_vec);
    card_part
        .iter()
        .skip(1)
        .filter_map(|r| {
            let id = col(r, "_id");
            let name = col(r, "store");
            if name.is_empty() {
                return None;
            }
            let card_id = col(r, "cardid");
            let barcode_id = col(r, "barcodeid");
            let number = if barcode_id.is_empty() {
                card_id.clone()
            } else {
                barcode_id.clone()
            };
            let number = if number == "-" { String::new() } else { number };
            let balance = col(r, "balance");
            let balance =
                if balance.is_empty() || Dec::parse(&balance).is_some_and(|d| d.signum() == 0) {
                    String::new()
                } else {
                    balance
                };
            let unit = Some(col(r, "balancetype"))
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| {
                    if balance.is_empty() {
                        String::new()
                    } else {
                        "points".into()
                    }
                });
            let last_used = col(r, "lastused").parse::<i64>().unwrap_or(0);
            let mut c = Card::new(&name, now);
            c.number = number;
            c.shown = if !barcode_id.is_empty() && barcode_id != card_id {
                card_id
            } else {
                String::new()
            };
            let bt = col(r, "barcodetype");
            c.format = if bt.is_empty() {
                NO_BARCODE.into()
            } else {
                barcode::normalise(&bt)
            };
            c.colour = col(r, "headercolor")
                .parse::<i64>()
                .map(|v| v as i32)
                .unwrap_or_else(|_| colour_for(&name));
            c.note = col(r, "note");
            c.balance = balance;
            c.unit = unit;
            c.from = col(r, "validfrom").parse().ok();
            c.expiry = col(r, "expiry").parse().ok();
            c.starred = col(r, "starstatus") == "1";
            c.archived = col(r, "archive") == "1";
            c.group = group_of
                .iter()
                .find(|(k, _)| *k == id)
                .map(|(_, g)| g.clone())
                .unwrap_or_default();
            // Catima keeps when you last used a card in seconds
            c.used = if (1..100_000_000_000).contains(&last_used) {
                last_used * 1000
            } else {
                last_used
            };
            Some(Incoming {
                card: c,
                front: image(&format!("card_{id}_front.png"))
                    .or_else(|| image(&format!("card_{id}_front.jpg"))),
                back: image(&format!("card_{id}_back.png"))
                    .or_else(|| image(&format!("card_{id}_back.jpg"))),
                pass: None,
            })
        })
        .collect()
}

/// catima.csv (version 2) for these cards, as 0.20.4 wrote it.
pub fn write_csv(cards: &[Outgoing]) -> String {
    let mut groups: Vec<&str> = Vec::new();
    for o in cards {
        if !o.card.group.is_empty() && !groups.contains(&o.card.group.as_str()) {
            groups.push(&o.card.group);
        }
    }
    let mut sb = line(&["2"]);
    sb.push_str("\r\n");
    sb.push_str(&line(&["_id"]));
    for g in &groups {
        sb.push_str(&line(&[g]));
    }
    sb.push_str("\r\n");
    sb.push_str(&line(&[
        "_id",
        "store",
        "note",
        "validfrom",
        "expiry",
        "balance",
        "balancetype",
        "cardid",
        "barcodeid",
        "barcodetype",
        "barcodeencoding",
        "headercolor",
        "starstatus",
        "lastused",
        "archive",
    ]));
    for (i, o) in cards.iter().enumerate() {
        let c = &o.card;
        let printed = [c.shown.as_str(), c.number.as_str(), "-"]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("-");
        let plain_balance = c.balance.replace(',', "");
        let balance = Dec::parse(plain_balance.trim()).unwrap_or(Dec::ZERO);
        let currency = if c.is_money() { c.unit.as_str() } else { "" };
        let note = if !c.balance.is_empty() && Dec::parse(&plain_balance).is_none() {
            [
                c.note.clone(),
                format!("Balance: {} {}", c.balance, c.unit)
                    .trim()
                    .to_string(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
        } else {
            c.note.clone()
        };
        let n = (i + 1).to_string();
        let barcode_id = if !c.number.is_empty() && c.number != printed {
            c.number.as_str()
        } else {
            ""
        };
        let format = if c.format == NO_BARCODE {
            ""
        } else {
            c.format.as_str()
        };
        let encoding = if c.number.encode_utf16().any(|u| u > 255) {
            "UTF-8"
        } else {
            "ISO-8859-1"
        };
        sb.push_str(&line(&[
            &n,
            &c.name,
            &note,
            &c.from.map(|v| v.to_string()).unwrap_or_default(),
            &c.expiry.map(|v| v.to_string()).unwrap_or_default(),
            &balance.plain(),
            currency,
            printed,
            barcode_id,
            format,
            encoding,
            &c.colour.to_string(),
            if c.starred { "1" } else { "0" },
            &(c.used / 1000).to_string(),
            if c.archived { "1" } else { "0" },
        ]));
    }
    sb.push_str("\r\n");
    sb.push_str(&line(&["cardId", "groupId"]));
    for (i, o) in cards.iter().enumerate() {
        if !o.card.group.is_empty() {
            sb.push_str(&line(&[&(i + 1).to_string(), &o.card.group]));
        }
    }
    sb
}

/// A Catima backup of these cards with their photos, locked with Catima's own password if one's given.
pub fn write(cards: &[Outgoing], password: Option<&str>) -> Option<Vec<u8>> {
    let mut files = vec![("catima.csv".to_string(), write_csv(cards).into_bytes())];
    for (i, o) in cards.iter().enumerate() {
        if let Some(f) = &o.front {
            files.push((format!("card_{}_front.png", i + 1), f.clone()));
        }
        if let Some(b) = &o.back {
            files.push((format!("card_{}_back.png", i + 1), b.clone()));
        }
    }
    zipfile::zip(&files, password)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str) -> Card {
        let mut c = Card::new(name, 0);
        c.id = name.into();
        c
    }

    #[test]
    fn written_as_0_20_4_wrote_it() {
        let mut a = card("FreshMart, Rewards");
        a.number = "9300601482214".into();
        a.format = "EAN_13".into();
        a.group = "Shopping".into();
        a.balance = "1,240".into();
        a.unit = "points".into();
        a.starred = true;
        a.used = 1_797_204_600_123;
        let mut b = card("Gift");
        b.balance = "lots".into();
        b.unit = "AUD".into();
        b.note = "From Nan".into();
        b.shown = "1234 5678".into();
        b.number = "12345678".into();
        b.archived = true;
        b.from = Some(5);
        let csv = write_csv(&[Incoming::bare(a), Incoming::bare(b)]);
        assert_eq!(
            csv,
            "2\r\n\r\n_id\r\nShopping\r\n\r\n_id,store,note,validfrom,expiry,balance,balancetype,cardid,barcodeid,barcodetype,barcodeencoding,headercolor,starstatus,lastused,archive\r\n\
             1,\"FreshMart, Rewards\",,,,1240,,9300601482214,,EAN_13,ISO-8859-1,-10733023,1,1797204600,0\r\n\
             2,Gift,\"From Nan\nBalance: lots AUD\",5,,0,AUD,1234 5678,12345678,,ISO-8859-1,-10733023,0,0,1\r\n\
             \r\ncardId,groupId\r\n1,Shopping\r\n"
        );
    }

    #[test]
    fn read_both_ways_with_and_without_a_password() {
        let mut a = card("FreshMart");
        a.number = "9300601482214".into();
        a.format = "EAN_13".into();
        a.group = "Shopping".into();
        a.balance = "25.50".into();
        a.unit = "AUD".into();
        a.colour = crate::record::COLOURS[1];
        a.expiry = Some(1_830_000_000_000);
        let out = Incoming {
            card: a,
            front: Some(b"F".to_vec()),
            back: None,
            pass: None,
        };
        for pw in [None, Some("pass")] {
            let z = write(std::slice::from_ref(&out), pw).unwrap();
            if pw.is_some() {
                assert_eq!(read(&z, None, 0), Err(CatimaProblem::NeedsPassword));
                assert_eq!(read(&z, Some("nope"), 0), Err(CatimaProblem::NeedsPassword));
            }
            let back = read(&z, pw, 7).unwrap();
            assert_eq!(back.len(), 1);
            let c = &back[0].card;
            assert_eq!(
                (
                    c.name.as_str(),
                    c.number.as_str(),
                    c.format.as_str(),
                    c.group.as_str()
                ),
                ("FreshMart", "9300601482214", "EAN_13", "Shopping")
            );
            assert_eq!(
                (
                    c.balance.as_str(),
                    c.unit.as_str(),
                    c.colour,
                    c.expiry,
                    c.made
                ),
                (
                    "25.50",
                    "AUD",
                    crate::record::COLOURS[1],
                    Some(1_830_000_000_000),
                    7
                )
            );
            assert_eq!(back[0].front.as_deref(), Some(&b"F"[..]));
        }
    }

    #[test]
    fn catimas_own_files() {
        let csv = "2\n\n_id,_name,_order\nFuel,Fuel,0\n\n_id,store,note,validfrom,expiry,balance,balancetype,cardid,barcodeid,barcodetype,headercolor,starstatus,lastused,archive\n\
                   7,Servo,,,,0,,1234,,CODE_128,,0,1700000000,0\n8,Library,,,,12,,-,,,,1,0,1\n9,,,,,,,,,,,,,\n\ncardId,groupId\n7,Fuel\n7,Other\n";
        let cards = read_csv(csv, &[("card_7_front.jpg".into(), b"J".to_vec())], 0);
        assert_eq!(cards.len(), 2);
        let s = &cards[0].card;
        assert_eq!(
            (
                s.balance.as_str(),
                s.unit.as_str(),
                s.group.as_str(),
                s.used
            ),
            ("", "", "Fuel", 1_700_000_000_000)
        );
        assert_eq!(s.colour, colour_for("Servo"));
        assert_eq!(cards[0].front.as_deref(), Some(&b"J"[..]));
        let l = &cards[1].card;
        assert_eq!(
            (
                l.number.as_str(),
                l.format.as_str(),
                l.balance.as_str(),
                l.unit.as_str()
            ),
            ("", NO_BARCODE, "12", "points")
        );
        assert!(l.starred && l.archived);
        // version 1: one part
        let v1 = read_csv("_id,store,cardid\n1,Gym,55\n", &[], 0);
        assert_eq!(v1[0].card.number, "55");
        assert!(read_csv("", &[], 0).is_empty());
        assert!(read_csv("2\n\nnothing,here\n", &[], 0).is_empty());
        assert_eq!(
            read(b"PK\x03\x04junk", None, 0),
            Err(CatimaProblem::NotCatima)
        );
        let no_csv = zipfile::zip(&[("x.txt".into(), b"x".to_vec())], None).unwrap();
        assert_eq!(read(&no_csv, None, 0), Err(CatimaProblem::NotCatima));
    }
}
