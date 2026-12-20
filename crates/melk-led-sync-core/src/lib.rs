//! Core logic for melk-led-sync.
//!
//! This crate contains pure logic with no input or output. The first slice
//! implements MELK-OF10 protocol encoding (PRD §9.1).

#![forbid(unsafe_code)]

pub mod melk_of10;
pub mod sequence;
