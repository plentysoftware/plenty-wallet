//! Your data (0.20.4's `WalletData` and `ExportPickActivity`): Choose what to export (the kind of file, then tick
//! what goes in), what Export everything and Transfer between devices take, the files' names, the reasons a card
//! can't go in a file, and which backups a folder keeps. How many backups to keep comes from Plenty Core's backup
//! schedule, never a number of the engine's own.

use jiff::tz::TimeZone;
use jiff::Timestamp;

use crate::record::{Card, Outgoing};
use crate::share::safe_file_name;
use crate::words::{count, w};
use crate::zipfile;

/// Backups and Wallet's own exports start with this.
pub const FILE_PREFIX: &str = "plenty-wallet-";

/// The kind of file to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Plenty Wallet backup (.zip, can be locked with the backup password).
    Plenty,
    /// Catima (.zip, its own password optional; cards only).
    Catima,
    /// Apple Wallet passes (only passes that came as a .pkpass).
    Pkpass,
    /// Spreadsheet (.csv).
    Csv,
}

impl Format {
    /// All four, in the picker's order.
    pub const ALL: [Format; 4] = [Format::Plenty, Format::Catima, Format::Pkpass, Format::Csv];

    /// Its key (0.20.4's).
    pub fn key(self) -> &'static str {
        match self {
            Format::Plenty => "plenty",
            Format::Catima => "catima",
            Format::Pkpass => "pkpass",
            Format::Csv => "csv",
        }
    }

    /// Its name and line in the picker.
    pub fn words(self) -> (String, String) {
        let (name, info) = match self {
            Format::Plenty => ("w_fmt_plenty", "w_export_plenty_info"),
            Format::Catima => ("w_fmt_catima", "w_export_catima_info"),
            Format::Pkpass => ("w_fmt_pkpass", "w_export_pkpass_info"),
            Format::Csv => ("w_fmt_csv", "w_export_csv_info"),
        };
        (w(name), w(info))
    }
}

/// The cards an export takes (0.20.4's `exported`): yours, all or just those picked. With "Keep ID cards on this
/// phone only", an ID card goes only when it's ticked by hand: never in Export everything, Transfer between
/// devices or a backup.
pub fn exported<'a>(
    cards: &[&'a Card],
    ids_phone_only: bool,
    pick: Option<&[String]>,
) -> Vec<&'a Card> {
    cards
        .iter()
        .copied()
        .filter(|c| {
            c.is_mine()
                && pick.is_none_or(|p| p.contains(&c.id))
                && !(c.is_id() && ids_phone_only && pick.is_none())
        })
        .collect()
}

/// An ID card that's only exported when ticked (phone-only is on): "only if you tick it".
pub fn id_opt_in(c: &Card, ids_phone_only: bool) -> bool {
    c.is_id() && ids_phone_only
}

/// Why a card can't go in this kind of file: "Catima doesn't take passes", "Didn't come as a .pkpass".
pub fn why_not(c: &Card, f: Format, has_pass_file: bool) -> Option<String> {
    match f {
        Format::Catima if c.is_pass() => Some(w("w_why_not_catima")),
        Format::Pkpass if !has_pass_file => Some(w("w_why_not_pkpass")),
        _ => None,
    }
}

/// What's ticked when the picker opens: every card of yours but the ID cards that wait to be ticked.
pub fn ticked_at_first(cards: &[&Card], ids_phone_only: bool) -> Vec<String> {
    cards
        .iter()
        .filter(|c| c.is_mine() && !id_opt_in(c, ids_phone_only))
        .map(|c| c.id.clone())
        .collect()
}

/// The export button's words: "Export 6 cards", "Export settings only", "Tick something to export"; and whether
/// it can be pressed.
pub fn button(n: usize, f: Format, with_settings: bool, with_connect: bool) -> (String, bool) {
    let extras = f == Format::Plenty && (with_settings || with_connect);
    if n == 0 && extras {
        (w("w_export_only_settings"), true)
    } else if n == 0 {
        (w("w_export_none_ticked"), false)
    } else {
        (count("w_export_n", n as i64), true)
    }
}

/// Every export of an ID card asks for the fingerprint, face or phone PIN first (handover §8).
pub fn needs_unlock(cards: &[&Card]) -> bool {
    cards.iter().any(|c| c.is_id())
}

/// "This file won't be locked": another app's file while a backup password is set.
pub fn warn_unlocked(f: Format, backup_password_set: bool) -> bool {
    f != Format::Plenty && backup_password_set
}

