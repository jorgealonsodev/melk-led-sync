use melk_led_sync_ui::{
    ApplyOutcome, Effect, Language, LightState, Mode, Monitor, PreviewApp, Profile, Tx, text,
};

fn fixed(color: [u8; 3], brightness: u8) -> LightState {
    LightState {
        monitor: Some(Monitor::Left),
        enabled: true,
        mode: Mode::Fixed,
        fixed: melk_led_sync_ui::FixedSettings { color, brightness },
        effect: melk_led_sync_ui::EffectSettings {
            effect: Effect::Fire,
            speed: 50,
            brightness: 80,
        },
        ambilight: melk_led_sync_ui::AmbilightSettings {
            profile: Profile::Vivid,
            saturation: 140,
            smoothing_ms: 300,
            brightness: 80,
        },
    }
}

#[test]
fn language_follows_spanish_and_english_locales_and_toggles() {
    assert_eq!(Language::from_locale("es_ES.UTF-8"), Language::Spanish);
    assert_eq!(Language::from_locale("es"), Language::Spanish);
    assert_eq!(Language::from_locale("en_US.UTF-8"), Language::English);
    assert_eq!(Language::from_locale("fr_FR.UTF-8"), Language::English);
    assert_eq!(Language::from_locale(""), Language::English);
    assert_eq!(Language::Spanish.toggle(), Language::English);
    assert_eq!(Language::English.toggle(), Language::Spanish);
}

#[test]
fn prd_interface_strings_match_spanish_and_english() {
    let pairs = [
        (Tx::ThisLightShows, "This light shows", "Esta luz muestra"),
        (Tx::FixedColor, "Fixed color", "Color fijo"),
        (Tx::LightEffects, "Light effects", "Efectos de la luz"),
        (Tx::Ambilight, "Ambilight", "Ambilight"),
    ];
    for (key, english, spanish) in pairs {
        assert_eq!(text(Language::English, key), english);
        assert_eq!(text(Language::Spanish, key), spanish);
    }
    assert!(text(Language::English, Tx::DemoNotice).contains("no Bluetooth or screen capture"));
    assert!(text(Language::English, Tx::DemoBadge).contains("Preview demo"));
    assert!(text(Language::Spanish, Tx::DemoNotice).contains("sin Bluetooth ni captura"));
    assert!(text(Language::Spanish, Tx::DemoBadge).contains("vista previa"));
    assert!(text(Language::Spanish, Tx::ApplySkipped).contains("sin pantalla"));
}

#[test]
fn demo_has_two_independent_monitors_and_an_unassigned_light() {
    let app = PreviewApp::new(Language::English);
    let lights = app.lights();
    assert_eq!(lights.len(), 3);
    assert_eq!(lights[0].monitor, Some(Monitor::Left));
    assert_eq!(lights[1].monitor, Some(Monitor::Right));
    assert_eq!(lights[2].monitor, None);
    assert_eq!(lights[0].mode, Mode::Ambilight);
    assert_eq!(lights[1].mode, Mode::Effect);
    assert_eq!(lights[2].mode, Mode::Fixed);
    assert!(lights.iter().all(|light| light.enabled));
    assert_eq!(app.selected(), 0);
}

#[test]
fn selection_and_power_are_independent() {
    let mut app = PreviewApp::new(Language::English);
    assert!(app.select(1));
    assert_eq!(app.selected(), 1);
    assert!(!app.select(99));
    assert_eq!(app.selected(), 1);

    assert!(app.set_power(0, false));
    assert!(!app.lights()[0].enabled);
    assert!(app.lights()[1].enabled);
    assert!(app.lights()[2].enabled);
    assert!(!app.set_power(99, false));

    let right_mode = app.lights()[1].mode;
    assert!(app.set_mode(0, Mode::Fixed));
    assert_eq!(app.lights()[0].mode, Mode::Fixed);
    assert_eq!(app.lights()[1].mode, right_mode);
}

#[test]
fn mode_controls_update_only_the_chosen_light_and_remember_settings() {
    let mut app = PreviewApp::new(Language::English);
    let right_before = app.lights()[1].clone();

    assert!(app.set_mode(0, Mode::Fixed));
    assert_eq!(app.lights()[0].mode, Mode::Fixed);
    assert_eq!(app.lights()[1], right_before);

    app.select(2);
    assert!(!app.set_mode(2, Mode::Ambilight));
    assert_eq!(app.lights()[2].mode, Mode::Fixed);
    assert!(app.set_mode(2, Mode::Effect));

    assert!(app.set_brightness(0, 35));
    assert_eq!(app.lights()[0].fixed.brightness, 35);
    assert!(app.set_brightness(0, 250));
    assert_eq!(app.lights()[0].fixed.brightness, 100);
    assert!(!app.set_brightness(99, 50));
}

