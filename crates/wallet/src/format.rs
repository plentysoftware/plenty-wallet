//! Dates, times and money the way 0.20.4 showed them (`WalletFormat`, `CardFace`): the date in Format's pattern,
//! the time on the 12 or 24-hour clock, a pass's time as "Today, 10:58 pm", money in its currency. The phone's
//! zone, Format's date pattern, the clock and the currency come from the caller ([`Region`], filled from Plenty
//! Core's region settings).

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::balance::{self, Dec};
use crate::record::Card;
use crate::words::{fill, w};

/// What Format and the phone say.
#[derive(Debug, Clone)]
pub struct Region {
    /// The phone's time zone.
    pub tz: TimeZone,
    /// Format's date pattern ("dd/MM/yyyy", "d MMMM yyyy"...).
    pub date_pattern: String,
    /// The 24-hour clock.
    pub use_24_hour: bool,
    /// Format's currency ("AUD").
    pub currency: String,
}

impl Default for Region {
    /// Australia's: Brisbane, "dd/MM/yyyy", 12-hour, AUD.
    fn default() -> Self {
        Region {
            tz: TimeZone::get("Australia/Brisbane").unwrap_or(TimeZone::UTC),
            date_pattern: "dd/MM/yyyy".into(),
            use_24_hour: false,
            currency: "AUD".into(),
        }
    }
}

/// The day a moment falls on, here.
pub fn day_of(at: i64, tz: &TimeZone) -> Option<Date> {
    Some(
        Timestamp::from_millisecond(at)
            .ok()?
            .to_zoned(tz.clone())
            .date(),
    )
}

/// Midnight at the start of a day, here (ms).
pub fn start_of(day: Date, tz: &TimeZone) -> Option<i64> {
    Some(day.to_zoned(tz.clone()).ok()?.timestamp().as_millisecond())
}

/// Days from today to the day of `at` (0 today, 1 tomorrow, -1 yesterday).
pub fn day_diff(at: i64, now: i64, tz: &TimeZone) -> i64 {
    match (day_of(at, tz), day_of(now, tz)) {
        (Some(a), Some(b)) => i64::from((a - b).get_days()),
        _ => 0,
    }
}

/// A date in a Java `SimpleDateFormat` pattern: `d`, `dd`, `M`, `MM`, `MMM`, `MMMM`, `yy`, `yyyy`, `EEE`,
/// `EEEE`, text in quotes, anything else as it is.
pub fn date_in(day: Date, pattern: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let mut n = 1;
        while chars.get(i + n) == Some(&c) {
            n += 1;
        }
        if c == '\'' {
            // quoted text, '' is a quote
            let mut j = i + 1;
            if chars.get(j) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            while let Some(&q) = chars.get(j) {
                if q == '\'' {
                    break;
                }
                out.push(q);
                j += 1;
            }
            i = j + 1;
            continue;
        }
        let m = day.month();
        let piece = match (c, n) {
            ('d', 1) => day.day().to_string(),
            ('d', _) => format!("{:02}", day.day()),
            ('M', 1) => m.to_string(),
            ('M', 2) => format!("{m:02}"),
            ('M', 3) => w(&format!("w_mon_{m}")),
            ('M', _) => w(&format!("w_mon_full_{m}")),
            ('y', 2) => format!("{:02}", day.year().rem_euclid(100)),
            ('y', _) => day.year().to_string(),
            ('E', 1..=3) => w(&format!("w_wd_{}", day.weekday().to_monday_one_offset())),
            ('E', _) => w(&format!(
                "w_wd_full_{}",
                day.weekday().to_monday_one_offset()
            )),
            _ => std::iter::repeat_n(c, n).collect(),
        };
        out.push_str(&piece);
        i += n;
    }
    out
}

/// A moment's date in Format's pattern (0.20.4's `WalletFormat.date`).
pub fn date(at: i64, r: &Region) -> String {
    day_of(at, &r.tz)
        .map(|d| date_in(d, &r.date_pattern))
        .unwrap_or_default()
}

/// "3 December 2026": the long date the balance history and notifications read in.
pub fn long_date(at: i64, tz: &TimeZone) -> String {
    day_of(at, tz)
        .map(|d| date_in(d, "d MMMM yyyy"))
        .unwrap_or_default()
}

/// "10:58 pm" or "22:58" (0.20.4's `WalletFormat.time`: "h:mm a" or "HH:mm").
pub fn time(at: i64, r: &Region) -> String {
    let Ok(t) = Timestamp::from_millisecond(at) else {
        return String::new();
    };
    let z = t.to_zoned(r.tz.clone());
    let (h, m) = (z.hour(), z.minute());
    if r.use_24_hour {
        format!("{h:02}:{m:02}")
    } else {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        let ap = w(if h < 12 { "w_am" } else { "w_pm" });
        format!("{h12}:{m:02} {ap}")
    }
}

/// A pass's time (0.20.4's `whenText`): "Today, 7:05 pm", "Tomorrow, 7:05 am", "Fri 5 Dec, 7:05 am".
pub fn when_text(at: i64, now: i64, r: &Region) -> String {
    let t = time(at, r);
    match day_diff(at, now, &r.tz) {
        0 => fill("w_today_at", &[&t]),
        1 => fill("w_tomorrow_at", &[&t]),
        _ => {
            let d = day_of(at, &r.tz)
                .map(|d| date_in(d, "EEE d MMM"))
                .unwrap_or_default();
            format!("{d}, {t}")
        }
    }
}

