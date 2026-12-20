//! Native preview UI for melk-led-sync (PRD §10.1, §12).
//!
//! This preview is deliberately local-only: it drives no Bluetooth light and
//! captures no screen. It shows two independently controlled monitor lights and
//! one unassigned light, with localized controls and a simulated live preview.

#![forbid(unsafe_code)]

pub mod live;

mod fonts;
mod i18n;

pub use i18n::Language;

use eframe::egui::{self, Color32, RichText, Stroke};

/// Translatable interface strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tx {
    DemoBadge,
    DemoNotice,
    Overview,
    MonitorLeft,
    MonitorRight,
    NoScreen,
    ThisLightShows,
    FixedColor,
    LightEffects,
    Ambilight,
    On,
    Off,
    Power,
    Selected,
    Brightness,
    Color,
    PresetWarmWhite,
    PresetRed,
    PresetOrange,
    PresetGreen,
    PresetBlue,
    PresetViolet,
    Effect,
    Speed,
    Profile,
    Saturation,
    Smoothing,
    Balanced,
    Vivid,
    Cinema,
    EffectRainbowUp,
    EffectFire,
    EffectChase,
    EffectPulseFlash,
    FlashWarning,
    SimulatedPreview,
    NoCaptureNote,
    ApplyToAll,
    AppliedToAll,
    ApplySkipped,
    ShortcutsHint,
    AppName,
    WindowTitle,
    IndexedTitle,
    UnitPercent,
    UnitMilliseconds,
    MiddleDot,
    ModeFixed,
    ModeEffect,
    ModeAmbilight,
    StatusPower,
    StatusSelected,
    DisabledAmbilightHint,
    BrightnessValue,
}

impl Tx {
    /// Every demo translation key.
    pub const ALL: &'static [Self] = &[
        Self::DemoBadge,
        Self::DemoNotice,
        Self::Overview,
        Self::MonitorLeft,
        Self::MonitorRight,
        Self::NoScreen,
        Self::ThisLightShows,
        Self::FixedColor,
        Self::LightEffects,
        Self::Ambilight,
        Self::On,
        Self::Off,
        Self::Power,
        Self::Selected,
        Self::Brightness,
        Self::Color,
        Self::PresetWarmWhite,
        Self::PresetRed,
        Self::PresetOrange,
        Self::PresetGreen,
        Self::PresetBlue,
        Self::PresetViolet,
        Self::Effect,
        Self::Speed,
        Self::Profile,
        Self::Saturation,
        Self::Smoothing,
        Self::Balanced,
        Self::Vivid,
        Self::Cinema,
        Self::EffectRainbowUp,
        Self::EffectFire,
        Self::EffectChase,
        Self::EffectPulseFlash,
        Self::FlashWarning,
        Self::SimulatedPreview,
        Self::NoCaptureNote,
        Self::ApplyToAll,
        Self::AppliedToAll,
        Self::ApplySkipped,
        Self::ShortcutsHint,
        Self::AppName,
        Self::WindowTitle,
        Self::IndexedTitle,
        Self::UnitPercent,
        Self::UnitMilliseconds,
        Self::MiddleDot,
        Self::ModeFixed,
        Self::ModeEffect,
        Self::ModeAmbilight,
        Self::StatusPower,
        Self::StatusSelected,
        Self::DisabledAmbilightHint,
        Self::BrightnessValue,
    ];

    /// Stable catalog key for this interface string.
    pub(crate) const fn key(self) -> &'static str {
        use Tx::*;
        match self {
            DemoBadge => "demo.badge",
            DemoNotice => "demo.notice",
            Overview => "demo.overview",
            MonitorLeft => "demo.monitor_left",
            MonitorRight => "demo.monitor_right",
            NoScreen => "demo.no_screen",
            ThisLightShows => "common.this_light_shows",
            FixedColor => "common.fixed_color",
            LightEffects => "common.light_effects",
            Ambilight => "common.ambilight",
            On => "common.on",
            Off => "common.off",
            Power => "common.power",
            Selected => "demo.selected",
            Brightness => "common.brightness",
            Color => "common.color",
            PresetWarmWhite => "common.preset_warm_white",
            PresetRed => "common.preset_red",
            PresetOrange => "common.preset_orange",
            PresetGreen => "common.preset_green",
            PresetBlue => "common.preset_blue",
            PresetViolet => "common.preset_violet",
            Effect => "common.effect",
            Speed => "common.speed",
            Profile => "demo.profile",
            Saturation => "demo.saturation",
            Smoothing => "demo.smoothing",
            Balanced => "demo.profile_balanced",
            Vivid => "demo.profile_vivid",
            Cinema => "demo.profile_cinema",
            EffectRainbowUp => "common.effect_rainbow_up",
            EffectFire => "common.effect_fire",
            EffectChase => "common.effect_chase",
            EffectPulseFlash => "common.effect_pulse_flash",
            FlashWarning => "demo.flash_warning",
            SimulatedPreview => "demo.simulated_preview",
            NoCaptureNote => "demo.no_capture_note",
            ApplyToAll => "demo.apply_to_all",
            AppliedToAll => "demo.applied_to_all",
            ApplySkipped => "demo.apply_skipped",
            ShortcutsHint => "demo.shortcuts_hint",
            AppName => "app.name",
            WindowTitle => "demo.window_title",
            IndexedTitle => "common.indexed_title",
            UnitPercent => "common.unit_percent",
            UnitMilliseconds => "common.unit_milliseconds",
            MiddleDot => "common.middle_dot",
            ModeFixed => "demo.mode_fixed",
            ModeEffect => "demo.mode_effect",
            ModeAmbilight => "demo.mode_ambilight",
            StatusPower => "demo.status_power",
            StatusSelected => "demo.status_selected",
            DisabledAmbilightHint => "demo.disabled_ambilight_hint",
            BrightnessValue => "demo.brightness_value",
        }
    }
}

