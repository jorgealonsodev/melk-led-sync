use melk_led_sync_core::melk_of10::{Command, EncodeError, MAX_EFFECT_NUMBER, MAX_PERCENT, encode};

#[test]
fn init_commands_match_prd_bytes() {
    assert_eq!(
        encode(Command::Init1).expect("init 1 encodes"),
        [0x7e, 0x07, 0x83]
    );
    assert_eq!(
        encode(Command::Init2).expect("init 2 encodes"),
        [0x7e, 0x04, 0x04]
    );
}

#[test]
fn power_commands_match_prd_bytes() {
    assert_eq!(
        encode(Command::PowerOn).expect("power on encodes"),
        [0x7e, 0x00, 0x04, 0xf0, 0x00, 0x01, 0xff, 0x00, 0xef]
    );
    assert_eq!(
        encode(Command::PowerOff).expect("power off encodes"),
        [0x7e, 0x00, 0x04, 0x00, 0x00, 0x00, 0xff, 0x00, 0xef]
    );
}

#[test]
fn color_encodes_rr_gg_bb_in_place() {
    assert_eq!(
        encode(Command::Color {
            red: 0x12,
            green: 0x34,
            blue: 0x56,
        })
        .expect("color encodes"),
        [0x7e, 0x00, 0x05, 0x03, 0x12, 0x34, 0x56, 0x00, 0xef]
    );
}

#[test]
fn color_accepts_channel_boundaries() {
    assert_eq!(
        encode(Command::Color {
            red: 0,
            green: 0,
            blue: 0,
        })
        .expect("black encodes"),
        [0x7e, 0x00, 0x05, 0x03, 0x00, 0x00, 0x00, 0x00, 0xef]
    );
    assert_eq!(
        encode(Command::Color {
            red: 255,
            green: 255,
            blue: 255,
        })
        .expect("white encodes"),
        [0x7e, 0x00, 0x05, 0x03, 0xff, 0xff, 0xff, 0x00, 0xef]
    );
}

#[test]
fn brightness_encodes_percent_at_bounds() {
    for (percent, byte) in [(0, 0x00), (80, 0x50), (MAX_PERCENT, 0x64)] {
        assert_eq!(
            encode(Command::Brightness { percent }).expect("brightness in range encodes"),
            [0x7e, 0x00, 0x01, byte, 0x00, 0x00, 0x00, 0x00, 0xef]
        );
    }
}

#[test]
fn brightness_rejects_percent_above_100() {
    for percent in [101, 255] {
        let error = encode(Command::Brightness { percent })
            .expect_err("brightness above 100 must be rejected");
        assert_eq!(error, EncodeError::BrightnessOutOfRange { percent });
        assert_eq!(
            error.to_string(),
            format!("brightness {percent} is outside 0..=100")
        );
    }
}

#[test]
fn start_effect_encodes_catalogue_bounds() {
    for effect in [1, 61, MAX_EFFECT_NUMBER] {
        assert_eq!(
            encode(Command::StartEffect { effect }).expect("effect in range encodes"),
            [0x7e, 0x05, 0x03, effect, 0x06, 0xff, 0xff, 0x00, 0xef]
        );
    }
}

#[test]
fn start_effect_rejects_zero_and_above_220() {
    for effect in [0, 221, 255] {
        let error = encode(Command::StartEffect { effect })
            .expect_err("effect outside 1..=220 must be rejected");
        assert_eq!(error, EncodeError::EffectOutOfRange { effect });
        assert_eq!(
            error.to_string(),
            format!("effect number {effect} is outside 1..=220")
        );
    }
}

#[test]
fn effect_speed_encodes_percent_at_bounds() {
    for (percent, byte) in [(0, 0x00), (50, 0x32), (MAX_PERCENT, 0x64)] {
        assert_eq!(
            encode(Command::EffectSpeed { percent }).expect("speed in range encodes"),
            [0x7e, 0x04, 0x02, byte, 0xff, 0xff, 0xff, 0x00, 0xef]
        );
    }
}

#[test]
fn effect_speed_rejects_percent_above_100() {
    for percent in [101, 255] {
        let error =
            encode(Command::EffectSpeed { percent }).expect_err("speed above 100 must be rejected");
        assert_eq!(error, EncodeError::SpeedOutOfRange { percent });
        assert_eq!(
            error.to_string(),
            format!("effect speed {percent} is outside 0..=100")
        );
    }
}