/// Your data's line for Wallet: "6 cards".
pub fn part_line(cards: &[&Card], ids_phone_only: bool) -> String {
    count(
        "w_n_cards",
        exported(cards, ids_phone_only, None).len() as i64,
    )
}

fn stamp(now: i64, tz: &TimeZone, pattern: &str) -> String {
    Timestamp::from_millisecond(now)
        .map(|t| t.to_zoned(tz.clone()).strftime(pattern).to_string())
        .unwrap_or_default()
}

/// The file's name: `plenty-wallet-2026-12-14-0930.zip`, `catima-2026-12-14.zip`, `<name>.pkpass` (one pass) or
/// `passes-2026-12-14.pkpasses`, `plenty-wallet-2026-12-14.csv`.
pub fn file_name(f: Format, cards: &[&Card], now: i64, tz: &TimeZone) -> String {
    match f {
        Format::Plenty => format!("{FILE_PREFIX}{}.zip", stamp(now, tz, "%Y-%m-%d-%H%M")),
        Format::Catima => format!("catima-{}.zip", stamp(now, tz, "%Y-%m-%d")),
        Format::Pkpass => match cards {
            [one] => format!("{}.pkpass", safe_file_name(&one.name)),
            _ => format!("passes-{}.pkpasses", stamp(now, tz, "%Y-%m-%d")),
        },
        Format::Csv => format!("{FILE_PREFIX}{}.csv", stamp(now, tz, "%Y-%m-%d")),
    }
}

/// The type of each file.
pub fn mime(f: Format, single_pass: bool) -> &'static str {
    match f {
        Format::Plenty | Format::Catima => "application/zip",
        Format::Pkpass if single_pass => "application/vnd.apple.pkpass",
        Format::Pkpass => "application/vnd.apple.pkpasses",
        Format::Csv => "text/csv",
    }
}

/// Apple Wallet passes: one pass as it came, several as a .pkpasses bundle (`1.pkpass`, `2.pkpass`…).
pub fn passes_file(passes: &[Vec<u8>]) -> Option<Vec<u8>> {
    match passes {
        [] => None,
        [one] => Some(one.clone()),
        many => zipfile::zip(
            &many
                .iter()
                .enumerate()
                .map(|(i, p)| (format!("{}.pkpass", i + 1), p.clone()))
                .collect::<Vec<_>>(),
            None,
        ),
    }
}

/// The file for these cards (their files read from the phone); a backup password, when set, is Plenty Core's
/// lock around a Plenty Wallet backup.
pub fn write(
    f: Format,
    out: &[Outgoing],
    catima_password: Option<&str>,
    tz: &TimeZone,
) -> Option<Vec<u8>> {
    match f {
        Format::Plenty => crate::backup::write(out),
        Format::Catima => crate::catima::write(out, catima_password),
        Format::Pkpass => passes_file(
            &out.iter()
                .filter_map(|o| o.pass.clone())
                .collect::<Vec<_>>(),
        ),
        Format::Csv => Some(
            crate::sheet::write(&out.iter().map(|o| o.card.clone()).collect::<Vec<_>>(), tz)
                .into_bytes(),
        ),
    }
}

/// The backups in a folder to remove: all but the newest `keep` of Wallet's (by name). `keep` is Plenty Core's
/// (`plenty_backup::schedule::default_keep`: 7 for once a day, 4 for once a week, or the person's choice).
pub fn backups_to_remove(names: &[String], keep: usize) -> Vec<String> {
    let mut ours: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with(FILE_PREFIX) && n.ends_with(".zip"))
        .collect();
    ours.sort();
    ours.reverse();
    ours.into_iter().skip(keep).cloned().collect()
}

