//! The spreadsheet (0.20.4's `CardCsv`): one card a row, our own columns written, ours and the usual names other
//! apps use read (name/store/title, number/card number/code, type/format...). Dates are days in the phone's zone.

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::barcode;
use crate::csv::{line, parse};
use crate::format::{day_of, start_of};
use crate::record::{colour_for, hex, parse_colour, Card, Incoming, NO_BARCODE};

/// Our columns, in order.
pub const HEAD: [&str; 12] = [
    "Name",
    "Number",
    "Barcode",
    "Shown as",
    "Group",
    "Note",
    "Balance",
    "Unit",
    "Valid from",
    "Expires",
    "Colour",
    "Starred",
];

fn day(at: Option<i64>, tz: &TimeZone) -> String {
    at.and_then(|ms| day_of(ms, tz))
        .map(|d| format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()))
        .unwrap_or_default()
}

/// The spreadsheet for these cards.
pub fn write(cards: &[Card], tz: &TimeZone) -> String {
    let mut sb = line(&HEAD);
    for c in cards {
        sb.push_str(&line(&[
            &c.name,
            &c.number,
            if c.format == NO_BARCODE {
                ""
            } else {
                &c.format
            },
            &c.shown,
            &c.group,
            &c.note,
            &c.balance,
            &c.unit,
            &day(c.from, tz),
            &day(c.expiry, tz),
            &hex(c.colour),
            if c.starred { "yes" } else { "" },
        ]));
    }
    sb
}

/// A date as 0.20.4 read one: ms, or a day as yyyy-MM-dd, dd/MM/yyyy or d/M/yyyy (midnight in the phone's zone).
pub fn read_date(s: &str, tz: &TimeZone) -> Option<i64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(ms) = t.parse::<i64>() {
        return Some(ms);
    }
    let nums = |sep: char| -> Option<Vec<i64>> {
        let parts: Vec<&str> = t.split(sep).collect();
        if parts.len() != 3
            || parts
                .iter()
                .any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit()))
        {
            return None;
        }
        parts.iter().map(|p| p.parse().ok()).collect()
    };
    let (y, m, d) = if let Some(v) = nums('-') {
        (*v.first()?, *v.get(1)?, *v.get(2)?)
    } else {
        let v = nums('/')?;
        (*v.get(2)?, *v.get(1)?, *v.first()?)
    };
    let date = Date::new(
        i16::try_from(y).ok()?,
        i8::try_from(m).ok()?,
        i8::try_from(d).ok()?,
    )
    .ok()?;
    start_of(date, tz)
}

