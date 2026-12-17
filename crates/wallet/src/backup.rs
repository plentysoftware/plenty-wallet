//! Plenty Wallet's own backup (0.20.4's `WalletBackup`): a .zip holding `wallet.json`
//! (`{"app": "wallet", "version": 1, "cards": […]}`, written by kotlinx with four-space indents) and each card's
//! files as `files/<id>-front`, `files/<id>-back` and `files/<id>.pkpass`. Byte for byte 0.20.4's wallet.json,
//! with the new `history` added only on cards that have one, so old files come in and new files go to 0.20.4.

use serde_json::{Map, Value};

use crate::json::{pretty, str_of};
use crate::pkpass::text;
use crate::record::{Card, Incoming, Outgoing};
use crate::zipfile;

/// The app's name in the file.
pub const APP: &str = "wallet";
/// The file's version.
pub const VERSION: i64 = 1;

/// wallet.json for these cards, exactly as 0.20.4 wrote it.
pub fn wallet_json(cards: &[Outgoing]) -> String {
    let list: Vec<Value> = cards
        .iter()
        .map(|o| {
            let c = &o.card;
            let mut m: Map<String, Value> = c
                .to_file_json(false)
                .into_iter()
                .filter(|(k, _)| {
                    !["frontFile", "backFile", "passFile", "front", "back", "pass"]
                        .contains(&k.as_str())
                })
                .collect();
            if o.front.is_some() {
                m.insert(
                    "frontFile".into(),
                    Value::from(format!("files/{}-front", c.id)),
                );
            }
            if o.back.is_some() {
                m.insert(
                    "backFile".into(),
                    Value::from(format!("files/{}-back", c.id)),
                );
            }
            if o.pass.is_some() {
                m.insert(
                    "passFile".into(),
                    Value::from(format!("files/{}.pkpass", c.id)),
                );
            }
            Value::Object(m)
        })
        .collect();
    let mut root = Map::new();
    root.insert("app".into(), Value::from(APP));
    root.insert("version".into(), Value::from(VERSION));
    root.insert("cards".into(), Value::Array(list));
    pretty(&Value::Object(root))
}

/// The backup .zip: wallet.json first, then the files, in the cards' order.
pub fn write(cards: &[Outgoing]) -> Option<Vec<u8>> {
    write_with(cards, Vec::new())
}

/// [`write`] with more files after the cards' (the bin's, which 0.20.4 leaves out).
pub fn write_with(cards: &[Outgoing], more: Vec<(String, Vec<u8>)>) -> Option<Vec<u8>> {
    let mut files = vec![("wallet.json".to_string(), wallet_json(cards).into_bytes())];
    for o in cards {
        let id = &o.card.id;
        if let Some(f) = &o.front {
            files.push((format!("files/{id}-front"), f.clone()));
        }
        if let Some(b) = &o.back {
            files.push((format!("files/{id}-back"), b.clone()));
        }
        if let Some(p) = &o.pass {
            files.push((format!("files/{id}.pkpass"), p.clone()));
        }
    }
    files.extend(more);
    zipfile::zip(&files, None)
}

/// Whether unzipped files are a Plenty Wallet backup.
pub fn is_backup(files: &[(String, Vec<u8>)]) -> bool {
    zipfile::get(files, "wallet.json").is_some()
}

/// The cards in a backup's files, as new cards here (no files, hashes, owner or revision of their own yet).
pub fn read(files: &[(String, Vec<u8>)], now: i64) -> Vec<Incoming> {
    let Some(json) = zipfile::get(files, "wallet.json") else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<Value>(&text(json)) else {
        return Vec::new();
    };
    let Some(cards) = root.get("cards").and_then(Value::as_array) else {
        return Vec::new();
    };
    cards
        .iter()
        .filter_map(|e| {
            let o = e.as_object()?;
            let file = |k: &str| {
                let name = str_of(o, k);
                (!name.is_empty())
                    .then(|| zipfile::get(files, &name).map(<[u8]>::to_vec))
                    .flatten()
            };
            let mut c = Card::from_json(o, None, now);
            c.front.clear();
            c.back.clear();
            c.pass.clear();
            c.front_hash.clear();
            c.back_hash.clear();
            c.pass_hash.clear();
            c.owner.clear();
            c.rev = 0;
            c.dirty = true;
            c.deleted = false;
            Some(Incoming {
                card: c,
                front: file("frontFile"),
                back: file("backFile"),
                pass: file("passFile"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_with_files() {
        let mut c = Card::new("FreshMart", 5);
        c.id = "abc".into();
        let out = Incoming {
            card: c,
            front: Some(b"F".to_vec()),
            back: None,
            pass: Some(b"P".to_vec()),
        };
        let z = write(std::slice::from_ref(&out)).unwrap();
        let files = zipfile::unzip(&z, zipfile::BUNDLE_LIMIT, None).unwrap();
        assert!(is_backup(&files));
        assert_eq!(
            files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            ["wallet.json", "files/abc-front", "files/abc.pkpass"]
        );
        let back = read(&files, 0);
        assert_eq!(back.len(), 1);
        assert_eq!(
            (
                back[0].card.name.as_str(),
                back[0].card.made,
                back[0].card.id.as_str()
            ),
            ("FreshMart", 5, "abc")
        );
        assert_eq!(back[0].front.as_deref(), Some(&b"F"[..]));
        assert_eq!(back[0].back, None);
        assert_eq!(back[0].pass.as_deref(), Some(&b"P"[..]));
        assert!(read(&[("wallet.json".into(), b"nope".to_vec())], 0).is_empty());
        assert!(read(&[], 0).is_empty());
    }
}