fn format_tx(language: Language, key: Tx, args: &[(&str, &str)]) -> String {
    i18n::format(language, key.key(), args)
}

/// Returns the localized text for `key`.
pub fn text(language: Language, key: Tx) -> &'static str {
    i18n::translate(language, key.key())
}

/// Physical screen a light is assigned to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Monitor {
    Left,
    Right,
}

/// Active output mode (PRD F40).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Fixed,
    Effect,
    Ambilight,
}

/// Ambilight color profile (PRD §8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Balanced,
    Vivid,
    Cinema,
}

impl Profile {
    pub const ALL: [Self; 3] = [Self::Balanced, Self::Vivid, Self::Cinema];
}

/// Representative built-in MELK effects from the reference catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    RainbowUp,
    Fire,
    Chase,
    PulseFlash,
}

impl Effect {
    pub const ALL: [Self; 4] = [Self::RainbowUp, Self::Fire, Self::Chase, Self::PulseFlash];

    fn may_flash(self) -> bool {
        matches!(self, Self::PulseFlash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedSettings {
    pub color: [u8; 3],
    pub brightness: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectSettings {
    pub effect: Effect,
    pub speed: u8,
    pub brightness: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbilightSettings {
    pub profile: Profile,
    pub saturation: u8,
    pub smoothing_ms: u16,
    pub brightness: u8,
}

/// Independent preview state for one light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightState {
    pub monitor: Option<Monitor>,
    pub enabled: bool,
    pub mode: Mode,
    pub fixed: FixedSettings,
    pub effect: EffectSettings,
    pub ambilight: AmbilightSettings,
}

impl LightState {
    /// Brightness of the active mode (`0..=100`).
    pub fn brightness(&self) -> u8 {
        match self.mode {
            Mode::Fixed => self.fixed.brightness,
            Mode::Effect => self.effect.brightness,
            Mode::Ambilight => self.ambilight.brightness,
        }
    }

    /// Mutable brightness of the active mode.
    pub fn brightness_mut(&mut self) -> &mut u8 {
        match self.mode {
            Mode::Fixed => &mut self.fixed.brightness,
            Mode::Effect => &mut self.effect.brightness,
            Mode::Ambilight => &mut self.ambilight.brightness,
        }
    }

    /// Updates the active mode brightness, clamped to `0..=100`.
    pub fn set_brightness(&mut self, value: u8) {
        *self.brightness_mut() = value.min(100);
    }

    /// Simulated preview color, including power, brightness and mode settings.
    pub fn preview_rgb(&self) -> [u8; 3] {
        if !self.enabled {
            return [0, 0, 0];
        }
        match self.mode {
            Mode::Fixed => scale_rgb(self.fixed.color, self.fixed.brightness),
            Mode::Effect => scale_rgb(effect_color(self.effect.effect), self.effect.brightness),
            Mode::Ambilight => self.ambilight_preview(),
        }
    }

    fn ambilight_preview(&self) -> [u8; 3] {
        let base = match self.monitor {
            Some(Monitor::Left) => [150.0, 70.0, 220.0],
            Some(Monitor::Right) => [40.0, 140.0, 210.0],
            None => [120.0, 120.0, 120.0],
        };
        let (white, peak) = match self.ambilight.profile {
            Profile::Balanced | Profile::Vivid => ([1.0, 1.0, 1.0], 1.0),
            Profile::Cinema => ([1.0, 0.85, 0.65], 0.7),
        };
        let mut rgb = [
            base[0] / 255.0 * white[0] * peak,
            base[1] / 255.0 * white[1] * peak,
            base[2] / 255.0 * white[2] * peak,
        ];
        let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        let saturation = f32::from(self.ambilight.saturation) / 100.0;
        for channel in &mut rgb {
            *channel = (luma + saturation * (*channel - luma)).clamp(0.0, 1.0);
        }
        let scaled = [
            (rgb[0] * 255.0).round() as u8,
            (rgb[1] * 255.0).round() as u8,
            (rgb[2] * 255.0).round() as u8,
        ];
        scale_rgb(scaled, self.ambilight.brightness)
    }

    /// Card summary shown in the overview, localized.
    pub fn mode_summary(&self, language: Language) -> String {
        match self.mode {
            Mode::Fixed => {
                let color = rgb_hex(self.fixed.color);
                format_tx(
                    language,
                    Tx::ModeFixed,
                    &[("label", text(language, Tx::FixedColor)), ("value", &color)],
                )
            }
            Mode::Effect => format_tx(
                language,
                Tx::ModeEffect,
                &[
                    ("label", text(language, Tx::Effect)),
                    ("value", effect_name(language, self.effect.effect)),
                ],
            ),
            Mode::Ambilight => format_tx(
                language,
                Tx::ModeAmbilight,
                &[
                    ("label", text(language, Tx::Ambilight)),
                    ("value", profile_name(language, self.ambilight.profile)),
                ],
            ),
        }
    }
}

/// Result of applying the selected mode to all lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyOutcome {
    pub applied: usize,
    pub skipped_unassigned: usize,
}

/// Last explicit keyboard or pointer action shown in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Power { index: usize, enabled: bool },
    Applied(ApplyOutcome),
}

/// Preview application state and UI (PRD §10.1, §12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewApp {
    language: Language,
    lights: Vec<LightState>,
    selected: usize,
    last_outcome: Option<ApplyOutcome>,
    status: Option<Status>,
    styled: bool,
}

impl PreviewApp {
    /// Builds the two-monitor plus unassigned-light demo in `language`.
    pub fn new(language: Language) -> Self {
        let ambilight = AmbilightSettings {
            profile: Profile::Vivid,
            saturation: 140,
            smoothing_ms: 300,
            brightness: 80,
        };
        Self {
            language,
            lights: vec![
                LightState {
                    monitor: Some(Monitor::Left),
                    enabled: true,
                    mode: Mode::Ambilight,
                    fixed: FixedSettings {
                        color: [255, 180, 107],
                        brightness: 100,
                    },
                    effect: EffectSettings {
                        effect: Effect::RainbowUp,
                        speed: 50,
                        brightness: 100,
                    },
                    ambilight: ambilight.clone(),
                },
                LightState {
                    monitor: Some(Monitor::Right),
                    enabled: true,
                    mode: Mode::Effect,
                    fixed: FixedSettings {
                        color: [58, 134, 255],
                        brightness: 100,
                    },
                    effect: EffectSettings {
                        effect: Effect::Fire,
                        speed: 60,
                        brightness: 90,
                    },
                    ambilight: ambilight.clone(),
                },
                LightState {
                    monitor: None,
                    enabled: true,
                    mode: Mode::Fixed,
                    fixed: FixedSettings {
                        color: [46, 204, 113],
                        brightness: 100,
                    },
                    effect: EffectSettings {
                        effect: Effect::Chase,
                        speed: 50,
                        brightness: 100,
                    },
                    ambilight,
                },
            ],
            selected: 0,
            last_outcome: None,
            status: None,
            styled: false,
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    pub fn lights(&self) -> &[LightState] {
        &self.lights
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Selects a light card; returns `false` for an invalid index.
    pub fn select(&mut self, index: usize) -> bool {
        if index < self.lights.len() {
            self.selected = index;
            true
        } else {
            false
        }
    }

    pub fn selected_light_mut(&mut self) -> &mut LightState {
        self.last_outcome = None;
        &mut self.lights[self.selected]
    }

    /// Turns one light on or off independently.
    pub fn set_power(&mut self, index: usize, enabled: bool) -> bool {
        if let Some(light) = self.lights.get_mut(index) {
            light.enabled = enabled;
            self.last_outcome = None;
            true
        } else {
            false
        }
    }

    /// Changes one light's mode; Ambilight requires an assigned screen.
    pub fn set_mode(&mut self, index: usize, mode: Mode) -> bool {
        let Some(light) = self.lights.get_mut(index) else {
            return false;
        };
        if mode == Mode::Ambilight && light.monitor.is_none() {
            return false;
        }
        light.mode = mode;
        self.last_outcome = None;
        true
    }

    /// Sets the active mode brightness for one light (`0..=100`).
    pub fn set_brightness(&mut self, index: usize, value: u8) -> bool {
        if let Some(light) = self.lights.get_mut(index) {
            light.set_brightness(value);
            self.last_outcome = None;
            true
        } else {
            false
        }
    }

    /// Copies the selected mode and its settings to every eligible light.
    ///
    /// Power, assignments and other-mode settings are preserved. For Ambilight,
    /// lights without a screen are skipped and counted.
    pub fn apply_to_all(&mut self) -> ApplyOutcome {
        let Some(source) = self.lights.get(self.selected).cloned() else {
            return ApplyOutcome {
                applied: 0,
                skipped_unassigned: 0,
            };
        };
        let mut applied = 0;
        let mut skipped_unassigned = 0;
        for (index, light) in self.lights.iter_mut().enumerate() {
            if index == self.selected {
                continue;
            }
            if source.mode == Mode::Ambilight && light.monitor.is_none() {
                skipped_unassigned += 1;
                continue;
            }
            light.mode = source.mode;
            match source.mode {
                Mode::Fixed => light.fixed = source.fixed.clone(),
                Mode::Effect => light.effect = source.effect.clone(),
                Mode::Ambilight => light.ambilight = source.ambilight.clone(),
            }
            applied += 1;
        }
        let outcome = ApplyOutcome {
            applied,
            skipped_unassigned,
        };
        self.last_outcome = Some(outcome);
        outcome
    }

    pub fn last_outcome(&self) -> Option<ApplyOutcome> {
        self.last_outcome
    }

    /// Localized one-line status for the status bar.
    pub fn status_text(&self) -> String {
        let language = self.language;
        match self.status {
            Some(Status::Power { index, enabled }) => {
                let Some(light) = self.lights.get(index) else {
                    return String::new();
                };
                let light_title = monitor_title(light.monitor, language);
                let state = if enabled {
                    text(language, Tx::On)
                } else {
                    text(language, Tx::Off)
                };
                format_tx(
                    language,
                    Tx::StatusPower,
                    &[("light", &light_title), ("state", state)],
                )
            }
            Some(Status::Applied(outcome)) => {
                if outcome.skipped_unassigned > 0 {
                    text(language, Tx::ApplySkipped).to_owned()
                } else {
                    text(language, Tx::AppliedToAll).to_owned()
                }
            }
            None => {
                let Some(light) = self.lights.get(self.selected) else {
                    return String::new();
                };
                let light_title = monitor_title(light.monitor, language);
                let mode_summary = light.mode_summary(language);
                format_tx(
                    language,
                    Tx::StatusSelected,
                    &[
                        ("selected", text(language, Tx::Selected)),
                        ("light", &light_title),
                        ("mode", &mode_summary),
                    ],
                )
            }
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|input| input.events.clone());
        for event in events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if modifiers.alt
                || modifiers.ctrl
                || modifiers.command
                || modifiers.mac_cmd
                || modifiers.shift
            {
                continue;
            }
            match key {
                egui::Key::Num1 | egui::Key::Num2 | egui::Key::Num3 => {
                    let index = match key {
                        egui::Key::Num1 => 0,
                        egui::Key::Num2 => 1,
                        _ => 2,
                    };
                    if self.select(index) {
                        self.status = None;
                    }
                }
                egui::Key::P => {
                    let index = self.selected;
                    let toggled = self.lights.get_mut(index).map(|light| {
                        light.enabled = !light.enabled;
                        light.enabled
                    });
                    if let Some(enabled) = toggled {
                        self.last_outcome = None;
                        self.status = Some(Status::Power { index, enabled });
                    }
                }
                egui::Key::A => {
                    let outcome = self.apply_to_all();
                    self.status = Some(Status::Applied(outcome));
                }
                egui::Key::L => {
                    self.language = self.language.toggle();
                }
                _ => {}
            }
        }
    }

    fn render_controls(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let t = |key| text(language, key);
        let index = self.selected;
        let Some(mut light) = self.lights.get(index).cloned() else {
            return;
        };
        let mut changed = false;
        let full_width = ui.available_width().max(240.0);
        let combo_width = (full_width - 170.0).clamp(150.0, 240.0);
        let slider_width = (full_width - 150.0).clamp(140.0, 300.0);

        ui.horizontal_wrapped(|ui| {
            ui.heading(RichText::new(monitor_title(light.monitor, language)).color(TEXT));
            let (state_label, state_color) = if light.enabled {
                (t(Tx::On), ON)
            } else {
                (t(Tx::Off), TEXT_MUTED)
            };
            ui.label(
                RichText::new(state_label)
                    .strong()
                    .color(state_color)
                    .background_color(SURFACE),
            );
        });
        ui.label(
            RichText::new(light.mode_summary(language))
                .color(TEXT_SECONDARY)
                .size(14.0),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(t(Tx::ThisLightShows))
                .strong()
                .size(16.0)
                .color(TEXT),
        );
        ui.add_space(2.0);
        let button_width = ((full_width - 16.0) / 3.0).clamp(92.0, 170.0);
        ui.horizontal_wrapped(|ui| {
            for mode in [Mode::Fixed, Mode::Effect, Mode::Ambilight] {
                let label = match mode {
                    Mode::Fixed => t(Tx::FixedColor),
                    Mode::Effect => t(Tx::LightEffects),
                    Mode::Ambilight => t(Tx::Ambilight),
                };
                let enabled = mode != Mode::Ambilight || light.monitor.is_some();
                let selected = light.mode == mode;
                let text_color = if !enabled {
                    TEXT_MUTED
                } else if selected {
                    Color32::WHITE
                } else {
                    TEXT
                };
                let button = egui::Button::new(RichText::new(label).strong().color(text_color))
                    .fill(if selected { ACCENT_DARK } else { SURFACE })
                    .stroke(Stroke::new(
                        if selected { 1.5 } else { 1.0 },
                        if selected { ACCENT } else { BORDER },
                    ))
                    .corner_radius(8)
                    .min_size(egui::vec2(button_width, 38.0));
                let response = ui.add_enabled(enabled, button);
                focus_ring(ui, &response);
                if enabled {
                    if response.clicked() && !selected {
                        light.mode = mode;
                        changed = true;
                    }
                } else {
                    let hint = format_tx(
                        language,
                        Tx::DisabledAmbilightHint,
                        &[
                            ("ambilight", t(Tx::Ambilight)),
                            ("no_screen", t(Tx::NoScreen)),
                        ],
                    );
                    response.on_disabled_hover_text(hint);
                }
            }
        });
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width((full_width - 22.0).max(200.0));
                ui.spacing_mut().slider_width = slider_width;
                ui.spacing_mut().combo_width = combo_width;
                match light.mode {
                    Mode::Fixed => {
                        ui.horizontal(|ui| {
                            let label = ui.label(RichText::new(t(Tx::Color)).strong().color(TEXT));
                            let response = ui
                                .color_edit_button_srgb(&mut light.fixed.color)
                                .labelled_by(label.id);
                            focus_ring(ui, &response);
                            changed |= response.changed();
                            ui.monospace(
                                RichText::new(rgb_hex(light.fixed.color))
                                    .strong()
                                    .color(TEXT),
                            );
                        });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for (color, key) in PRESETS {
                                let fill = Color32::from_rgb(color[0], color[1], color[2]);
                                let foreground = contrast_text(color);
                                let current = light.fixed.color == color;
                                let button = egui::Button::new(
                                    RichText::new(t(key)).color(foreground).strong(),
                                )
                                .fill(fill)
                                .stroke(Stroke::new(
                                    if current { 2.0 } else { 1.0 },
                                    if current { Color32::WHITE } else { BORDER },
                                ))
                                .corner_radius(8)
                                .min_size(egui::vec2(88.0, 34.0));
                                let response = ui.add(button);
                                focus_ring(ui, &response);
                                if response.clicked() {
                                    light.fixed.color = color;
                                    changed = true;
                                }
                            }
                        });
                    }
                    Mode::Effect => {
                        egui::Grid::new("effect_controls")
                            .num_columns(2)
                            .spacing([14.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new(t(Tx::Effect)).strong().color(TEXT));
                                egui::ComboBox::from_id_salt("effect_combo")
                                    .width(combo_width)
                                    .selected_text(RichText::new(effect_name(
                                        language,
                                        light.effect.effect,
                                    )))
                                    .show_ui(ui, |ui| {
                                        for effect in Effect::ALL {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut light.effect.effect,
                                                    effect,
                                                    effect_name(language, effect),
                                                )
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                                ui.label(RichText::new(t(Tx::Speed)).strong().color(TEXT));
                                let response =
                                    ui.add(egui::Slider::new(&mut light.effect.speed, 0..=100));
                                focus_ring(ui, &response);
                                changed |= response.changed();
                                ui.end_row();
                            });
                        if light.effect.effect.may_flash() {
                            ui.add_space(6.0);
                            ui.label(RichText::new(t(Tx::FlashWarning)).strong().color(WARN));
                        }
                    }
                    Mode::Ambilight => {
                        egui::Grid::new("ambilight_controls")
                            .num_columns(2)
                            .spacing([14.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new(t(Tx::Profile)).strong().color(TEXT));
                                egui::ComboBox::from_id_salt("profile_combo")
                                    .width(combo_width)
                                    .selected_text(RichText::new(profile_name(
                                        language,
                                        light.ambilight.profile,
                                    )))
                                    .show_ui(ui, |ui| {
                                        for profile in Profile::ALL {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut light.ambilight.profile,
                                                    profile,
                                                    profile_name(language, profile),
                                                )
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                                ui.label(RichText::new(t(Tx::Saturation)).strong().color(TEXT));
                                let response = ui.add(egui::Slider::new(
                                    &mut light.ambilight.saturation,
                                    0..=200,
                                ));
                                focus_ring(ui, &response);
                                changed |= response.changed();
                                ui.end_row();
                                ui.label(RichText::new(t(Tx::Smoothing)).strong().color(TEXT));
                                let milliseconds = text(language, Tx::UnitMilliseconds);
                                let response = ui.add(
                                    egui::Slider::new(&mut light.ambilight.smoothing_ms, 0..=3000)
                                        .step_by(50.0)
                                        .suffix(format!(" {milliseconds}")),
                                );
                                focus_ring(ui, &response);
                                changed |= response.changed();
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t(Tx::NoCaptureNote))
                                .color(TEXT_SECONDARY)
                                .italics(),
                        );
                    }
                }
            });
        ui.add_space(6.0);
        egui::Grid::new("brightness_control")
            .num_columns(2)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = slider_width;
                ui.label(RichText::new(t(Tx::Brightness)).strong().color(TEXT));
                let response = ui.add(egui::Slider::new(light.brightness_mut(), 0..=100));
                focus_ring(ui, &response);
                changed |= response.changed();
                ui.end_row();
            });
        ui.add_space(6.0);
        ui.label(
            RichText::new(t(Tx::SimulatedPreview))
                .strong()
                .size(15.0)
                .color(TEXT),
        );
        ui.add_space(2.0);
        let preview = light.preview_rgb();
        draw_swatch(ui, preview, full_width, 44.0);
        ui.add_space(2.0);
        let apply_button = egui::Button::new(
            RichText::new(t(Tx::ApplyToAll))
                .strong()
                .color(Color32::WHITE),
        )
        .fill(ACCENT_DARK)
        .stroke(Stroke::new(1.0, ACCENT))
        .corner_radius(8)
        .min_size(egui::vec2(190.0, 34.0));
        let mut apply_clicked = false;
        ui.horizontal_wrapped(|ui| {
            ui.monospace(
                RichText::new(rgb_hex(preview))
                    .strong()
                    .size(15.0)
                    .color(TEXT),
            );
            let brightness_value = light.brightness().to_string();
            let brightness_label = format_tx(
                language,
                Tx::BrightnessValue,
                &[
                    ("label", t(Tx::Brightness)),
                    ("value", &brightness_value),
                    ("percent", t(Tx::UnitPercent)),
                ],
            );
            ui.label(RichText::new(brightness_label).color(TEXT_SECONDARY));
            if !light.enabled {
                ui.label(RichText::new(t(Tx::Off)).strong().color(TEXT_MUTED));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let response = ui.add(apply_button);
                focus_ring(ui, &response);
                if response.clicked() {
                    apply_clicked = true;
                }
            });
        });
        if changed {
            self.lights[index] = light;
            self.last_outcome = None;
            self.status = None;
        }
        if apply_clicked {
            let outcome = self.apply_to_all();
            self.status = Some(Status::Applied(outcome));
        }
        if let Some(outcome) = self.last_outcome {
            ui.add_space(4.0);
            if outcome.skipped_unassigned > 0 {
                ui.label(RichText::new(t(Tx::ApplySkipped)).strong().color(WARN));
            } else {
                ui.label(RichText::new(t(Tx::AppliedToAll)).color(ON));
            }
        }
    }

    fn render_card(&mut self, ui: &mut egui::Ui, index: usize, card_width: f32) {
        let language = self.language;
        let t = |key| text(language, key);
        let selected = index == self.selected;
        let Some(mut light) = self.lights.get(index).cloned() else {
            return;
        };
        let preview = light.preview_rgb();
        let title = monitor_title(light.monitor, language);
        let summary = light.mode_summary(language);
        let mut changed = false;
        let mut clicked = false;
        let inner_width = (card_width - 20.0).max(120.0);
        let frame = egui::Frame::new()
            .fill(if selected { SURFACE_STRONG } else { SURFACE })
            .stroke(Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected { ACCENT } else { BORDER },
            ))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(10));
        ui.vertical(|ui| {
            ui.set_width(card_width);
            frame.show(ui, |ui| {
                ui.set_width(inner_width);
                ui.horizontal(|ui| {
                    let response = ui.selectable_label(
                        selected,
                        RichText::new(title).strong().size(16.0).color(TEXT),
                    );
                    focus_ring(ui, &response);
                    if response.clicked() {
                        clicked = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut enabled = light.enabled;
                        let state = if enabled { t(Tx::On) } else { t(Tx::Off) };
                        let response = ui.toggle_value(&mut enabled, RichText::new(state).strong());
                        focus_ring(ui, &response);
                        if response.changed() {
                            light.enabled = enabled;
                            changed = true;
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(summary).color(TEXT_SECONDARY).size(13.0));
                    if selected {
                        ui.label(
                            RichText::new(t(Tx::Selected))
                                .small()
                                .strong()
                                .color(ACCENT),
                        );
                    }
                });
                ui.add_space(4.0);
                draw_swatch(ui, preview, inner_width, 32.0);
            });
        });
        if changed {
            let enabled = light.enabled;
            self.lights[index] = light;
            self.last_outcome = None;
            self.status = Some(Status::Power { index, enabled });
        }
        if clicked && self.select(index) {
            self.status = None;
        }
    }

    fn render_overview(&mut self, ui: &mut egui::Ui, stacked: bool) {
        let language = self.language;
        let t = |key| text(language, key);
        ui.label(
            RichText::new(t(Tx::Overview))
                .strong()
                .size(13.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(2.0);
        if stacked {
            let width = ui.available_width();
            for index in 0..self.lights.len() {
                self.render_card(ui, index, width);
                if index + 1 < self.lights.len() {
                    ui.add_space(6.0);
                }
            }
        } else {
            let width = ui.available_width();
            let card_width = ((width - 20.0) / 3.0).max(180.0);
            ui.horizontal_wrapped(|ui| {
                for index in 0..self.lights.len() {
                    self.render_card(ui, index, card_width);
                }
            });
        }
    }

    /// Renders the full preview interface into an egui root `Ui`.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.styled {
            apply_theme(&ctx);
            self.styled = true;
        }
        self.handle_keyboard(&ctx);
        let language = self.language;
        let t = |key| text(language, key);
        egui::Panel::top("preview_header")
            .frame(
                egui::Frame::new()
                    .fill(HEADER_BG)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(Tx::AppName))
                            .size(20.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(t(Tx::DemoBadge))
                            .small()
                            .strong()
                            .color(WARN)
                            .background_color(Color32::from_rgb(58, 44, 20)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(choice) = i18n::language_picker(
                            ui,
                            self.language,
                            i18n::LanguagePickerStyle {
                                text: TEXT_SECONDARY,
                                selected_text: Color32::WHITE,
                                surface: SURFACE,
                                accent_bg: ACCENT_DARK,
                                accent: ACCENT,
                                border: BORDER,
                                focus: FOCUS,
                                button_size: egui::vec2(82.0, 30.0),
                            },
                        ) {
                            self.language = choice;
                        }
                    });
                });
                ui.add_space(2.0);
                ui.label(RichText::new(t(Tx::DemoNotice)).color(TEXT_SECONDARY));
            });
        let language = self.language;
        let t = |key| text(language, key);
        egui::Panel::bottom("preview_status")
            .frame(
                egui::Frame::new()
                    .fill(HEADER_BG)
                    .inner_margin(egui::Margin::symmetric(18, 6)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(self.status_text()).strong().color(ACCENT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(t(Tx::ShortcutsHint))
                                .small()
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let available = ui.available_width();
                        if available >= 760.0 {
                            ui.horizontal_top(|ui| {
                                let sidebar = if available >= 860.0 { 280.0 } else { 248.0 };
                                ui.vertical(|ui| {
                                    ui.set_width(sidebar);
                                    self.render_overview(ui, true);
                                });
                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(12.0);
                                ui.vertical(|ui| {
                                    ui.set_width(ui.available_width());
                                    self.render_controls(ui);
                                });
                            });
                        } else {
                            self.render_overview(ui, false);
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            self.render_controls(ui);
                        }
                    });
            });
    }
}

