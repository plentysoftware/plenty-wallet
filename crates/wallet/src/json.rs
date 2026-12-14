//! Reading values the way 0.20.4's `WalletItem.fromJson` did (kotlinx's `JsonPrimitive` rules), never failing, and
//! Java's `String.hashCode`, which 0.20.4 used to pick a colour from a card's name.

use serde_json::{Map, Value};

/// A primitive's text, as kotlinx's `contentOrNull`: a string as it is, a number or `true`/`false` as written,
/// `null` (or an object or list) as nothing.
pub fn content(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// 0.20.4's `str(k)`: the primitive's text, or "".
pub fn str_of(o: &Map<String, Value>, key: &str) -> String {
    o.get(key).and_then(content).unwrap_or_default()
}

/// 0.20.4's `long(k)`: a whole number, or a decimal cut short (`"12.9"` is 12), or nothing.
pub fn long_of(o: &Map<String, Value>, key: &str) -> Option<i64> {
    let t = content(o.get(key)?)?;
    if let Ok(n) = t.parse::<i64>() {
        return Some(n);
    }
    let d = t.trim().parse::<f64>().ok()?;
    // Java's (long) d: NaN is 0, the ends held
    Some(if d.is_nan() { 0 } else { d as i64 })
}

/// 0.20.4's `intOrNull`: a whole number that fits an Int, else nothing.
pub fn int_of(o: &Map<String, Value>, key: &str) -> Option<i64> {
    let t = content(o.get(key)?)?;
    t.parse::<i32>().ok().map(i64::from)
}

/// kotlinx's `booleanOrNull`: exactly `true` or `false`.
pub fn bool_strict(o: &Map<String, Value>, key: &str) -> Option<bool> {
    match content(o.get(key)?)?.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// 0.20.4's `bool(k)`: `true`, or the text "1"; anything else is false.
pub fn bool_of(o: &Map<String, Value>, key: &str) -> bool {
    bool_strict(o, key).unwrap_or_else(|| o.get(key).and_then(content).as_deref() == Some("1"))
}

/// Java's `String.hashCode` (over UTF-16 units, wrapping).
pub fn java_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// Java's `Math.floorMod(a, n)` for a positive `n`.
pub fn floor_mod(a: i32, n: usize) -> usize {
    let n = i64::try_from(n).unwrap_or(1).max(1);
    usize::try_from(i64::from(a).rem_euclid(n)).unwrap_or(0)
}

/// Kotlin's `take(n)`: the first `n` UTF-16 units, never splitting a character in two.
pub fn take_utf16(s: &str, n: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}

/// The number of UTF-16 units, as Kotlin's `length`.
pub fn len_utf16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// JSON written the way 0.20.4's kotlinx `prettyPrint` wrote it: four spaces, `"key": value`.
pub fn pretty(v: &Value) -> String {
    let mut out = Vec::new();
    let f = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, f);
    if serde::Serialize::serialize(v, &mut ser).is_err() {
        return String::new();
    }
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn o(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn values_read_as_kotlinx_reads_them() {
        let m = o(
            json!({"a": "x", "n": 12, "f": 12.9, "s": "34", "t": true, "one": "1", "TRUE": "TRUE", "nul": null, "obj": {}}),
        );
        assert_eq!(str_of(&m, "a"), "x");
        assert_eq!(str_of(&m, "n"), "12");
        assert_eq!(str_of(&m, "nul"), "");
        assert_eq!(str_of(&m, "obj"), "");
        assert_eq!(long_of(&m, "f"), Some(12));
        assert_eq!(long_of(&m, "s"), Some(34));
        assert_eq!(long_of(&m, "a"), None);
        assert_eq!(long_of(&m, "nul"), None);
        assert_eq!(int_of(&m, "f"), None);
        assert_eq!(int_of(&m, "n"), Some(12));
        assert!(bool_of(&m, "t") && bool_of(&m, "one"));
        assert!(!bool_of(&m, "TRUE") && !bool_of(&m, "a"));
        assert_eq!(bool_strict(&m, "one"), None);
    }

    #[test]
    fn java_hashes() {
        assert_eq!(java_hash(""), 0);
        assert_eq!(
            java_hash("FreshMart"),
            "FreshMart"
                .chars()
                .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
        );
        assert_eq!(java_hash("Hello"), 69_609_650);
        assert_eq!(floor_mod(-7, 12), 5);
        assert_eq!(take_utf16("ab😀c", 3), "ab");
        assert_eq!(len_utf16("😀"), 2);
    }

    #[test]
    fn pretty_as_kotlinx() {
        assert_eq!(pretty(&json!({"a": 1, "b": [{"c": null}]})), "{\n    \"a\": 1,\n    \"b\": [\n        {\n            \"c\": null\n        }\n    ]\n}");
    }
}
