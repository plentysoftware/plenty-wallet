//! Plenty Wallet's app logic, with no screens: what the Slint app (`crates/app`) and the shell's hooks (reminders,
//! the widget, the tile, background jobs, files handed in) all use.
//!
//! - [`phone::Phone`]: everything the logic asks of the phone (the shell on Android, a fake in tests).
//! - [`keep`]: what's kept (0.20.4's `wallet.json`, `wallet-files/` and `wallet-bin/` as they are, and
//!   `wallet-app.json` for the rest), and the takeover of 0.20.4's settings, bin and Plenty Connect state.
//! - [`act`]: every change people make (star, archive, delete with Undo, groups, the form, Update balance, ID card
//!   settings), each followed by saving, reminders planned again, the widget drawn again and a sync soon.
//! - [`remind`]: reminders planned through `plenty_shell::remind` (on the day of a pass with Show pass, a card
//!   running out, a gift card running low), kept once each.
//! - [`connect`]: one round with Plenty Connect (files up, cards, everyone else's changes, files down, the ID card
//!   sweep), the restore of an old install's cards, leaving.
//! - [`passes`]: pass updates from whoever issued them, https only.
//! - [`data`]: bringing files in (every kind, PDF tickets and pictures through the phone), Choose what to export,
//!   Export everything, Backups.
//! - [`devices`]: Sync with another device and through a folder (Plenty Core's runner, Wallet's records and files).
//! - [`pages`]: Wallet's own Settings pages and what the shared ones need.
//! - [`widgets`]: the widget, the Quick Settings tile and the icon's shortcuts.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod act;
pub mod connect;
pub mod data;
pub mod devices;
pub mod keep;
pub mod pages;
pub mod passes;
pub mod phone;
pub mod remind;
pub mod widgets;

#[cfg(test)]
pub mod fake;

/// A word: Wallet's own (the engine's words), else Plenty Core's.
pub fn w(key: &str) -> String {
    if wallet::words::has(key) {
        wallet::words::w(key)
    } else {
        plenty_ui::words::word(key).to_string()
    }
}

/// A word with its blanks filled (`%s`, `%1$s`, `%d`).
pub fn fill(key: &str, args: &[&str]) -> String {
    wallet::words::fill_text(&w(key), args)
}

/// A counted word (`key#one` or `key#other`).
pub fn count(key: &str, n: i64) -> String {
    wallet::words::count(key, n)
}

/// The app colour (handover §3).
pub const BAR: u32 = 0x5C3A21;
/// The accent.
pub const ACCENT: u32 = 0xF5B841;
/// The app's name in the collection, the Keystore key and backups (`wallet`).
pub const APP: &str = "wallet";
/// The app's ID.
pub const APP_ID: &str = "org.plentysoftware.wallet";
/// The version.
pub const VERSION: &str = "0.22.0";
/// The kind name backups and Your data use.
pub const KIND: &str = "wallet";