impl eframe::App for PreviewApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

const BG: Color32 = Color32::from_rgb(16, 19, 25);
const HEADER_BG: Color32 = Color32::from_rgb(22, 27, 36);
const SURFACE: Color32 = Color32::from_rgb(31, 38, 50);
const SURFACE_STRONG: Color32 = Color32::from_rgb(42, 52, 69);
const BORDER: Color32 = Color32::from_rgb(62, 76, 98);
const TEXT: Color32 = Color32::from_rgb(238, 242, 248);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(196, 207, 222);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 162, 182);
const ACCENT: Color32 = Color32::from_rgb(94, 196, 255);
const ACCENT_DARK: Color32 = Color32::from_rgb(28, 76, 108);
const FOCUS: Color32 = Color32::from_rgb(255, 209, 102);
const WARN: Color32 = Color32::from_rgb(255, 184, 92);
const ON: Color32 = Color32::from_rgb(110, 231, 183);

fn widget_visuals(
    bg_fill: Color32,
    bg_stroke: Stroke,
    fg_stroke: Color32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill,
        weak_bg_fill: bg_fill,
        bg_stroke,
        corner_radius: 8.into(),
        fg_stroke: Stroke::new(1.0, fg_stroke),
        expansion: 0.0,
    }
}

fn theme_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = HEADER_BG;
    visuals.faint_bg_color = SURFACE;
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 16);
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(TEXT_SECONDARY);
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = Color32::from_rgb(255, 120, 120);
    visuals.hyperlink_color = ACCENT;
    visuals.selection = egui::style::Selection {
        bg_fill: ACCENT_DARK,
        stroke: Stroke::new(1.5, ACCENT),
    };
    visuals.widgets.noninteractive = widget_visuals(SURFACE, Stroke::new(1.0, BORDER), TEXT);
    visuals.widgets.inactive = widget_visuals(SURFACE, Stroke::new(1.0, BORDER), TEXT);
    visuals.widgets.hovered =
        widget_visuals(SURFACE_STRONG, Stroke::new(1.5, ACCENT), Color32::WHITE);
    visuals.widgets.active =
        widget_visuals(SURFACE_STRONG, Stroke::new(2.0, FOCUS), Color32::WHITE);
    visuals.widgets.open = widget_visuals(SURFACE_STRONG, Stroke::new(1.0, ACCENT), TEXT);
    visuals
}

