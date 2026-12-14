//! A gift card's balance history (handover §6.2): each Update balance adds a line `{at, was, now}`, kept with the
//! card as `history` (up to 50, the oldest dropped first). It syncs and goes in Plenty Wallet's own backup; 0.20.4
//! phones leave the field alone. Holding a line takes it off; the balance stays as it is now.

use serde_json::{Map, Value};

use crate::balance::{self, Dec};
use crate::format::{self, Region};
use crate::json::{long_of, str_of};
use crate::record::Card;
use crate::words::{fill, w};

/// The most lines a card keeps.
pub const MAX_LINES: usize = 50;

/// One Update balance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// When (ms).
    pub at: i64,
    /// The balance before, as written ("" for the first).
    pub was: String,
    /// The balance after, as written.
    pub now: String,
}

/// The lines from a card's `history` (a line that can't be read is left out; never more than [`MAX_LINES`]).
pub fn from_json(v: &Value) -> Vec<Line> {
    let mut lines: Vec<Line> = v
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    let o = e.as_object()?;
                    Some(Line {
                        at: long_of(o, "at")?,
                        was: str_of(o, "was"),
                        now: str_of(o, "now"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let extra = lines.len().saturating_sub(MAX_LINES);
    lines.drain(..extra);
    lines
}

/// The lines as they're kept.
pub fn to_json(lines: &[Line]) -> Value {
    Value::Array(
        lines
            .iter()
            .map(|l| {
                let mut o = Map::new();
                o.insert("at".into(), Value::from(l.at));
                o.insert("was".into(), Value::from(l.was.as_str()));
                o.insert("now".into(), Value::from(l.now.as_str()));
                Value::Object(o)
            })
            .collect(),
    )
}

/// Sets a card's balance (Update balance, or the amount asked for on adding a gift card) and adds its line.
/// Nothing changes when the balance is the same.
pub fn set_balance(c: &mut Card, now_balance: &str, at: i64) {
    if c.balance == now_balance {
        return;
    }
    c.history.push(Line {
        at,
        was: c.balance.clone(),
        now: now_balance.to_string(),
    });
    let extra = c.history.len().saturating_sub(MAX_LINES);
    c.history.drain(..extra);
    c.balance = now_balance.to_string();
}

/// "Take it off": the line goes; the balance stays as it is now.
pub fn take_off(c: &mut Card, index: usize) -> bool {
    if index >= c.history.len() {
        return false;
    }
    c.history.remove(index);
    true
}

/// A line as it shows: what happened, the day, and what was left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// "Started with $50.00", "Spent $22.50", "Used 300 points", "Added $20.00".
    pub what: String,
    /// "3 December 2026".
    pub day: String,
    /// "$27.50 left".
    pub left: String,
}

fn amount(c: &Card, v: Dec, r: &Region) -> String {
    if c.is_money() {
        format::money(v, &c.unit, r)
    } else {
        balance::write(v, false)
    }
}

/// Every line as it shows, newest first.
pub fn shown(c: &Card, r: &Region) -> Vec<Shown> {
    c.history
        .iter()
        .rev()
        .map(|l| {
            let now = balance::parse(&l.now).unwrap_or(Dec::ZERO);
            let left = if c.is_money() {
                fill("w_hist_left", &[&amount(c, now, r)])
            } else {
                fill("w_hist_points_left", &[&amount(c, now, r)])
            };
            let what = match balance::parse(&l.was) {
                None => fill("w_hist_started", &[&amount(c, now, r)]),
                Some(was) => {
                    let spent = balance::spent_for(was, now);
                    let added = balance::spent_for(now, was);
                    match (spent.signum() > 0, c.is_money()) {
                        (true, true) => fill("w_hist_spent", &[&amount(c, spent, r)]),
                        (true, false) => fill("w_hist_used", &[&amount(c, spent, r)]),
                        (false, true) => fill("w_hist_added", &[&amount(c, added, r)]),
                        (false, false) => fill("w_hist_added_points", &[&amount(c, added, r)]),
                    }
                }
            };
            Shown {
                what,
                day: format::long_date(l.at, &r.tz),
                left,
            }
        })
        .collect()
}

/// The note under the history.
pub fn note() -> String {
    w("w_hist_note")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAY: i64 = 86_400_000;
    const NOW: i64 = 1_797_204_600_000;

    #[test]
    fn lines_added_capped_and_taken_off() {
        let mut c = Card::new("Gift", 0);
        c.unit = "AUD".into();
        set_balance(&mut c, "50.00", NOW - 11 * DAY);
        set_balance(&mut c, "27.50", NOW - 11 * DAY + DAY);
        set_balance(&mut c, "27.50", NOW);
        assert_eq!(c.history.len(), 2);
        let r = Region::default();
        let s = shown(&c, &r);
        assert_eq!(
            s[0],
            Shown {
                what: "Spent $22.50".into(),
                day: "4 December 2026".into(),
                left: "$27.50 left".into()
            }
        );
        assert_eq!(s[1].what, "Started with $50.00");
        set_balance(&mut c, "47.50", NOW);
        assert_eq!(shown(&c, &r)[0].what, "Added $20.00");
        assert!(take_off(&mut c, 1));
        assert_eq!(c.balance, "47.50");
        assert!(!take_off(&mut c, 9));
        for n in 0..60 {
            set_balance(&mut c, &n.to_string(), n);
        }
        assert_eq!(c.history.len(), MAX_LINES);
        assert_eq!(c.history[0].now, "10");
        assert_eq!(
            note(),
            "Each Update balance is kept here. Hold a line to take it off if it was a mistake."
        );
    }

    #[test]
    fn points() {
        let mut c = Card::new("Points", 0);
        c.unit = "points".into();
        c.balance = "1240".into();
        set_balance(&mut c, "940", NOW);
        assert_eq!(shown(&c, &Region::default())[0].what, "Used 300 points");
        assert_eq!(shown(&c, &Region::default())[0].left, "940 points left");
    }

    #[test]
    fn read_and_written() {
        let v = json!([{"at": 1, "was": "", "now": "50.00"}, {"was": "x"}, 3, {"at": "2", "was": 50, "now": "40"}]);
        let lines = from_json(&v);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].was, "50");
        assert_eq!(
            to_json(&lines[..1]),
            json!([{"at": 1, "was": "", "now": "50.00"}])
        );
        assert!(from_json(&json!("no")).is_empty());
    }
}