/// Other apps and files: each with its line and whether it goes "In and out" or "In only".
pub fn other_apps() -> Vec<(String, String, String)> {
    [
        ("w_fmt_plenty", "w_fmt_plenty_info", true),
        ("w_fmt_catima", "w_fmt_catima_info", true),
        ("w_fmt_fosswallet", "w_fmt_fosswallet_info", true),
        ("w_fmt_passandroid", "w_fmt_passandroid_info", false),
        ("w_fmt_pkpass", "w_fmt_pkpass_info", true),
        ("w_fmt_csv", "w_fmt_csv_info", true),
        ("w_fmt_picture", "w_fmt_picture_info", false),
    ]
    .into_iter()
    .map(|(n, i, out)| {
        (
            w(n),
            w(i),
            w(if out { "w_in_and_out" } else { "w_in_only" }),
        )
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{Incoming, ID, PASS};

    const NOW: i64 = 1_797_204_600_000;

    fn card(id: &str) -> Card {
        let mut c = Card::new(id, 0);
        c.id = id.into();
        c
    }

    #[test]
    fn what_goes() {
        let a = card("a");
        let mut i = card("i");
        i.kind = ID.into();
        let mut t = card("t");
        t.owner = "emily".into();
        let all = [&a, &i, &t];
        assert_eq!(exported(&all, false, None).len(), 2);
        assert_eq!(exported(&all, true, None).len(), 1);
        assert_eq!(exported(&all, true, Some(&["i".to_string()])).len(), 1);
        assert_eq!(ticked_at_first(&all, true), ["a"]);
        assert_eq!(ticked_at_first(&all, false), ["a", "i"]);
        assert!(needs_unlock(&[&i]) && !needs_unlock(&[&a]));
        assert_eq!(part_line(&all, true), "1 card");
        let mut p = card("p");
        p.kind = PASS.into();
        assert_eq!(
            why_not(&p, Format::Catima, true).as_deref(),
            Some("Catima doesn't take passes")
        );
        assert_eq!(
            why_not(&a, Format::Pkpass, false).as_deref(),
            Some("Didn't come as a .pkpass")
        );
        assert_eq!(why_not(&a, Format::Csv, false), None);
        assert_eq!(
            button(0, Format::Plenty, true, false),
            ("Export settings only".into(), true)
        );
        assert_eq!(
            button(0, Format::Csv, true, false),
            ("Tick something to export".into(), false)
        );
        assert_eq!(
            button(6, Format::Csv, false, false),
            ("Export 6 cards".into(), true)
        );
        assert!(
            warn_unlocked(Format::Catima, true)
                && !warn_unlocked(Format::Plenty, true)
                && !warn_unlocked(Format::Csv, false)
        );
        assert_eq!(
            Format::ALL.map(|f| f.words().0),
            [
                "Plenty Wallet backup",
                "Catima",
                "Apple Wallet passes",
                "Spreadsheet"
            ]
        );
        assert_eq!(other_apps()[3].2, "In only");
    }

    #[test]
    fn names_and_files() {
        let tz = TimeZone::get("Australia/Brisbane").unwrap();
        let mut a = card("a");
        a.name = "Cowboys: v Broncos".into();
        assert_eq!(
            file_name(Format::Plenty, &[], NOW, &tz),
            "plenty-wallet-2026-12-14-0930.zip"
        );
        assert_eq!(
            file_name(Format::Catima, &[], NOW, &tz),
            "catima-2026-12-14.zip"
        );
        assert_eq!(
            file_name(Format::Pkpass, &[&a], NOW, &tz),
            "Cowboys_ v Broncos.pkpass"
        );
        assert_eq!(
            file_name(Format::Pkpass, &[&a, &a], NOW, &tz),
            "passes-2026-12-14.pkpasses"
        );
        assert_eq!(
            file_name(Format::Csv, &[], NOW, &tz),
            "plenty-wallet-2026-12-14.csv"
        );
        assert_eq!(mime(Format::Pkpass, true), "application/vnd.apple.pkpass");
        assert_eq!(passes_file(&[b"P".to_vec()]).unwrap(), b"P");
        let bundle = passes_file(&[b"P".to_vec(), b"Q".to_vec()]).unwrap();
        let files = zipfile::unzip(&bundle, 1000, None).unwrap();
        assert_eq!(
            files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            ["1.pkpass", "2.pkpass"]
        );
        assert!(passes_file(&[]).is_none());
        for f in Format::ALL {
            let out = write(
                f,
                &[Incoming {
                    card: a.clone(),
                    front: None,
                    back: None,
                    pass: Some(b"P".to_vec()),
                }],
                None,
                &tz,
            );
            assert!(out.is_some(), "{}", f.key());
        }
    }

    #[test]
    fn backups_kept_by_plenty_cores_number() {
        let names: Vec<String> = (1..=9)
            .map(|d| format!("plenty-wallet-2026-12-0{d}-0900.zip"))
            .chain([
                "other.zip".to_string(),
                "plenty-wallet-2026-12-01.csv".to_string(),
            ])
            .collect();
        assert_eq!(
            backups_to_remove(&names, 7),
            [
                "plenty-wallet-2026-12-02-0900.zip",
                "plenty-wallet-2026-12-01-0900.zip"
            ]
        );
        assert!(backups_to_remove(&names, 20).is_empty());
    }
}