fn apply_theme(ctx: &egui::Context) {
    fonts::install_system_fallback(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = theme_visuals();
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size = egui::vec2(40.0, 32.0);
        style.spacing.slider_width = 180.0;
        style.spacing.combo_width = 170.0;
        for (text_style, size) in [
            (egui::TextStyle::Body, 15.0),
            (egui::TextStyle::Button, 15.0),
            (egui::TextStyle::Heading, 22.0),
            (egui::TextStyle::Small, 12.5),
        ] {
            style
                .text_styles
                .insert(text_style, egui::FontId::proportional(size));
        }
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.floating_allocated_width = 4.0;
        style.spacing.scroll.dormant_handle_opacity = 0.6;
        style.spacing.scroll.dormant_background_opacity = 0.0;
    });
}

fn focus_ring(ui: &egui::Ui, response: &egui::Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            9.0,
            Stroke::new(2.0, FOCUS),
            egui::StrokeKind::Inside,
        );
    }
}

const PRESETS: [([u8; 3], Tx); 6] = [
    ([255, 180, 107], Tx::PresetWarmWhite),
    ([230, 57, 70], Tx::PresetRed),
    ([255, 127, 42], Tx::PresetOrange),
    ([46, 204, 113], Tx::PresetGreen),
    ([58, 134, 255], Tx::PresetBlue),
    ([155, 93, 229], Tx::PresetViolet),
];