/// The cards in a spreadsheet with a header row; nothing when there's no name column.
pub fn read(text: &str, tz: &TimeZone, now: i64) -> Vec<Incoming> {
    let rows: Vec<Vec<String>> = parse(text)
        .into_iter()
        .filter(|r| !r.is_empty() && r.iter().any(|c| !c.trim().is_empty()))
        .collect();
    if rows.len() < 2 {
        return Vec::new();
    }
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let head: Vec<String> = first.iter().map(|h| h.trim().to_lowercase()).collect();
    let find = |names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| h == n));
    let Some(name) = find(&["name", "store", "title", "card name", "merchant"]) else {
        return Vec::new();
    };
    let number = find(&[
        "number",
        "card number",
        "cardid",
        "code",
        "barcode value",
        "value",
        "barcodeid",
    ]);
    let format = find(&["barcode", "format", "type", "barcode type", "barcodetype"]);
    let shown = find(&["shown as", "printed"]);
    let group = find(&["group", "category", "folder"]);
    let note = find(&["note", "notes", "description"]);
    let balance = find(&["balance", "points"]);
    let unit = find(&["unit", "currency", "balancetype"]);
    let from = find(&["valid from", "validfrom", "start"]);
    let expiry = find(&["expires", "expiry", "expiration", "valid until"]);
    let colour = find(&["colour", "color", "headercolor"]);
    let starred = find(&["starred", "favourite", "favorite"]);
    rows.iter()
        .skip(1)
        .filter_map(|r| {
            let at = |i: Option<usize>| {
                i.and_then(|i| r.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            let n = at(Some(name));
            if n.is_empty() {
                return None;
            }
            let num = at(number);
            let f = at(format);
            let f = if f.is_empty() {
                barcode::guess(&num)
            } else {
                barcode::normalise(&f)
            };
            let mut c = Card::new(&n, now);
            c.format = if num.is_empty() { NO_BARCODE.into() } else { f };
            c.number = num;
            c.shown = at(shown);
            c.group = at(group);
            c.note = at(note);
            c.balance = at(balance);
            c.unit = at(unit);
            c.from = read_date(&at(from), tz);
            c.expiry = read_date(&at(expiry), tz);
            let col = at(colour);
            c.colour = parse_colour(&col)
                .or_else(|| col.parse::<i64>().ok().map(|v| v as i32))
                .unwrap_or_else(|| colour_for(&n));
            c.starred = matches!(
                at(starred).to_lowercase().as_str(),
                "yes" | "true" | "1" | "y"
            );
            Some(Incoming::bare(c))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tz() -> TimeZone {
        TimeZone::get("Australia/Brisbane").unwrap()
    }

    #[test]
    fn both_ways() {
        let mut c = Card::new("FreshMart", 0);
        c.number = "9300601482214".into();
        c.format = "EAN_13".into();
        c.group = "Shopping".into();
        c.note = "Say \"hi\", nicely".into();
        c.expiry = read_date("2027-06-30", &tz());
        c.starred = true;
        let mut b = Card::new("Library", 0);
        b.from = Some(1_797_204_600_000);
        let csv = write(&[c.clone(), b], &tz());
        assert_eq!(
            csv,
            "Name,Number,Barcode,Shown as,Group,Note,Balance,Unit,Valid from,Expires,Colour,Starred\r\n\
             FreshMart,9300601482214,EAN_13,,Shopping,\"Say \"\"hi\"\", nicely\",,,,2027-06-30,#5C3A21,yes\r\n\
             Library,,,,,,,,2026-12-14,,#5C3A21,\r\n"
        );
        let back = read(&csv, &tz(), 0);
        assert_eq!(back.len(), 2);
        let r = &back[0].card;
        assert_eq!(
            (
                r.name.as_str(),
                r.format.as_str(),
                r.note.as_str(),
                r.expiry,
                r.starred
            ),
            ("FreshMart", "EAN_13", c.note.as_str(), c.expiry, true)
        );
        assert_eq!(back[1].card.format, NO_BARCODE);
    }

    #[test]
    fn other_apps_names() {
        let csv = "Store,Card Number,Category,Expiration,Color,Favorite\nGym,12345678,Fitness,30/06/2027,#1F5FAF,TRUE\nBad,,,2027-13-01,-1,no\n,9,,,,\n";
        let cards = read(csv, &tz(), 0);
        assert_eq!(cards.len(), 2);
        let g = &cards[0].card;
        assert_eq!(
            (g.format.as_str(), g.group.as_str(), g.colour, g.starred),
            ("CODE_128", "Fitness", crate::record::COLOURS[1], true)
        );
        assert_eq!(g.expiry, read_date("2027-06-30", &tz()));
        assert_eq!((cards[1].card.expiry, cards[1].card.colour), (None, -1));
        assert!(read("Number\n1\n", &tz(), 0).is_empty());
        assert!(read("Name\n", &tz(), 0).is_empty());
        assert_eq!(read_date("5/1/2027", &tz()), read_date("2027-01-05", &tz()));
        assert_eq!(read_date("1700000000000", &tz()), Some(1_700_000_000_000));
        assert_eq!(read_date("tomorrow", &tz()), None);
        assert_eq!(read_date("2027-02-30", &tz()), None);
    }
}
