//! MELK-OF10 command sequence planning (PRD §§9.1, 9.4).
//!
//! Plans ordered [`Command`]s with explicit delays; callers wait and encode.
//! [`SEQUENCE_STEP_INTERVAL`] times sequences only, never ambilight RGB stream pacing (PRD §9.6);
//! a color update is one zero-delay step. Colors are final pre-scaled RGB (PRD §§8.3, 9.1);
//! Identify, final writes, version handling and model selection are out of scope.

use std::time::Duration;

use crate::melk_of10::{Command, EncodeError, MAX_PERCENT, encode};

/// Spacing between commands in one sequence (PRD §9.4).
pub const SEQUENCE_STEP_INTERVAL: Duration = Duration::from_millis(150);
/// Wait after starting an effect before sending speed (PRD §9.4).
pub const EFFECT_SPEED_DELAY: Duration = Duration::from_millis(300);

/// One command and the delay to wait before writing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub command: Command,
    /// Zero for the first step; otherwise sequence timing, never stream pacing.
    pub delay_before: Duration,
}

/// Last state known for the light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightState {
    Unknown,
    Off,
    /// Final, pre-scaled RGB.
    Color(u8, u8, u8),
    /// Effect number, brightness percent, speed percent.
    Effect(u8, u8, u8),
}

/// State the light should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WantedState {
    Off,
    /// Final, pre-scaled RGB.
    Color(u8, u8, u8),
    /// Effect number, brightness percent, speed percent.
    Effect(u8, u8, u8),
}

/// Plans normal color, effect and off transitions (PRD §9.4).
///
/// Unknown or off previous states replay the full sequence. Unchanged known
/// states and effect parameters produce no steps; changing both effect
/// parameters sends brightness, then speed 150 ms later.
/// # Errors
/// Rejects out-of-range wanted effect values with the existing [`EncodeError`],
/// even for a transition that would otherwise be a no-op.
pub fn plan_transition(
    previous: LightState,
    wanted: WantedState,
) -> Result<Vec<Step>, EncodeError> {
    validate(wanted)?;
    let zero = Duration::ZERO;
    Ok(match (previous, wanted) {
        (LightState::Off, WantedState::Off) => Vec::new(),
        (LightState::Off | LightState::Unknown, _) => full(wanted),
        (_, WantedState::Off) => vec![step(Command::PowerOff, zero)],
        (LightState::Color(r, g, b), WantedState::Color(x, y, z)) => {
            if (r, g, b) == (x, y, z) {
                Vec::new()
            } else {
                vec![step(color_cmd(x, y, z), zero)]
            }
        }
        (LightState::Effect(..), WantedState::Color(r, g, b)) => color_sequence(r, g, b, false),
        (LightState::Color(..), WantedState::Effect(e, br, sp)) => {
            effect_sequence(false, e, br, sp)
        }
        (LightState::Effect(pe, pb, ps), WantedState::Effect(e, br, sp)) => {
            if pe != e {
                effect_sequence(false, e, br, sp)
            } else {
                let mut steps = Vec::new();
                let mut delay = zero;
                if pb != br {
                    steps.push(step(brightness_cmd(br), zero));
                    delay = SEQUENCE_STEP_INTERVAL;
                }
                if ps != sp {
                    steps.push(step(speed_cmd(sp), delay));
                }
                steps
            }
        }
    })
}

/// Plans a connection with optional init then the full state sequence.
///
/// Commands are 150 ms apart except the 300 ms wait before effect speed;
/// connecting with `Off` still sends power off after init.
/// # Errors
/// Rejects out-of-range wanted effect values with the existing [`EncodeError`].
pub fn plan_connect(wanted: WantedState, needs_init: bool) -> Result<Vec<Step>, EncodeError> {
    validate(wanted)?;
    if !needs_init {
        return Ok(full(wanted));
    }
    let mut steps = vec![
        step(Command::Init1, Duration::ZERO),
        step(Command::Init2, SEQUENCE_STEP_INTERVAL),
    ];
    let mut sequence = full(wanted);
    if let Some(first) = sequence.first_mut() {
        first.delay_before = SEQUENCE_STEP_INTERVAL;
    }
    steps.extend(sequence);
    Ok(steps)
}

fn step(command: Command, delay_before: Duration) -> Step {
    Step {
        command,
        delay_before,
    }
}

fn validate(wanted: WantedState) -> Result<(), EncodeError> {
    let WantedState::Effect(effect, brightness, speed) = wanted else {
        return Ok(());
    };
    encode(brightness_cmd(brightness))?;
    encode(start_cmd(effect))?;
    encode(speed_cmd(speed))?;
    Ok(())
}

fn color_cmd(red: u8, green: u8, blue: u8) -> Command {
    Command::Color { red, green, blue }
}

fn brightness_cmd(percent: u8) -> Command {
    Command::Brightness { percent }
}

fn start_cmd(effect: u8) -> Command {
    Command::StartEffect { effect }
}

fn speed_cmd(percent: u8) -> Command {
    Command::EffectSpeed { percent }
}

fn color_sequence(red: u8, green: u8, blue: u8, power_on: bool) -> Vec<Step> {
    let mut steps = Vec::new();
    if power_on {
        steps.push(step(Command::PowerOn, Duration::ZERO));
        steps.push(step(color_cmd(red, green, blue), SEQUENCE_STEP_INTERVAL));
    } else {
        steps.push(step(color_cmd(red, green, blue), Duration::ZERO));
    }
    steps.push(step(brightness_cmd(MAX_PERCENT), SEQUENCE_STEP_INTERVAL));
    steps
}

fn effect_sequence(power_on: bool, effect: u8, brightness: u8, speed: u8) -> Vec<Step> {
    let mut steps = Vec::new();
    if power_on {
        steps.push(step(Command::PowerOn, Duration::ZERO));
        steps.push(step(brightness_cmd(brightness), SEQUENCE_STEP_INTERVAL));
    } else {
        steps.push(step(brightness_cmd(brightness), Duration::ZERO));
    }
    steps.push(step(start_cmd(effect), SEQUENCE_STEP_INTERVAL));
    steps.push(step(speed_cmd(speed), EFFECT_SPEED_DELAY));
    steps
}

fn full(wanted: WantedState) -> Vec<Step> {
    match wanted {
        WantedState::Off => vec![step(Command::PowerOff, Duration::ZERO)],
        WantedState::Color(r, g, b) => color_sequence(r, g, b, true),
        WantedState::Effect(e, br, sp) => effect_sequence(true, e, br, sp),
    }
}
