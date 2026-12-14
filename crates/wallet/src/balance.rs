//! A card's balance, worked out (0.20.4's `Balance`): type what's left on the card or what you spent, and the other
//! follows. Money keeps its cents; points stay whole. Numbers are exact decimals (as Java's `BigDecimal`), never
//! floating point.

use std::cmp::Ordering;

/// An exact decimal: `units` × 10^-`scale`.
#[derive(Debug, Clone, Copy)]
pub struct Dec {
    units: i128,
    scale: i32,
}

/// The furthest a scale may go either way (a balance is at most 18 characters, so this is plenty).
const MAX_SCALE: i32 = 18;

fn pow10(n: i32) -> Option<i128> {
    10i128.checked_pow(u32::try_from(n).ok()?)
}

impl Dec {
    /// Nothing.
    pub const ZERO: Dec = Dec { units: 0, scale: 0 };

    /// A whole number.
    pub fn whole(n: i64) -> Dec {
        Dec {
            units: i128::from(n),
            scale: 0,
        }
    }

    /// Java's `BigDecimal(String)`: an optional sign, digits with at most one point, an optional exponent.
    pub fn parse(text: &str) -> Option<Dec> {
        let (mantissa, exp) = match text.find(['e', 'E']) {
            Some(p) => (text.get(..p)?, text.get(p + 1..)?.parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (neg, digits) = match mantissa.as_bytes().first() {
            Some(b'-') => (true, mantissa.get(1..)?),
            Some(b'+') => (false, mantissa.get(1..)?),
            _ => (false, mantissa),
        };
        let (int, frac) = match digits.find('.') {
            Some(p) => (digits.get(..p)?, digits.get(p + 1..)?),
            None => (digits, ""),
        };
        if int.is_empty() && frac.is_empty() {
            return None;
        }
        if !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let all = format!("{int}{frac}");
        let units: i128 = all.parse().ok()?;
        let scale = i32::try_from(frac.len()).ok()?.checked_sub(exp)?;
        if !(-MAX_SCALE..=MAX_SCALE).contains(&scale) {
            return None;
        }
        Some(Dec {
            units: if neg { -units } else { units },
            scale,
        })
    }

    /// -1, 0 or 1.
    pub fn signum(self) -> i32 {
        match self.units.cmp(&0) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    fn at_scale(self, scale: i32) -> Option<i128> {
        self.units.checked_mul(pow10(scale - self.scale)?)
    }

    fn common(a: Dec, b: Dec) -> Option<(i128, i128, i32)> {
        let s = a.scale.max(b.scale);
        Some((a.at_scale(s)?, b.at_scale(s)?, s))
    }

    /// `self - other`, or nothing if it can't be held.
    pub fn minus(self, other: Dec) -> Option<Dec> {
        let (a, b, s) = Dec::common(self, other)?;
        Some(Dec {
            units: a.checked_sub(b)?,
            scale: s,
        })
    }

    /// The larger of the two.
    pub fn max(self, other: Dec) -> Dec {
        if self.cmp_to(other) == Ordering::Less {
            other
        } else {
            self
        }
    }

    /// Compares the values (as `BigDecimal.compareTo`, so 1.0 equals 1).
    pub fn cmp_to(self, other: Dec) -> Ordering {
        match Dec::common(self, other) {
            Some((a, b, _)) => a.cmp(&b),
            None => self.signum().cmp(&other.signum()),
        }
    }

    /// Rounded to `scale` places, halves away from nothing (Java's `HALF_UP`).
    pub fn rounded(self, scale: i32) -> Dec {
        if scale >= self.scale {
            return match self.at_scale(scale) {
                Some(units) => Dec { units, scale },
                None => self,
            };
        }
        let Some(div) = pow10(self.scale - scale) else {
            return Dec::ZERO;
        };
        let q = self.units / div;
        let r = self.units % div;
        let up = r.abs() * 2 >= div;
        let units = if up { q + self.units.signum() } else { q };
        Dec { units, scale }
    }

    /// Java's `stripTrailingZeros`, then never a negative scale.
    pub fn stripped(self) -> Dec {
        let mut d = self;
        if d.units == 0 {
            return Dec::ZERO;
        }
        while d.units % 10 == 0 && d.scale > 0 {
            d.units /= 10;
            d.scale -= 1;
        }
        if d.scale < 0 {
            return d.rounded(0);
        }
        d
    }

    /// Java's `toPlainString`.
    pub fn plain(self) -> String {
        let neg = self.units < 0;
        let digits = self.units.unsigned_abs().to_string();
        let body = if self.scale <= 0 {
            let zeros = usize::try_from(-self.scale).unwrap_or(0);
            format!("{digits}{}", "0".repeat(zeros))
        } else {
            let s = usize::try_from(self.scale).unwrap_or(0);
            let padded = format!("{digits:0>width$}", width = s + 1);
            let cut = padded.len() - s;
            format!(
                "{}.{}",
                padded.get(..cut).unwrap_or("0"),
                padded.get(cut..).unwrap_or("")
            )
        };
        if neg {
            format!("-{body}")
        } else {
            body
        }
    }
}

/// A currency, as 0.20.4 knew one: three capital letters ("AUD").
pub fn is_currency(unit: &str) -> bool {
    unit.len() == 3 && unit.bytes().all(|b| b.is_ascii_uppercase())
}

/// "1,240", "$25.50", " 25 " → a number; anything else (or under nothing) → nothing.
pub fn parse(text: &str) -> Option<Dec> {
    let t: String = text
        .trim()
        .chars()
        .filter(|c| *c != ',' && *c != ' ')
        .collect();
    let t = t.trim_start_matches(['$', '£', '€', '¥']);
    if t.is_empty() || crate::json::len_utf16(t) > 18 {
        return None;
    }
    Dec::parse(t).filter(|d| d.signum() >= 0)
}

/// What's left after spending `spent` of `was`. Never under nothing.
pub fn left_after(was: Dec, spent: Dec) -> Dec {
    was.minus(spent).unwrap_or(Dec::ZERO).max(Dec::ZERO)
}

/// What was spent, when `left` is what's on the card now. Never under nothing.
pub fn spent_for(was: Dec, left: Dec) -> Dec {
    was.minus(left).unwrap_or(Dec::ZERO).max(Dec::ZERO)
}

/// Written the way it's kept: money with two decimals ("22.50"), points as whole numbers when they are.
pub fn write(value: Dec, money: bool) -> String {
    if money {
        value.rounded(2).plain()
    } else {
        value.stripped().plain()
    }
}

/// Update balance: what the card holds after the dialog, from "how much is left" (first) or "how much did you
/// spend", written as it's kept. Nothing when neither box holds a number.
pub fn after_update(was: &str, left: &str, spent: &str, money: bool) -> Option<String> {
    let before = parse(was).unwrap_or(Dec::ZERO);
    let v = parse(left).or_else(|| parse(spent).map(|s| left_after(before, s)))?;
    Some(write(v, money))
}

/// The other box, filled in as you type in one: typing what's left fills what was spent, and the other way.
pub fn other_box(was: &str, typed: &str, typed_left: bool, money: bool) -> String {
    let before = parse(was).unwrap_or(Dec::ZERO);
    match parse(typed) {
        Some(v) if typed_left => write(spent_for(before, v), money),
        Some(v) => write(left_after(before, v), money),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Dec {
        Dec::parse(s).unwrap()
    }

    #[test]
    fn parsing_as_0_20_4() {
        assert_eq!(parse("1,240").unwrap().plain(), "1240");
        assert_eq!(parse(" $25.50 ").unwrap().plain(), "25.50");
        assert_eq!(parse("£5").unwrap().plain(), "5");
        assert_eq!(parse("1 000").unwrap().plain(), "1000");
        assert_eq!(parse(".5").unwrap().plain(), "0.5");
        assert_eq!(parse("5.").unwrap().plain(), "5");
        assert_eq!(parse("1E3").unwrap().plain(), "1000");
        assert!(parse("-5").is_none());
        assert!(parse("").is_none());
        assert!(parse("abc").is_none());
        assert!(parse("1.2.3").is_none());
        assert!(parse("1234567890123456789").is_none());
        assert!(parse("1E99999").is_none());
        assert_eq!(parse("-0").unwrap().signum(), 0);
    }

    #[test]
    fn the_maths_both_ways() {
        let was = d("50.00");
        assert_eq!(write(left_after(was, d("22.5")), true), "27.50");
        assert_eq!(write(spent_for(was, d("27.50")), true), "22.50");
        assert_eq!(write(left_after(was, d("80")), true), "0.00");
        assert_eq!(write(spent_for(d("1240"), d("940")), false), "300");
        assert_eq!(write(d("12.50"), false), "12.5");
        assert_eq!(write(d("1E2"), false), "100");
        assert_eq!(write(d("0.005"), true), "0.01");
        assert_eq!(write(d("0.004"), true), "0.00");
        assert_eq!(write(d("2.675"), true), "2.68");
        assert_eq!(write(Dec::ZERO, false), "0");
        assert_eq!(
            after_update("50.00", "", "22.50", true).as_deref(),
            Some("27.50")
        );
        assert_eq!(
            after_update("50.00", "30", "22.50", true).as_deref(),
            Some("30.00")
        );
        assert_eq!(after_update("50.00", "", "", true), None);
        assert_eq!(other_box("50", "20", true, true), "30.00");
        assert_eq!(other_box("1240", "300", false, false), "940");
        assert_eq!(other_box("1240", "x", false, false), "");
    }

    #[test]
    fn currencies() {
        assert!(is_currency("AUD"));
        assert!(!is_currency("points") && !is_currency("aud") && !is_currency("AU"));
        assert_eq!(d("10").cmp_to(d("10.00")), Ordering::Equal);
    }
}