/// The symbol a currency shows with when it's Format's own money.
fn symbol(code: &str) -> Option<&'static str> {
    Some(match code {
        "AUD" | "NZD" | "USD" | "CAD" | "SGD" | "HKD" => "$",
        "GBP" => "£",
        "EUR" => "€",
        "JPY" | "CNY" => "¥",
        "INR" => "₹",
        _ => return None,
    })
}

/// How many decimals a currency shows.
fn decimals(code: &str) -> i32 {
    match code {
        "JPY" | "KRW" | "VND" | "ISK" | "CLP" => 0,
        _ => 2,
    }
}

fn grouped(plain: &str) -> String {
    let (int, frac) = match plain.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (plain, None),
    };
    let mut out = String::new();
    let digits: Vec<char> = int.chars().collect();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*c);
    }
    match frac {
        Some(f) => format!("{out}.{f}"),
        None => out,
    }
}

/// An amount in a currency: "$27.50" in Format's own money, "USD 27.50" in any other.
pub fn money(amount: Dec, code: &str, r: &Region) -> String {
    let body = grouped(&amount.rounded(decimals(code)).plain());
    match symbol(code) {
        Some(s) if code == r.currency => format!("{s}{body}"),
        _ => format!("{code} {body}"),
    }
}

/// A whole amount in Format's money ("$10"), for Running low at.
pub fn money_whole(amount: i64, r: &Region) -> String {
    let body = grouped(&amount.to_string());
    match symbol(&r.currency) {
        Some(s) => format!("{s}{body}"),
        None => format!("{} {body}", r.currency),
    }
}

/// A card's balance as it shows (0.20.4's `balanceText`): "1240 pts", "$27.50", or as written with its unit.
pub fn balance_text(c: &Card, r: &Region) -> String {
    let unit = c.unit.as_str();
    if unit.is_empty() {
        c.balance.clone()
    } else if unit.eq_ignore_ascii_case("points") || unit.eq_ignore_ascii_case("pts") {
        format!("{} pts", c.balance)
    } else if balance::is_currency(unit) {
        match Dec::parse(&c.balance.replace(',', "")) {
            Some(v) => money(v, unit, r),
            None => format!("{} {unit}", c.balance),
        }
    } else {
        format!("{} {unit}", c.balance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Monday 14 December 2026, 9:30 am in Brisbane
    const NOW: i64 = 1_797_204_600_000;

    fn r() -> Region {
        Region::default()
    }

    #[test]
    fn dates_and_times() {
        let r = r();
        assert_eq!(date(NOW, &r), "14/12/2026");
        assert_eq!(long_date(NOW, &r.tz), "14 December 2026");
        assert_eq!(time(NOW, &r), "9:30 am");
        assert_eq!(time(NOW + 13 * 3_600_000, &r), "10:30 pm");
        assert_eq!(time(NOW + 3 * 3_600_000 - 1_800_000, &r), "12:00 pm");
        let r24 = Region {
            use_24_hour: true,
            ..Region::default()
        };
        assert_eq!(time(NOW + 13 * 3_600_000, &r24), "22:30");
        let d = day_of(NOW, &r.tz).unwrap();
        assert_eq!(
            date_in(d, "EEEE d MMM yy 'at' M/d"),
            "Monday 14 Dec 26 at 12/14"
        );
    }

    #[test]
    fn a_pass_time() {
        let r = r();
        assert_eq!(when_text(NOW + 3_600_000, NOW, &r), "Today, 10:30 am");
        assert_eq!(when_text(NOW + 86_400_000, NOW, &r), "Tomorrow, 9:30 am");
        assert_eq!(
            when_text(NOW + 4 * 86_400_000, NOW, &r),
            "Fri 18 Dec, 9:30 am"
        );
        assert_eq!(day_diff(NOW - 86_400_000, NOW, &r.tz), -1);
    }

    #[test]
    fn money_and_balances() {
        let r = r();
        assert_eq!(money(Dec::parse("27.5").unwrap(), "AUD", &r), "$27.50");
        assert_eq!(money(Dec::parse("1240").unwrap(), "AUD", &r), "$1,240.00");
        assert_eq!(money(Dec::parse("27.5").unwrap(), "USD", &r), "USD 27.50");
        assert_eq!(money(Dec::parse("500").unwrap(), "JPY", &r), "JPY 500");
        assert_eq!(money_whole(10, &r), "$10");
        let mut c = Card::new("Gift", 0);
        c.balance = "27.50".into();
        c.unit = "AUD".into();
        assert_eq!(balance_text(&c, &r), "$27.50");
        c.unit = "points".into();
        c.balance = "1240".into();
        assert_eq!(balance_text(&c, &r), "1240 pts");
        c.unit = "".into();
        assert_eq!(balance_text(&c, &r), "1240");
        c.unit = "stamps".into();
        assert_eq!(balance_text(&c, &r), "1240 stamps");
        c.unit = "AUD".into();
        c.balance = "lots".into();
        assert_eq!(balance_text(&c, &r), "lots AUD");
    }
}
