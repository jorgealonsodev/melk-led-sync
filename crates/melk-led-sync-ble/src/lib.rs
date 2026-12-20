//! BLE transport for melk-led-sync (PRD §§7, 9, 12).
//!
//! This crate owns the real Bluetooth boundary. Discovery is read-only,
//! bounded, never pairs, connects or writes, and never turns Bluetooth on.

#![forbid(unsafe_code)]

mod discovery;
mod output;
pub mod transport;

pub use discovery::{
    COMPATIBLE_PREFIXES, CompatibleLight, DiscoveryError, DiscoveryStage, TESTED_MODEL, discover,
};
pub use output::{escape_terminal, format_details};