fn effect_color(effect: Effect) -> [u8; 3] {
    match effect {
        Effect::RainbowUp => [150, 90, 230],
        Effect::Fire => [255, 120, 30],
        Effect::Chase => [50, 190, 230],
        Effect::PulseFlash => [255, 230, 150],
    }
}

fn scale_rgb(rgb: [u8; 3], percent: u8) -> [u8; 3] {
    let percent = u16::from(percent.min(100));
    let scale = |channel: u8| -> u8 {
        let scaled = (u16::from(channel) * percent + 50) / 100;
        scaled.min(255) as u8
    };
    [scale(rgb[0]), scale(rgb[1]), scale(rgb[2])]
}

fn contrast_text(rgb: [u8; 3]) -> Color32 {
    let [red, green, blue] = rgb.map(|channel| f32::from(channel) / 255.0);
    let luma = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    if luma > 0.5 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn monitor_title(monitor: Option<Monitor>, language: Language) -> String {
    let (index, label) = match monitor {
        Some(Monitor::Left) => ("1", text(language, Tx::MonitorLeft)),
        Some(Monitor::Right) => ("2", text(language, Tx::MonitorRight)),
        None => return text(language, Tx::NoScreen).to_owned(),
    };
    format_tx(
        language,
        Tx::IndexedTitle,
        &[("index", index), ("label", label)],
    )
}

fn effect_name(language: Language, effect: Effect) -> &'static str {
    match effect {
        Effect::RainbowUp => text(language, Tx::EffectRainbowUp),
        Effect::Fire => text(language, Tx::EffectFire),
        Effect::Chase => text(language, Tx::EffectChase),
        Effect::PulseFlash => text(language, Tx::EffectPulseFlash),
    }
}

fn profile_name(language: Language, profile: Profile) -> &'static str {
    match profile {
        Profile::Balanced => text(language, Tx::Balanced),
        Profile::Vivid => text(language, Tx::Vivid),
        Profile::Cinema => text(language, Tx::Cinema),
    }
}

fn draw_swatch(ui: &mut egui::Ui, rgb: [u8; 3], width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.5, BORDER),
        egui::StrokeKind::Inside,
    );
}

/// Launches the native preview window using the glow renderer and accesskit.
///
/// # Errors
///
/// Returns an [`eframe::Error`] when the window or graphics context cannot start.
pub fn run(language: Language) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([720.0, 520.0]),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        text(language, Tx::WindowTitle),
        options,
        Box::new(move |_cc| Ok(Box::new(PreviewApp::new(language)))),
    )
}
