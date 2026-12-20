//! Native preview UI for melk-led-sync (PRD §10.1, §12).
//!
//! This preview is deliberately local-only: it drives no Bluetooth light and
//! captures no screen. It shows two independently controlled monitor lights and
//! one unassigned light, with localized controls and a simulated live preview.

#![forbid(unsafe_code)]

use eframe::egui::{self, Color32, RichText, Stroke};

/// Interface language. Spanish and English are supported (PRD §10.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
}

impl Language {
    /// Picks Spanish for `es` locales and English otherwise.
    pub fn from_locale(locale: &str) -> Self {
        if locale.trim().to_ascii_lowercase().starts_with("es") {
            Self::Spanish
        } else {
            Self::English
        }
    }

    /// Switches between the two supported languages.
    pub fn toggle(self) -> Self {
        match self {
            Self::English => Self::Spanish,
            Self::Spanish => Self::English,
        }
    }
}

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
}

/// Returns the localized text for `key`.
pub fn text(language: Language, key: Tx) -> &'static str {
    use Language::English;
    use Tx::*;
    let (english, spanish) = match key {
        DemoBadge => ("Preview demo", "Demo de vista previa"),
        DemoNotice => (
            "Preview demo — no Bluetooth or screen capture. Changes stay in this window.",
            "Demo de vista previa — sin Bluetooth ni captura de pantalla. Los cambios solo viven en esta ventana.",
        ),
        Overview => ("Monitors", "Pantallas"),
        MonitorLeft => ("Left", "Izquierda"),
        MonitorRight => ("Right", "Derecha"),
        NoScreen => ("No screen", "Sin pantalla"),
        ThisLightShows => ("This light shows", "Esta luz muestra"),
        FixedColor => ("Fixed color", "Color fijo"),
        LightEffects => ("Light effects", "Efectos de la luz"),
        Ambilight => ("Ambilight", "Ambilight"),
        On => ("On", "Encendida"),
        Off => ("Off", "Apagada"),
        Power => ("Power", "Encendido"),
        Selected => ("Editing", "Editando"),
        Brightness => ("Brightness", "Brillo"),
        Color => ("Color", "Color"),
        PresetWarmWhite => ("Warm white", "Blanco cálido"),
        PresetRed => ("Red", "Rojo"),
        PresetOrange => ("Orange", "Naranja"),
        PresetGreen => ("Green", "Verde"),
        PresetBlue => ("Blue", "Azul"),
        PresetViolet => ("Violet", "Violeta"),
        Effect => ("Effect", "Efecto"),
        Speed => ("Speed", "Velocidad"),
        Profile => ("Profile", "Perfil"),
        Saturation => ("Saturation", "Saturación"),
        Smoothing => ("Smoothing", "Suavizado"),
        Balanced => ("Balanced", "Equilibrado"),
        Vivid => ("Vivid", "Vívido"),
        Cinema => ("Cinema", "Cine"),
        EffectRainbowUp => ("Rainbow up", "Arcoíris ascendente"),
        EffectFire => ("Fire", "Fuego"),
        EffectChase => ("Chase", "Persecución"),
        EffectPulseFlash => ("Pulse flash", "Pulso destellante"),
        FlashWarning => (
            "This effect may flash. No light is driven in this preview.",
            "Este efecto puede destellar. Ninguna luz se controla en esta vista previa.",
        ),
        SimulatedPreview => ("Simulated preview", "Vista previa simulada"),
        NoCaptureNote => (
            "No screen capture is running; ambient color is illustrative.",
            "No hay captura de pantalla activa; el color ambiental es ilustrativo.",
        ),
        ApplyToAll => ("Apply to all", "Aplicar a todas"),
        AppliedToAll => (
            "Applied to all eligible lights.",
            "Aplicado a todas las luces compatibles.",
        ),
        ApplySkipped => (
            "Skipped lights without a screen (Ambilight needs a screen).",
            "Se omitieron las luces sin pantalla (Ambilight necesita una pantalla).",
        ),
    };
    if language == English {
        english
    } else {
        spanish
    }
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
            Some(Monitor::Left) => [200.0, 80.0, 30.0],
            Some(Monitor::Right) => [30.0, 120.0, 200.0],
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
            Mode::Fixed => format!(
                "{}: {}",
                text(language, Tx::FixedColor),
                rgb_hex(self.fixed.color)
            ),
            Mode::Effect => format!(
                "{}: {}",
                text(language, Tx::Effect),
                effect_name(language, self.effect.effect)
            ),
            Mode::Ambilight => format!(
                "{} · {}",
                text(language, Tx::Ambilight),
                profile_name(language, self.ambilight.profile)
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

/// Preview application state and UI (PRD §10.1, §12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewApp {
    language: Language,
    lights: Vec<LightState>,
    selected: usize,
    last_outcome: Option<ApplyOutcome>,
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
                        color: [255, 180, 107],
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

    fn render_controls(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let t = |key| text(language, key);
        let index = self.selected;
        let mut light = self.lights[index].clone();
        let mut changed = false;
        let title = monitor_title(light.monitor, language);
        ui.heading(format!("{title} · {}", light.mode_summary(language)));
        ui.label(RichText::new(t(Tx::ThisLightShows)).strong());
        ui.horizontal_wrapped(|ui| {
            for mode in [Mode::Fixed, Mode::Effect, Mode::Ambilight] {
                let label = match mode {
                    Mode::Fixed => t(Tx::FixedColor),
                    Mode::Effect => t(Tx::LightEffects),
                    Mode::Ambilight => t(Tx::Ambilight),
                };
                let enabled = mode != Mode::Ambilight || light.monitor.is_some();
                let response = ui
                    .add_enabled_ui(enabled, |ui| ui.radio_value(&mut light.mode, mode, label))
                    .inner;
                changed |= response.changed();
            }
        });
        ui.add_space(6.0);
        match light.mode {
            Mode::Fixed => {
                ui.horizontal(|ui| {
                    let label = ui.label(t(Tx::Color));
                    changed |= ui
                        .color_edit_button_srgb(&mut light.fixed.color)
                        .labelled_by(label.id)
                        .changed();
                    ui.monospace(rgb_hex(light.fixed.color));
                });
                ui.horizontal_wrapped(|ui| {
                    for (color, key) in PRESETS {
                        let fill = Color32::from_rgb(color[0], color[1], color[2]);
                        let foreground = contrast_text(color);
                        if ui
                            .add(
                                egui::Button::new(RichText::new(t(key)).color(foreground))
                                    .fill(fill)
                                    .min_size(egui::vec2(88.0, 30.0)),
                            )
                            .clicked()
                        {
                            light.fixed.color = color;
                            changed = true;
                        }
                    }
                });
            }
            Mode::Effect => {
                egui::ComboBox::from_label(t(Tx::Effect))
                    .selected_text(effect_name(language, light.effect.effect))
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
                changed |= ui
                    .add(egui::Slider::new(&mut light.effect.speed, 0..=100).text(t(Tx::Speed)))
                    .changed();
                if light.effect.effect.may_flash() {
                    ui.colored_label(ui.visuals().warn_fg_color, t(Tx::FlashWarning));
                }
            }
            Mode::Ambilight => {
                egui::ComboBox::from_label(t(Tx::Profile))
                    .selected_text(profile_name(language, light.ambilight.profile))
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
                changed |= ui
                    .add(
                        egui::Slider::new(&mut light.ambilight.saturation, 0..=200)
                            .text(t(Tx::Saturation)),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut light.ambilight.smoothing_ms, 0..=3000)
                            .step_by(50.0)
                            .suffix(" ms")
                            .text(t(Tx::Smoothing)),
                    )
                    .changed();
                ui.label(t(Tx::NoCaptureNote));
            }
        }
        ui.add_space(6.0);
        changed |= ui
            .add(egui::Slider::new(light.brightness_mut(), 0..=100).text(t(Tx::Brightness)))
            .changed();
        ui.add_space(8.0);
        let preview = light.preview_rgb();
        ui.horizontal(|ui| {
            draw_swatch(ui, preview, 160.0, 64.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(t(Tx::SimulatedPreview)).strong());
                ui.monospace(rgb_hex(preview));
                ui.label(format!("{}: {}%", t(Tx::Brightness), light.brightness()));
                if !light.enabled {
                    ui.label(t(Tx::Off));
                }
            });
        });
        ui.add_space(8.0);
        let apply_clicked = ui
            .add(
                egui::Button::new(RichText::new(t(Tx::ApplyToAll)).strong())
                    .min_size(egui::vec2(160.0, 34.0)),
            )
            .clicked();
        if changed {
            self.lights[index] = light;
            self.last_outcome = None;
        }
        if apply_clicked {
            let _outcome = self.apply_to_all();
        }
        if let Some(outcome) = self.last_outcome {
            if outcome.skipped_unassigned > 0 {
                ui.colored_label(ui.visuals().warn_fg_color, t(Tx::ApplySkipped));
            } else {
                ui.label(t(Tx::AppliedToAll));
            }
        }
    }

    /// Renders the full preview interface into an egui root `Ui`.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        let language = self.language;
        let t = |key| text(language, key);
        egui::Panel::top("preview_header").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("melk-led-sync");
                let badge = RichText::new(t(Tx::DemoBadge))
                    .strong()
                    .color(ui.visuals().strong_text_color())
                    .background_color(ui.visuals().warn_fg_color.gamma_multiply(0.25));
                ui.label(badge);
            });
            ui.label(RichText::new(t(Tx::DemoNotice)).strong());
            ui.horizontal(|ui| {
                let mut language = self.language;
                ui.selectable_value(&mut language, Language::English, "English");
                ui.selectable_value(&mut language, Language::Spanish, "Español");
                if language != self.language {
                    self.language = language;
                }
            });
            ui.separator();
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.heading(t(Tx::Overview));
                    let mut clicked_select = None;
                    ui.horizontal_wrapped(|ui| {
                        for i in 0..self.lights.len() {
                            let selected = i == self.selected;
                            let light = &mut self.lights[i];
                            let title = monitor_title(light.monitor, language);
                            let summary = light.mode_summary(language);
                            let preview = light.preview_rgb();
                            let stroke = if selected {
                                Stroke::new(2.0, ui.visuals().selection.stroke.color)
                            } else {
                                ui.visuals().widgets.noninteractive.bg_stroke
                            };
                            let frame = egui::Frame::new()
                                .fill(ui.visuals().faint_bg_color)
                                .stroke(stroke)
                                .corner_radius(10)
                                .inner_margin(12);
                            ui.vertical(|ui| {
                                ui.set_width(264.0);
                                frame.show(ui, |ui| {
                                    ui.set_width(240.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(
                                                selected,
                                                RichText::new(title).strong(),
                                            )
                                            .clicked()
                                        {
                                            clicked_select = Some(i);
                                        }
                                        if selected {
                                            ui.label(RichText::new(t(Tx::Selected)).small());
                                        }
                                    });
                                    ui.label(summary);
                                    ui.horizontal(|ui| {
                                        let label = ui.label(t(Tx::Power));
                                        let mut enabled = light.enabled;
                                        let state = if enabled { t(Tx::On) } else { t(Tx::Off) };
                                        if ui
                                            .toggle_value(&mut enabled, state)
                                            .labelled_by(label.id)
                                            .changed()
                                        {
                                            light.enabled = enabled;
                                        }
                                    });
                                    draw_swatch(ui, preview, 240.0, 46.0);
                                    ui.label(format!(
                                        "{} · {}",
                                        t(Tx::SimulatedPreview),
                                        rgb_hex(preview)
                                    ));
                                });
                            });
                        }
                    });
                    if let Some(index) = clicked_select {
                        let _ = self.select(index);
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    self.render_controls(ui);
                });
        });
    }
}

impl eframe::App for PreviewApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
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
    match monitor {
        Some(Monitor::Left) => format!("1 · {}", text(language, Tx::MonitorLeft)),
        Some(Monitor::Right) => format!("2 · {}", text(language, Tx::MonitorRight)),
        None => text(language, Tx::NoScreen).to_owned(),
    }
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
    let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, border),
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
        "melk-led-sync — Preview demo",
        options,
        Box::new(move |_cc| Ok(Box::new(PreviewApp::new(language)))),
    )
}
