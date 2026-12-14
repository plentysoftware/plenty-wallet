//! Reminders (0.20.4's `WalletWork.remind`, `Reminders` and `PassAlarms`): a pass on the day at its lead time (a
//! flight 3 hours before, anything else 2, as the settings say), a card about to run out, and a gift card running
//! low or running out with money on it; each once (`reminded_<key>`, this phone's own). Never an ID card's number.

use crate::balance;
use crate::format::{self, Region};
use crate::json::java_hash;
use crate::record::Card;
use crate::settings::Settings;
use crate::words::{count, fill};

/// The everyday reminders' channel.
pub const CHANNEL_REMINDERS: &str = "wallet_reminders";
/// The on-the-day channel, a step louder.
pub const CHANNEL_TODAY: &str = "wallet_today";
/// The background check's name and how often it runs (hours).
pub const WORK_NAME: &str = "wallet";
/// How often the background check runs.
pub const WORK_HOURS: i64 = 3;
/// An alarm is never set closer than this (ms).
pub const ALARM_SOONEST_MS: i64 = 5_000;
const DAY: i64 = 86_400_000;
const MINUTE: i64 = 60_000;

/// A reminder to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    /// Its key (kept as `reminded_<key>` once shown).
    pub key: String,
    /// The card it opens.
    pub card_id: String,
    /// The card's name.
    pub title: String,
    /// What it says.
    pub text: String,
    /// On the day of a pass: its own channel and a Show pass button.
    pub today: bool,
}

impl Reminder {
    /// The notification's id (Java's hash of the key, as 0.20.4).
    pub fn notification_id(&self) -> i32 {
        java_hash(&self.key)
    }

    /// Its channel.
    pub fn channel(&self) -> &'static str {
        if self.today {
            CHANNEL_TODAY
        } else {
            CHANNEL_REMINDERS
        }
    }
}

/// How long before a pass its on-the-day reminder comes (ms).
pub fn lead_ms(is_flight: bool, s: &Settings) -> i64 {
    (if is_flight {
        s.flight_lead
    } else {
        s.event_lead
    }) * MINUTE
}