#[test]
fn preview_tracks_fixed_effect_and_ambilight_settings_live() {
    let mut app = PreviewApp::new(Language::English);
    let mut light = fixed([255, 0, 0], 100);
    assert_eq!(light.preview_rgb(), [255, 0, 0]);
    light.fixed.brightness = 50;
    assert_eq!(light.preview_rgb(), [128, 0, 0]);
    light.fixed.brightness = 0;
    assert_eq!(light.preview_rgb(), [0, 0, 0]);
    light.fixed.brightness = 100;
    light.enabled = false;
    assert_eq!(light.preview_rgb(), [0, 0, 0]);
    light.enabled = true;
    light.fixed.color = [10, 20, 30];
    assert_eq!(light.preview_rgb(), [10, 20, 30]);

    assert!(app.set_mode(0, Mode::Effect));
    assert!(app.set_brightness(0, 100));
    let effect_full = app.lights()[0].preview_rgb();
    assert_ne!(effect_full, [0, 0, 0]);
    assert!(app.set_brightness(0, 50));
    let effect_half = app.lights()[0].preview_rgb();
    assert!(effect_half[0] < effect_full[0]);

    assert!(app.set_mode(1, Mode::Ambilight));
    assert!(app.set_brightness(1, 100));
    let lights = app.lights();
    let mut ambilight = lights[1].clone();
    ambilight.ambilight.saturation = 0;
    let gray = ambilight.preview_rgb();
    assert_eq!(gray[0], gray[1]);
    assert_eq!(gray[1], gray[2]);
    assert!(gray[0] > 0);
    ambilight.ambilight.saturation = 140;
    let vivid = ambilight.preview_rgb();
    assert_ne!(vivid[0], vivid[1]);
    ambilight.ambilight.profile = Profile::Cinema;
    assert_ne!(ambilight.preview_rgb(), vivid);
}

#[test]
fn apply_to_all_copies_mode_and_settings_but_keeps_power_and_assignment() {
    let mut app = PreviewApp::new(Language::English);
    assert!(app.set_power(0, false));
    assert!(app.set_mode(0, Mode::Fixed));
    assert!(app.set_brightness(0, 40));
    app.selected_light_mut().fixed.color = [12, 34, 56];
    assert!(app.select(0));

    let outcome = app.apply_to_all();
    assert_eq!(
        outcome,
        ApplyOutcome {
            applied: 2,
            skipped_unassigned: 0
        }
    );
    assert_eq!(app.last_outcome(), Some(outcome));
    assert_eq!(app.lights()[1].mode, Mode::Fixed);
    assert_eq!(app.lights()[2].mode, Mode::Fixed);
    assert_eq!(app.lights()[1].fixed.color, [12, 34, 56]);
    assert_eq!(app.lights()[2].fixed.brightness, 40);
    assert!(!app.lights()[0].enabled);
    assert!(app.lights()[1].enabled);
    assert!(app.lights()[2].enabled);
    assert_eq!(app.lights()[2].monitor, None);

    assert!(app.set_mode(0, Mode::Ambilight));
    assert!(app.set_brightness(0, 70));
    app.selected_light_mut().ambilight.profile = Profile::Cinema;
    app.selected_light_mut().ambilight.saturation = 160;
    app.selected_light_mut().ambilight.brightness = 70;
    let outcome = app.apply_to_all();
    assert_eq!(
        outcome,
        ApplyOutcome {
            applied: 1,
            skipped_unassigned: 1
        }
    );
    assert_eq!(app.lights()[1].mode, Mode::Ambilight);
    assert_eq!(app.lights()[1].ambilight.profile, Profile::Cinema);
    assert_eq!(app.lights()[1].ambilight.saturation, 160);
    assert_eq!(app.lights()[1].ambilight.brightness, 70);
    assert_eq!(app.lights()[2].mode, Mode::Fixed);
}

#[test]
fn mode_summaries_are_localized() {
    let app = PreviewApp::new(Language::Spanish);
    let left = &app.lights()[0];
    assert!(left.mode_summary(Language::Spanish).contains("Ambilight"));
    assert!(left.mode_summary(Language::Spanish).contains("Vívido"));
    let right = &app.lights()[1];
    assert!(right.mode_summary(Language::English).contains("Effect"));
    assert!(right.mode_summary(Language::Spanish).contains("Efecto"));
    assert!(right.mode_summary(Language::Spanish).contains("Fuego"));
    let spare = &app.lights()[2];
    assert!(spare.mode_summary(Language::Spanish).contains("Color fijo"));
}

#[test]
fn headless_render_smoke_covers_languages_and_modes() {
    let ctx = eframe::egui::Context::default();
    let mut app = PreviewApp::new(Language::English);
    for language in [Language::English, Language::Spanish] {
        app.set_language(language);
        for index in 0..app.lights().len() {
            app.select(index);
            for mode in [Mode::Fixed, Mode::Effect, Mode::Ambilight] {
                if app.set_mode(index, mode) {
                    let output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                        app.render(ui);
                    });
                    assert!(!output.shapes.is_empty());
                    output.drop_without_applying_deltas();
                }
            }
        }
    }
}
