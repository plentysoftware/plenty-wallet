//! Add to calendar (0.20.4's `WalletCalendar`): a pass's day and time, or the day a card runs out. With Plenty
//! Connect it goes onto the person's own calendar on the server (a card running out with a reminder two weeks
//! before); without it, the phone's calendar chooser. Never a card's number or barcode: the name, the date and a
//! note only.

use crate::format::{self, Region};
use crate::record::Card;
use crate::words::{fill, w};

/// How long a pass's event lasts (passes give a start, not an end): two hours.
pub const EVENT_LENGTH_MS: i64 = 2 * 60 * 60 * 1000;
/// The reminder a card running out gets on Plenty Connect: 14 days before (minutes).
pub const EXPIRY_REMINDER_MINUTES: i64 = 14 * 24 * 60;

/// Which date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A pass's day and time.
    Event,
    /// The day a card runs out.
    Expiry,
}

impl What {
    /// Its words in the "which date" choice.
    pub fn words(self) -> String {
        w(match self {
            What::Event => "w_cal_pick_event",
            What::Expiry => "w_cal_pick_expiry",
        })
    }
}

/// What a card can put in a calendar: its time, its expiry, both or neither ("This card has no date to add.").
pub fn choices(c: &Card) -> Vec<What> {
    let mut v = Vec::new();
    if c.when_at.is_some() {
        v.push(What::Event);
    }
    if c.expiry.is_some() {
        v.push(What::Expiry);
    }
    v
}

/// An event for the calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Its title (the card's name, or "FreshMart runs out").
    pub title: String,
    /// Start (ms). An all-day event starts at the day's midnight in UTC (Android's calendar rule).
    pub start: i64,
    /// End (ms).
    pub end: i64,
    /// All day.
    pub all_day: bool,
    /// Where (a pass's Where).
    pub location: Option<String>,
    /// The note: "Your pass is in Plenty Wallet." or "There's $27.50 left on it. Added from Plenty Wallet."
    pub notes: String,
    /// A reminder before (minutes), only the Plenty Connect way.
    pub reminder_minutes: Option<i64>,
    /// Busy (a pass) or free (a card running out).
    pub busy: bool,
}

/// The day of `at` here, as that day's midnight in UTC.
pub fn all_day_start(at: i64, r: &Region) -> i64 {
    format::day_of(at, &r.tz)
        .and_then(|d| format::start_of(d, &jiff::tz::TimeZone::UTC))
        .unwrap_or(at)
}

fn expiry_note(c: &Card, r: &Region) -> String {
    let money = c.is_money() && c.balance_value().is_some_and(|v| v.signum() > 0);
    if money {
        fill("w_cal_expiry_money", &[&format::balance_text(c, r)])
    } else {
        w("w_cal_expiry_note")
    }
}

/// What goes to the person's calendar on Plenty Connect (0.20.4's `event`): a pass for two hours with no reminder
/// (Wallet has its own), a card running out all day with a reminder two weeks before.
pub fn for_server(c: &Card, what: What, r: &Region) -> Event {
    match what {
        What::Event => {
            let at = c.when_at.unwrap_or(0);
            Event {
                title: c.name.clone(),
                start: at,
                end: at + EVENT_LENGTH_MS,
                all_day: false,
                location: Some(c.where_.clone()).filter(|w| !w.trim().is_empty()),
                notes: w("w_cal_event_note"),
                reminder_minutes: None,
                busy: true,
            }
        }
        What::Expiry => {
            let at = c.expiry.unwrap_or(0);
            Event {
                title: fill("w_cal_expiry_title", &[&c.name]),
                start: at,
                end: at,
                all_day: true,
                location: None,
                notes: expiry_note(c, r),
                reminder_minutes: Some(EXPIRY_REMINDER_MINUTES),
                busy: false,
            }
        }
    }
}

/// What the phone's calendar chooser is handed (0.20.4's `intent`): a pass's two hours, or the whole day it runs
/// out (midnight to midnight, UTC), never a reminder.
pub fn for_chooser(c: &Card, what: What, r: &Region) -> Event {
    let mut e = for_server(c, what, r);
    e.reminder_minutes = None;
    if what == What::Expiry {
        let day = all_day_start(c.expiry.unwrap_or(0), r);
        e.start = day;
        e.end = day + 86_400_000;
    }
    e
}

/// What to say once it's on the calendar on Plenty Connect.
pub fn added_words(e: &Event) -> String {
    w(if e.reminder_minutes.is_some() {
        "w_cal_added_reminder"
    } else {
        "w_cal_added"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_204_600_000;

    #[test]
    fn never_a_number() {
        let r = Region::default();
        let mut c = Card::new("Flight", 0);
        c.number = "SECRET123".into();
        assert!(choices(&c).is_empty());
        c.when_at = Some(NOW);
        c.where_ = "Gate 4".into();
        c.expiry = Some(NOW);
        assert_eq!(choices(&c), [What::Event, What::Expiry]);
        assert_eq!(What::Expiry.words(), "The day it runs out");
        let e = for_server(&c, What::Event, &r);
        assert_eq!(
            (
                e.start,
                e.end,
                e.location.as_deref(),
                e.notes.as_str(),
                e.busy
            ),
            (
                NOW,
                NOW + EVENT_LENGTH_MS,
                Some("Gate 4"),
                "Your pass is in Plenty Wallet.",
                true
            )
        );
        assert_eq!(added_words(&e), "Added to your calendar on Plenty Connect.");
        let x = for_server(&c, What::Expiry, &r);
        assert_eq!(
            (
                x.title.as_str(),
                x.all_day,
                x.reminder_minutes,
                x.notes.as_str()
            ),
            (
                "Flight runs out",
                true,
                Some(20_160),
                "Added from Plenty Wallet."
            )
        );
        assert!(added_words(&x).ends_with("with a reminder two weeks before."));
        let ch = for_chooser(&c, What::Expiry, &r);
        // Monday 14 December in Brisbane, as midnight UTC
        assert_eq!(
            (ch.start, ch.end - ch.start, ch.reminder_minutes),
            (1_797_206_400_000, 86_400_000, None)
        );
        for e in [e, x, ch] {
            assert!(!format!("{e:?}").contains("SECRET123"));
        }
        c.balance = "27.50".into();
        c.unit = "AUD".into();
        assert_eq!(
            for_server(&c, What::Expiry, &r).notes,
            "There's $27.50 left on it. Added from Plenty Wallet."
        );
    }
}
