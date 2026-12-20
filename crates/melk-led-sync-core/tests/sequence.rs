use std::time::Duration;

use melk_led_sync_core::melk_of10::{Command, EncodeError, encode};
use melk_led_sync_core::sequence::{LightState, Step, WantedState, plan_connect, plan_transition};

fn s(command: Command, delay_ms: u64) -> Step {
    Step {
        command,
        delay_before: Duration::from_millis(delay_ms),
    }
}

fn b(percent: u8, delay_ms: u64) -> Step {
    s(Command::Brightness { percent }, delay_ms)
}

fn c(red: u8, green: u8, blue: u8, delay_ms: u64) -> Step {
    s(Command::Color { red, green, blue }, delay_ms)
}

fn fx(effect: u8, delay_ms: u64) -> Step {
    s(Command::StartEffect { effect }, delay_ms)
}

fn sp(percent: u8, delay_ms: u64) -> Step {
    s(Command::EffectSpeed { percent }, delay_ms)
}

fn color(red: u8, green: u8, blue: u8) -> WantedState {
    WantedState::Color(red, green, blue)
}

fn wanted(effect: u8, brightness: u8, speed: u8) -> WantedState {
    WantedState::Effect(effect, brightness, speed)
}

fn running(effect: u8, brightness: u8, speed: u8) -> LightState {
    LightState::Effect(effect, brightness, speed)
}

fn check(previous: LightState, target: WantedState, expected: Vec<Step>) {
    assert_eq!(plan_transition(previous, target), Ok(expected));
}

fn check_connect(target: WantedState, needs_init: bool, expected: Vec<Step>) {
    assert_eq!(plan_connect(target, needs_init), Ok(expected));
}

fn full_color(red: u8, green: u8, blue: u8) -> Vec<Step> {
    vec![
        s(Command::PowerOn, 0),
        c(red, green, blue, 150),
        b(100, 150),
    ]
}

fn full_effect(effect: u8, brightness: u8, speed: u8) -> Vec<Step> {
    vec![
        s(Command::PowerOn, 0),
        b(brightness, 150),
        fx(effect, 150),
        sp(speed, 300),
    ]
}

fn to_effect(effect: u8, brightness: u8, speed: u8) -> Vec<Step> {
    vec![b(brightness, 0), fx(effect, 150), sp(speed, 300)]
}

fn with_init(mut rest: Vec<Step>) -> Vec<Step> {
    let mut steps = vec![s(Command::Init1, 0), s(Command::Init2, 150)];
    if let Some(first) = rest.first_mut() {
        first.delay_before = Duration::from_millis(150);
    }
    steps.extend(rest);
    steps
}

#[test]
fn full_color_sequence_from_unknown_and_off() {
    for previous in [LightState::Unknown, LightState::Off] {
        check(
            previous,
            color(0x12, 0x34, 0x56),
            full_color(0x12, 0x34, 0x56),
        );
    }
}

#[test]
fn full_effect_sequence_waits_300ms_before_speed() {
    for previous in [LightState::Unknown, LightState::Off] {
        check(previous, wanted(61, 70, 40), full_effect(61, 70, 40));
    }
    check(LightState::Off, wanted(1, 0, 100), full_effect(1, 0, 100));
}

#[test]
fn off_sequence_and_no_op() {
    let off = vec![s(Command::PowerOff, 0)];
    check(LightState::Unknown, WantedState::Off, off.clone());
    check(LightState::Off, WantedState::Off, vec![]);
    check(LightState::Color(4, 5, 6), WantedState::Off, off.clone());
    check(running(5, 80, 50), WantedState::Off, off);
}

#[test]
fn connect_without_init_uses_full_sequence() {
    check_connect(color(1, 2, 3), false, full_color(1, 2, 3));
    check_connect(wanted(1, 50, 10), false, full_effect(1, 50, 10));
    check_connect(WantedState::Off, false, vec![s(Command::PowerOff, 0)]);
}

#[test]
fn connect_with_init_spaces_init_and_full_sequence_by_150ms() {
    check_connect(color(10, 20, 30), true, with_init(full_color(10, 20, 30)));
    check_connect(
        wanted(220, 100, 0),
        true,
        with_init(full_effect(220, 100, 0)),
    );
    check_connect(
        WantedState::Off,
        true,
        with_init(vec![s(Command::PowerOff, 0)]),
    );
}

#[test]
fn color_transitions_are_pre_scaled_and_restore_full_brightness() {
    let from = LightState::Color(10, 20, 30);
    check(from, color(10, 20, 30), vec![]);
    check(from, color(0, 150, 255), vec![c(0, 150, 255, 0)]);
    check(
        LightState::Color(255, 255, 255),
        color(0, 0, 0),
        vec![c(0, 0, 0, 0)],
    );
    check(
        running(61, 20, 30),
        color(128, 64, 32),
        vec![c(128, 64, 32, 0), b(100, 150)],
    );
}

#[test]
fn entering_or_changing_an_effect_uses_full_effect_sequence() {
    check(
        LightState::Color(1, 2, 3),
        wanted(5, 80, 50),
        to_effect(5, 80, 50),
    );
    check(running(5, 80, 50), wanted(6, 80, 50), to_effect(6, 80, 50));
}

#[test]
fn effect_parameter_edits_send_only_changed_commands() {
    let from = running(5, 80, 50);
    check(from, wanted(5, 80, 50), vec![]);
    check(from, wanted(5, 55, 50), vec![b(55, 0)]);
    check(from, wanted(5, 80, 25), vec![sp(25, 0)]);
    check(from, wanted(5, 55, 25), vec![b(55, 0), sp(25, 150)]);
}

fn check_invalid(target: WantedState, error: EncodeError) {
    assert_eq!(plan_transition(LightState::Unknown, target), Err(error));
    assert_eq!(plan_transition(running(5, 80, 50), target), Err(error));
    assert_eq!(plan_connect(target, true), Err(error));
}

#[test]
fn invalid_wanted_effect_values_are_rejected() {
    check_invalid(
        wanted(0, 80, 50),
        EncodeError::EffectOutOfRange { effect: 0 },
    );
    check_invalid(
        wanted(221, 80, 50),
        EncodeError::EffectOutOfRange { effect: 221 },
    );
    check_invalid(
        wanted(5, 101, 50),
        EncodeError::BrightnessOutOfRange { percent: 101 },
    );
    check_invalid(
        wanted(5, 80, 101),
        EncodeError::SpeedOutOfRange { percent: 101 },
    );
    let invalid = running(5, 101, 50);
    assert_eq!(
        plan_transition(invalid, wanted(5, 101, 50)),
        Err(EncodeError::BrightnessOutOfRange { percent: 101 })
    );
}

#[test]
fn planned_commands_all_encode_with_the_existing_encoder() {
    let plans = [
        plan_connect(wanted(220, 0, 100), true),
        plan_connect(color(255, 0, 128), true),
        plan_transition(LightState::Unknown, WantedState::Off),
    ];
    for plan in plans {
        let plan = plan.expect("test plan");
        assert!(!plan.is_empty());
        for item in plan {
            encode(item.command).expect("planned command encodes");
        }
    }
}