/// "In 3 hours · 10:58 pm · Gate 4": how long, the time, where.
pub fn pass_text(c: &Card, at: i64, now: i64, r: &Region) -> String {
    let mins = ((at - now + 59_999) / MINUTE).max(0);
    let in_words = if mins >= 90 {
        count("w_in_hours", (mins + 30) / 60)
    } else {
        count("w_in_minutes", mins)
    };
    [in_words, format::time(at, r), c.where_.clone()]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The reminders due now that haven't come yet (`reminded`), for cards not archived. `is_flight` says whether a
/// card's pass is a flight.
pub fn due(
    cards: &[&Card],
    s: &Settings,
    now: i64,
    r: &Region,
    is_flight: &dyn Fn(&Card) -> bool,
    reminded: &dyn Fn(&str) -> bool,
) -> Vec<Reminder> {
    let mut out = Vec::new();
    for c in cards.iter().filter(|c| !c.archived && !c.deleted) {
        let mut add = |key: String, text: String, today: bool| {
            if !reminded(&key) && !out.iter().any(|x: &Reminder| x.key == key) {
                out.push(Reminder {
                    key,
                    card_id: c.id.clone(),
                    title: c.name.clone(),
                    text,
                    today,
                });
            }
        };
        if let Some(at) = c.when_at {
            if s.pass_reminders && at > now && at - now <= lead_ms(is_flight(c), s) + MINUTE {
                add(
                    format!("pass-{}-{at}", c.id),
                    pass_text(c, at, now, r),
                    true,
                );
            }
        }
        let ex = c.expiry;
        if let Some(ex) = ex {
            if s.expiry_days > 0 && ex > now && ex - now < s.expiry_days * DAY {
                add(
                    format!("expiry-{}-{ex}", c.id),
                    fill("w_remind_expiry", &[&format::date(ex, r)]),
                    false,
                );
            }
        }
        if s.gift_reminders && c.is_money() && c.is_mine() {
            if is_low(c, s.gift_low) {
                add(
                    format!("low-{}-{}", c.id, c.balance),
                    fill("w_remind_low", &[&format::balance_text(c, r)]),
                    false,
                );
            }
            let money_left = c.balance_value().is_some_and(|v| v.signum() > 0);
            if let Some(ex) = ex {
                if ex > now && ex - now < 30 * DAY && money_left {
                    add(
                        format!("giftexp-{}-{ex}", c.id),
                        fill(
                            "w_remind_gift_expiry",
                            &[&format::balance_text(c, r), &format::date(ex, r)],
                        ),
                        false,
                    );
                }
            }
        }
    }
    out
}

/// A money card at or under `low` with something still on it.
pub fn is_low(c: &Card, low: i64) -> bool {
    match c.balance_value() {
        Some(v) => {
            c.is_money()
                && v.signum() > 0
                && v.cmp_to(balance::Dec::whole(low)) != std::cmp::Ordering::Greater
        }
        None => false,
    }
}

/// When the next on-the-day reminder is due (the alarm that brings it on time), or nothing.
pub fn next_alarm(
    cards: &[&Card],
    s: &Settings,
    now: i64,
    is_flight: &dyn Fn(&Card) -> bool,
    reminded: &dyn Fn(&str) -> bool,
) -> Option<i64> {
    if !s.pass_reminders {
        return None;
    }
    cards
        .iter()
        .filter(|c| !c.archived && !c.deleted)
        .filter_map(|c| {
            let at = c.when_at.filter(|at| *at > now)?;
            if reminded(&format!("pass-{}-{at}", c.id)) {
                return None;
            }
            Some((at - lead_ms(is_flight(c), s)).max(now + ALARM_SOONEST_MS))
        })
        .min()
}

/// On the day of a pass: from its lead time before until an hour after its time (the widget's first slot and the
/// tile, handover §6.4).
pub fn on_the_day(c: &Card, s: &Settings, now: i64, is_flight: bool) -> bool {
    match c.when_at {
        Some(at) => now >= at - lead_ms(is_flight, s) && now <= at + 60 * MINUTE,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{ID, PASS};

    const NOW: i64 = 1_797_204_600_000;
    const HOUR: i64 = 3_600_000;

    fn pass(id: &str, at: i64) -> Card {
        let mut c = Card::new("Flight to Melbourne", 0);
        c.id = id.into();
        c.kind = PASS.into();
        c.when_at = Some(at);
        c.where_ = "Gate 4".into();
        c
    }

    #[test]
    fn the_words() {
        let r = Region::default();
        let c = pass("p", NOW + 3 * HOUR);
        assert_eq!(
            pass_text(&c, NOW + 3 * HOUR, NOW, &r),
            "In 3 hours · 12:30 pm · Gate 4"
        );
        assert_eq!(
            pass_text(&c, NOW + 89 * MINUTE, NOW, &r),
            "In 89 minutes · 10:59 am · Gate 4"
        );
        assert_eq!(
            pass_text(&c, NOW + 30_001, NOW, &r),
            "In 1 minute · 9:30 am · Gate 4"
        );
        assert_eq!(
            pass_text(&c, NOW + 150 * MINUTE, NOW, &r),
            "In 3 hours · 12:00 pm · Gate 4"
        );
    }

    #[test]
    fn whats_due() {
        let r = Region::default();
        let s = Settings::default();
        let flight = pass("f", NOW + 3 * HOUR);
        let game = pass("g", NOW + 3 * HOUR);
        let mut expiring = Card::new("Library", 0);
        expiring.id = "e".into();
        expiring.expiry = Some(NOW + 13 * 86_400_000);
        let mut gift = Card::new("Gift", 0);
        gift.id = "gc".into();
        gift.balance = "8.00".into();
        gift.unit = "AUD".into();
        gift.expiry = Some(NOW + 20 * 86_400_000);
        let mut archived = pass("a", NOW + HOUR);
        archived.archived = true;
        let mut id = Card::new("Licence", 0);
        id.kind = ID.into();
        id.number = "SECRET".into();
        id.expiry = Some(NOW + 86_400_000);
        let cards = [&flight, &game, &expiring, &gift, &archived, &id];
        let is_flight = |c: &Card| c.id == "f";
        let none = |_: &str| false;
        let d = due(&cards, &s, NOW, &r, &is_flight, &none);
        let keys: Vec<&str> = d.iter().map(|x| x.key.as_str()).collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
        assert!(keys.contains(&format!("pass-f-{}", NOW + 3 * HOUR).as_str()));
        assert!(!keys.iter().any(|k| k.starts_with("pass-g")));
        assert!(keys.iter().any(|k| k.starts_with("expiry-e-")));
        let f = &d[0];
        assert!(f.today && f.channel() == "wallet_today");
        assert_eq!(f.notification_id(), java_hash(&f.key));
        let exp = d.iter().find(|x| x.key.starts_with("expiry-e")).unwrap();
        assert_eq!(exp.text, "Runs out on 27/12/2026");
        assert!(d.iter().all(|x| !x.text.contains("SECRET")));
        // gift reminders are off by default
        let mut s2 = s.clone();
        s2.gift_reminders = true;
        let d2 = due(&cards, &s2, NOW, &r, &is_flight, &none);
        assert!(d2
            .iter()
            .any(|x| x.key == "low-gc-8.00" && x.text == "Running low: $8.00 left"));
        assert!(d2.iter().any(|x| x.key.starts_with("giftexp-gc-")
            && x.text == "$8.00 left, and it runs out on 03/01/2027"));
        // once each
        let shown = |k: &str| k.starts_with("pass-") || k.starts_with("expiry-");
        assert!(due(&cards, &s, NOW, &r, &is_flight, &shown).is_empty());
        let mut off = s.clone();
        off.pass_reminders = false;
        off.expiry_days = 0;
        assert!(due(&cards, &off, NOW, &r, &is_flight, &none)
            .iter()
            .all(|x| !x.today && !x.key.starts_with("expiry")));
    }

    #[test]
    fn low_and_alarms() {
        let mut g = Card::new("Gift", 0);
        g.unit = "AUD".into();
        g.balance = "10".into();
        assert!(is_low(&g, 10));
        g.balance = "10.01".into();
        assert!(!is_low(&g, 10));
        g.balance = "0".into();
        assert!(!is_low(&g, 10));
        g.unit = "points".into();
        g.balance = "5".into();
        assert!(!is_low(&g, 10));
        let s = Settings::default();
        let a = pass("a", NOW + 5 * HOUR);
        let b = pass("b", NOW + HOUR);
        let no = |_: &Card| false;
        let none = |_: &str| false;
        assert_eq!(
            next_alarm(&[&a, &b], &s, NOW, &no, &none),
            Some(NOW + ALARM_SOONEST_MS)
        );
        assert_eq!(next_alarm(&[&a], &s, NOW, &no, &none), Some(NOW + 3 * HOUR));
        assert_eq!(
            next_alarm(&[&a], &s, NOW, &|_: &Card| true, &none),
            Some(NOW + 2 * HOUR)
        );
        let done = |k: &str| k.starts_with("pass-a");
        assert_eq!(next_alarm(&[&a], &s, NOW, &no, &done), None);
        assert!(on_the_day(&a, &s, NOW + 3 * HOUR, false));
        assert!(!on_the_day(&a, &s, NOW + 2 * HOUR, false));
        assert!(on_the_day(&a, &s, NOW + 2 * HOUR, true));
        assert!(on_the_day(&a, &s, NOW + 6 * HOUR, false));
        assert!(!on_the_day(&a, &s, NOW + 6 * HOUR + 1, false));
    }
}
