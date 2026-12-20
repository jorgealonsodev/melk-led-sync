//! MELK-OF10 command encoding (PRD §9.1).
//!
//! Commands are written without response to characteristic
//! `0000fff3-0000-1000-8000-00805f9b34fb`. This module only produces the
//! byte sequences; it performs no I/O.
//!
//! ```
//! use melk_led_sync_core::melk_of10::{Command, encode};
//!
//! let color = encode(Command::Color { red: 0x12, green: 0x34, blue: 0x56 })?;
//! assert_eq!(color, [0x7e, 0x00, 0x05, 0x03, 0x12, 0x34, 0x56, 0x00, 0xef]);
//!
//! assert!(encode(Command::StartEffect { effect: 0 }).is_err());
//! # Ok::<(), melk_led_sync_core::melk_of10::EncodeError>(())
//! ```

use std::fmt;

/// Maximum effect number in the reference catalogue (PRD §9.7).
pub const MAX_EFFECT_NUMBER: u8 = 220;
/// Largest percentage accepted by brightness and speed commands.
pub const MAX_PERCENT: u8 = 100;

/// The eight MELK-OF10 commands defined in PRD §9.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Init1,
    Init2,
    PowerOn,
    Color { red: u8, green: u8, blue: u8 },
    PowerOff,
    Brightness { percent: u8 },
    StartEffect { effect: u8 },
    EffectSpeed { percent: u8 },
}

/// Range-validation failure when encoding a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// Brightness percent must be `0..=100`.
    BrightnessOutOfRange { percent: u8 },
    /// Effect number must be `1..=220`.
    EffectOutOfRange { effect: u8 },
    /// Effect speed percent must be `0..=100`.
    SpeedOutOfRange { percent: u8 },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BrightnessOutOfRange { percent } => {
                write!(f, "brightness {percent} is outside 0..={MAX_PERCENT}")
            }
            Self::EffectOutOfRange { effect } => {
                write!(
                    f,
                    "effect number {effect} is outside 1..={MAX_EFFECT_NUMBER}"
                )
            }
            Self::SpeedOutOfRange { percent } => {
                write!(f, "effect speed {percent} is outside 0..={MAX_PERCENT}")
            }
        }
    }
}

impl std::error::Error for EncodeError {}

/// Encodes a MELK-OF10 command into the bytes to write without response to `fff3`.
///
/// # Errors
///
/// Returns [`EncodeError::BrightnessOutOfRange`] when a brightness percent is
/// above 100, [`EncodeError::EffectOutOfRange`] when an effect number is not
/// in `1..=220`, and [`EncodeError::SpeedOutOfRange`] when an effect speed
/// percent is above 100.
pub fn encode(command: Command) -> Result<Vec<u8>, EncodeError> {
    let bytes = match command {
        Command::Init1 => vec![0x7e, 0x07, 0x83],
        Command::Init2 => vec![0x7e, 0x04, 0x04],
        Command::PowerOn => vec![0x7e, 0x00, 0x04, 0xf0, 0x00, 0x01, 0xff, 0x00, 0xef],
        Command::Color { red, green, blue } => {
            vec![0x7e, 0x00, 0x05, 0x03, red, green, blue, 0x00, 0xef]
        }
        Command::PowerOff => vec![0x7e, 0x00, 0x04, 0x00, 0x00, 0x00, 0xff, 0x00, 0xef],
        Command::Brightness { percent } => {
            if percent > MAX_PERCENT {
                return Err(EncodeError::BrightnessOutOfRange { percent });
            }
            vec![0x7e, 0x00, 0x01, percent, 0x00, 0x00, 0x00, 0x00, 0xef]
        }
        Command::StartEffect { effect } => {
            if !(1..=MAX_EFFECT_NUMBER).contains(&effect) {
                return Err(EncodeError::EffectOutOfRange { effect });
            }
            vec![0x7e, 0x05, 0x03, effect, 0x06, 0xff, 0xff, 0x00, 0xef]
        }
        Command::EffectSpeed { percent } => {
            if percent > MAX_PERCENT {
                return Err(EncodeError::SpeedOutOfRange { percent });
            }
            vec![0x7e, 0x04, 0x02, percent, 0xff, 0xff, 0xff, 0x00, 0xef]
        }
    };

    Ok(bytes)
}
