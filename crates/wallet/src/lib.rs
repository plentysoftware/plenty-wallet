//! Plenty Wallet's engine: the rules and data, with no screens and no phone calls.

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
pub mod words;
pub mod zipfile;
