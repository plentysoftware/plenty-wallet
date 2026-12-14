//! Test vectors: Plenty Wallet 0.20.4's own files, made with kotlinx.serialization 1.11.0 exactly as 0.20.4's
//! `WalletItem` and `WalletBackup` build them (`tools/file-vectors/WalletVectors.java`): the backup's wallet.json
//! (four-space indents, every field in order, nulls written, "/" and non-ASCII as they are, a control character
//! escaped) and the phone's own list file (compact). Read here and written back byte for byte, so files go both
//! ways between the old app and the new. If they disagree, the engine is wrong: never edit the vectors.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use wallet::backup;
use wallet::record::{Incoming, ID, PASS};
use wallet::store::Store;
use wallet::zipfile;

const BACKUP: &str = include_str!("vectors/wallet-backup-0.20.4.json");
const EMPTY: &str = include_str!("vectors/wallet-backup-empty-0.20.4.json");
const LIST: &str = include_str!("vectors/wallet-list-0.20.4.json");

fn files_for(json: &str, names: &[&str]) -> Vec<(String, Vec<u8>)> {
    let mut f = vec![("wallet.json".to_string(), json.as_bytes().to_vec())];
    for n in names {
        f.push((n.to_string(), n.as_bytes().to_vec()));
    }
    f
}

#[test]
fn a_0_20_4_backup_is_read_whole_and_written_back_byte_for_byte() {
    let v: serde_json::Value = serde_json::from_str(BACKUP).unwrap();
    let names: Vec<String> = v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| {
            ["frontFile", "backFile", "passFile"].map(|k| c[k].as_str().map(str::to_string))
        })
        .flatten()
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let cards = backup::read(&files_for(BACKUP, &refs), 0);
    assert_eq!(cards.len(), 4);
    let fresh = &cards[0];
    assert_eq!(
        (
            fresh.card.name.as_str(),
            fresh.card.format.as_str(),
            fresh.card.uses,
            fresh.card.share.as_str()
        ),
        ("FreshMart Rewards", "EAN_13", 42, "household")
    );
    assert!(fresh.front.is_some() && fresh.back.is_some() && fresh.pass.is_none());
    let flight = &cards[1];
    assert_eq!(
        (
            flight.card.kind.as_str(),
            flight.card.where_.as_str(),
            flight.card.when_at
        ),
        (PASS, "Gate 4", Some(1_797_253_080_000))
    );
    assert!(flight.pass.is_some());
    let gift = &cards[2];
    assert_eq!(gift.card.name, "Café ☕ Gift");
    assert_eq!(
        gift.card.note,
        "From Nan's \"birthday\" card\nKeep it\tsafe / \\ \u{1}"
    );
    assert!(gift.card.archived && gift.card.is_money());
    let id = &cards[3];
    assert!(id.card.kind == ID && id.card.local);
    // written back: the same bytes
    assert_eq!(backup::wallet_json(&cards), BACKUP);
    // and through a real zip
    let z = backup::write(&cards).unwrap();
    let files = zipfile::unzip(&z, zipfile::BUNDLE_LIMIT, None).unwrap();
    assert_eq!(
        zipfile::get(&files, "wallet.json").unwrap(),
        BACKUP.as_bytes()
    );
    assert_eq!(files.len(), 1 + names.len());
}

#[test]
fn an_empty_backup_too() {
    assert!(backup::read(&files_for(EMPTY, &[]), 0).is_empty());
    assert_eq!(backup::wallet_json(&[]), EMPTY);
}

#[test]
fn the_phones_own_list_is_kept_byte_for_byte() {
    let s = Store::load(LIST, 0);
    assert_eq!(s.all_raw().len(), 6);
    assert_eq!(s.all().len(), 5);
    let gone = s.raw("99999999-8888-4777-8666-555555555555").unwrap();
    assert!(gone.deleted && gone.rev == 3);
    let theirs = s.get("sarah.c0ffee00-0000-4000-8000-000000000001").unwrap();
    assert_eq!(
        (
            theirs.owner.as_str(),
            theirs.share.as_str(),
            theirs.rev,
            theirs.dirty
        ),
        ("sarah", "people:me=view", 12, false)
    );
    assert_eq!(s.save_text(), LIST);
}

#[test]
fn a_balance_history_rides_along_and_0_20_4_files_stay_as_they_were() {
    let mut cards = backup::read(&files_for(BACKUP, &[]), 0);
    for c in &mut cards {
        c.front = None;
        c.back = None;
        c.pass = None;
    }
    let plain = backup::wallet_json(&cards);
    wallet::history::set_balance(&mut cards[2].card, "10.00", 1_797_204_600_000);
    let with = backup::wallet_json(&cards);
    assert!(!plain.contains("history") && with.contains("\"history\": ["));
    let back = backup::read(&[("wallet.json".to_string(), with.clone().into_bytes())], 0);
    assert_eq!(back[2].card.history.len(), 1);
    assert_eq!(
        backup::wallet_json(
            &back
                .into_iter()
                .map(|i| Incoming {
                    front: None,
                    back: None,
                    pass: None,
                    ..i
                })
                .collect::<Vec<_>>()
        ),
        with
    );
}
