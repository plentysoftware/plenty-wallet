//! Wallet's words: `words/en.json` (exactly 0.20.4's strings, by their keys, made by `tools/words.py`),
//! `words/changed.json` (the few the design handover rewords on purpose, §4 #15, each replacing the 0.20.4 word
//! with its key) and `words/new.json` (words the rewrite adds, never replacing one of 0.20.4's). Every word the
//! engine gives a person comes from here.

use std::collections::HashMap;
use std::sync::OnceLock;

fn read(text: &str) -> HashMap<String, String> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    v.get("words")
        .and_then(|w| w.as_object())
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn table() -> &'static HashMap<String, String> {
    static T: OnceLock<HashMap<String, String>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = read(include_str!("../words/en.json"));
        for (k, v) in read(include_str!("../words/changed.json")) {
            t.insert(k, v);
        }
        for (k, v) in read(include_str!("../words/new.json")) {
            t.entry(k).or_insert(v);
        }
        t
    })
}

/// Whether there's a word for `key`.
pub fn has(key: &str) -> bool {
    table().contains_key(key)
}

/// A word by its key. A key with no word gives the key itself (a mistake a test catches, never a crash).
pub fn w(key: &str) -> String {
    table().get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// A word with its blanks filled, in order: `%1$s`, `%2$d`... by number, then plain `%s` and `%d` in turn.
pub fn fill(key: &str, args: &[&str]) -> String {
    fill_text(&w(key), args)
}

/// [`fill`] for text already looked up.
pub fn fill_text(text: &str, args: &[&str]) -> String {
    let mut s = text.to_string();
    for (i, a) in args.iter().enumerate() {
        s = s
            .replace(&format!("%{}$s", i + 1), a)
            .replace(&format!("%{}$d", i + 1), a);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    let mut next = args.iter();
    while let Some(p) = rest.find('%') {
        let (before, after) = rest.split_at(p);
        out.push_str(before);
        if after.starts_with("%s") || after.starts_with("%d") {
            match next.next() {
                Some(a) => out.push_str(a),
                None => out.push_str(after.get(..2).unwrap_or_default()),
            }
            rest = after.get(2..).unwrap_or_default();
        } else {
            out.push('%');
            rest = after.get(1..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    out
}

/// A counted word: `key#one` for 1, else `key#other`, with the count filled in.
pub fn count(key: &str, n: i64) -> String {
    let k = if n == 1 {
        format!("{key}#one")
    } else {
        format!("{key}#other")
    };
    fill(&k, &[&n.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_from_0_20_4() {
        assert_eq!(w("w_search"), "Search cards and passes");
        assert_eq!(
            w("w_no_barcode_text"),
            "Plenty Wallet couldn't find a barcode in that. Try a clearer picture, or type the number in."
        );
        assert_eq!(
            fill("w_ticket_n_of", &["Home game", "2", "4"]),
            "Home game · 2 of 4"
        );
        assert_eq!(count("w_imported", 1), "Added 1 card");
        assert_eq!(count("w_n_cards", 3), "3 cards");
        assert_eq!(
            count("w_sync_more", 2),
            "2 more cards weren't saved there either."
        );
        assert!(w("w_ids_phone_only_confirm").contains("\n\nYour other devices"));
    }

    #[test]
    fn changed_words_replace_only_0_20_4_words_and_say_devices() {
        let old = read(include_str!("../words/en.json"));
        let changed = read(include_str!("../words/changed.json"));
        assert_eq!(changed.len(), 6);
        for (k, v) in &changed {
            assert!(old.contains_key(k), "{k} isn't one of 0.20.4's words");
            assert_ne!(old.get(k), Some(v));
            assert!(
                !v.contains("other phone") && !v.contains("Move to a new phone"),
                "{k}"
            );
            assert_eq!(&w(k), v);
        }
        assert!(w("w_send_once_info").contains("Transfer between devices"));
    }

    #[test]
    fn new_words_never_replace_old_ones() {
        let old = read(include_str!("../words/en.json"));
        let new = read(include_str!("../words/new.json"));
        assert!(old.len() > 300);
        assert!(!new.is_empty());
        for k in new.keys() {
            assert!(!old.contains_key(k), "{k} is already one of 0.20.4's words");
        }
    }

    #[test]
    fn filling() {
        assert_eq!(fill_text("%s and %d", &["a", "2"]), "a and 2");
        assert_eq!(fill_text("100% sure, %s", &["yes"]), "100% sure, yes");
        assert_eq!(fill_text("%s %s", &["one"]), "one %s");
        assert_eq!(w("no_such_word"), "no_such_word");
    }

    #[test]
    #[ignore]
    fn every_word_the_engine_asks_for_is_there() {
        let sources = [
            include_str!("backup.rs"),
            include_str!("barcode.rs"),
            include_str!("calendar.rs"),
            include_str!("catima.rs"),
            include_str!("data.rs"),
            include_str!("format.rs"),
            include_str!("history.rs"),
            include_str!("import.rs"),
            include_str!("phone.rs"),
            include_str!("pkpass.rs"),
            include_str!("record.rs"),
            include_str!("remind.rs"),
            include_str!("settings.rs"),
            include_str!("share.rs"),
            include_str!("sheet.rs"),
            include_str!("store.rs"),
            include_str!("sync.rs"),
            include_str!("views.rs"),
        ];
        let mut asked = 0;
        for src in sources {
            let mut rest = src;
            while let Some(p) = rest.find("\"w_") {
                let start = &rest[p + 1..];
                let key: String = start
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                rest = &rest[p + 3..];
                if key.ends_with('_') {
                    continue;
                }
                asked += 1;
                assert!(
                    has(&key) || (has(&format!("{key}#one")) && has(&format!("{key}#other"))),
                    "{key}"
                );
            }
        }
        assert!(asked > 120, "{asked}");
    }
}
