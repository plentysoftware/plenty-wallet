//! Plenty Wallet's engine: the rules and data, with no screens and no phone calls. It keeps 0.20.4's facts exactly
//! (the card record and its kinds, ID cards always private, the barcode formats and their rules, the .pkpass
//! reading and updates, the setting keys and defaults, reminders, sorting, the file formats, the share payloads and
//! the words), draws and reads barcodes with `rxing`, and works out days and times with `jiff`.
//!
//! ```
//! use wallet::record::Card;
//! use wallet::store::Store;
//!
//! let mut s = Store::new();
//! let mut c = Card::new("FreshMart Rewards", 0);
//! c.number = "9300601482214".into();
//! c.format = wallet::barcode::guess(&c.number);
//! s.put(c);
//! assert_eq!(s.all()[0].format, "EAN_13");
//! assert!(wallet::barcode::can_draw("9300601482214", "EAN_13"));
//! ```

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

use flate2 as _;

pub mod backup;
pub mod balance;
pub mod barcode;
pub mod calendar;
pub mod catima;
pub mod csv;
pub mod data;
pub mod format;
pub mod history;
pub mod import;
pub mod json;
pub mod phone;
pub mod pkpass;
pub mod record;
pub mod remind;
pub mod settings;
pub mod share;
pub mod sheet;
pub mod store;
pub mod sync;
pub mod views;
pub mod words;
pub mod zipfile;
