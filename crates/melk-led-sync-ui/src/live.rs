//! Live manual-control window for melk-led-sync (PRD §10, task T3).
//!
//! The window talks to the engine exclusively through the private local IPC
//! channel. Every explicit operation opens a fresh [`Client::connect_with`]
//! connection with a timeout of at least [`CLIENT_TIMEOUT`]; if the engine is
//! absent, the client starts `current_exe --background` once. Writes are never
//! retried. A worker thread performs all IPC so the GUI never blocks.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Color32, Layout, RichText, Stroke};
use melk_led_sync_ipc::{
    Client, ErrorCode, IpcError, LightInfo, LightState, Mode, Request, Response, START_TIMEOUT,
    State, Target, default_runtime_root,
};

use crate::{Language, i18n};

/// Client I/O timeout for every explicit operation; covers 5 s scans and 20 s
/// BLE apply sequences.
pub const CLIENT_TIMEOUT: Duration = Duration::from_secs(25);

const MAX_EFFECT_ID: u8 = 220;
const MAX_PERCENT: u8 = 100;

/// Localized interface strings for the live control window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveTx {
    NoLightsFound,
    CheckPower,
    SearchAgain,
    NoSupportedLights,
    ScannedLights,
    PressScan,
    Scan,
    Scanning,
    LoadingState,
    StateLoaded,
    ThisLightShows,
    FixedColor,
    LightEffects,
    Brightness,
    Speed,
    EffectNumber,
    Color,
    Hex,
    ApplyColor,
    ApplyBrightness,
    ApplyEffect,
    EffectWarning,
    EffectConfirmQuestion,
    ConfirmEffect,
    Cancel,
    Cancelled,
    SelectLightFirst,
    Select,
    Selected,
    Supported,
    Untested,
    MultipleMatches,
    Name,
    Address,
    Signal,
    Power,
    PowerOn,
    PowerOff,
    On,
    Off,
    Connected,
    Reconnecting,
    NotLinked,
    NoModeYet,
    ChooseModeFirst,
    SavedForPowerOn,
    SentToLight,
    EngineAccepted,
    EngineAcceptedUnconfirmed,
    LightIsOff,
    LightIsOn,
    EngineMarkedOnUnconfirmed,
    NoConfirmation,
    CommandNotSent,
    InvalidColor,
    InvalidEffect,
    SelectionChanged,
    KeyboardHint,
    ScopeNote,
    PresetWarmWhite,
    PresetWhite,
    PresetRed,
    PresetOrange,
    PresetYellow,
    PresetGreen,
    PresetCyan,
    PresetBlue,
    PresetViolet,
    PresetPink,
    PresetMagenta,
    PresetIce,
    ErrorMissingRuntimeDir,
    ErrorInsecureRuntimeDir,
    ErrorStartFailed,
    ErrorStartTimeout,
    ErrorTimeout,
    ErrorConnection,
    ErrorVersionMismatch,
    ErrorMessageTooLarge,
    ErrorMalformed,
    ErrorUnexpectedResponse,
    ErrorNotFound,
    ErrorInvalidArgument,
    ErrorConflict,
    ErrorBluetoothUnavailable,
    ErrorConfirmationRequired,
    ErrorWorkerStopped,
    AppName,
    Ambilight,
    IndexedTitle,
    UnitPercent,
    UnitDbm,
    SignalUnknown,
    MiddleDot,
    ScanDone,
    ScanError,
    ActionRejected,
    ActionUncertain,
    ActionNotSent,
    NoLightsMessage,
    NoSupportedMessage,
    SelectionIdentity,
    StatusPair,
    FieldValue,
    SignalValue,
    SelectionHeader,
    PowerButton,
    LabelColon,
    ConfirmDetails,
    ModeFixed,
    ModeEffect,
    ModeAmbilight,
}

impl LiveTx {
    /// Every live-window translation key.
    pub const ALL: &'static [Self] = &[
        Self::NoLightsFound,
        Self::CheckPower,
        Self::SearchAgain,
        Self::NoSupportedLights,
        Self::ScannedLights,
        Self::PressScan,
        Self::Scan,
        Self::Scanning,
        Self::LoadingState,
        Self::StateLoaded,
        Self::ThisLightShows,
        Self::FixedColor,
        Self::LightEffects,
        Self::Brightness,
        Self::Speed,
        Self::EffectNumber,
        Self::Color,
        Self::Hex,
        Self::ApplyColor,
        Self::ApplyBrightness,
        Self::ApplyEffect,
        Self::EffectWarning,
        Self::EffectConfirmQuestion,
        Self::ConfirmEffect,
        Self::Cancel,
        Self::Cancelled,
        Self::SelectLightFirst,
        Self::Select,
        Self::Selected,
        Self::Supported,
        Self::Untested,
        Self::MultipleMatches,
        Self::Name,
        Self::Address,
        Self::Signal,
        Self::Power,
        Self::PowerOn,
        Self::PowerOff,
        Self::On,
        Self::Off,
        Self::Connected,
        Self::Reconnecting,
        Self::NotLinked,
        Self::NoModeYet,
        Self::ChooseModeFirst,
        Self::SavedForPowerOn,
        Self::SentToLight,
        Self::EngineAccepted,
        Self::EngineAcceptedUnconfirmed,
        Self::LightIsOff,
        Self::LightIsOn,
        Self::EngineMarkedOnUnconfirmed,
        Self::NoConfirmation,
        Self::CommandNotSent,
        Self::InvalidColor,
        Self::InvalidEffect,
        Self::SelectionChanged,
        Self::KeyboardHint,
        Self::ScopeNote,
        Self::PresetWarmWhite,
        Self::PresetWhite,
        Self::PresetRed,
        Self::PresetOrange,
        Self::PresetYellow,
        Self::PresetGreen,
        Self::PresetCyan,
        Self::PresetBlue,
        Self::PresetViolet,
        Self::PresetPink,
        Self::PresetMagenta,
        Self::PresetIce,
        Self::ErrorMissingRuntimeDir,
        Self::ErrorInsecureRuntimeDir,
        Self::ErrorStartFailed,
        Self::ErrorStartTimeout,
        Self::ErrorTimeout,
        Self::ErrorConnection,
        Self::ErrorVersionMismatch,
        Self::ErrorMessageTooLarge,
        Self::ErrorMalformed,
        Self::ErrorUnexpectedResponse,
        Self::ErrorNotFound,
        Self::ErrorInvalidArgument,
        Self::ErrorConflict,
        Self::ErrorBluetoothUnavailable,
        Self::ErrorConfirmationRequired,
        Self::ErrorWorkerStopped,
        Self::AppName,
        Self::Ambilight,
        Self::IndexedTitle,
        Self::UnitPercent,
        Self::UnitDbm,
        Self::SignalUnknown,
        Self::MiddleDot,
        Self::ScanDone,
        Self::ScanError,
        Self::ActionRejected,
        Self::ActionUncertain,
        Self::ActionNotSent,
        Self::NoLightsMessage,
        Self::NoSupportedMessage,
        Self::SelectionIdentity,
        Self::StatusPair,
        Self::FieldValue,
        Self::SignalValue,
        Self::SelectionHeader,
        Self::PowerButton,
        Self::LabelColon,
        Self::ConfirmDetails,
        Self::ModeFixed,
        Self::ModeEffect,
        Self::ModeAmbilight,
    ];

    /// Stable catalog key for this interface string.
    pub(crate) const fn key(self) -> &'static str {
        use LiveTx::*;
        match self {
            NoLightsFound => "live.no_lights_found",
            CheckPower => "live.check_power",
            SearchAgain => "live.search_again",
            NoSupportedLights => "live.no_supported_lights",
            ScannedLights => "live.scanned_lights",
            PressScan => "live.press_scan",
            Scan => "live.scan",
            Scanning => "live.scanning",
            LoadingState => "live.loading_state",
            StateLoaded => "live.state_loaded",
            ThisLightShows => "common.this_light_shows",
            FixedColor => "common.fixed_color",
            LightEffects => "common.light_effects",
            Brightness => "common.brightness",
            Speed => "common.speed",
            EffectNumber => "live.effect_number",
            Color => "common.color",
            Hex => "live.hex",
            ApplyColor => "live.apply_color",
            ApplyBrightness => "live.apply_brightness",
            ApplyEffect => "live.apply_effect",
            EffectWarning => "live.effect_warning",
            EffectConfirmQuestion => "live.effect_confirm_question",
            ConfirmEffect => "live.confirm_effect",
            Cancel => "live.cancel",
            Cancelled => "live.cancelled",
            SelectLightFirst => "live.select_light_first",
            Select => "live.select",
            Selected => "live.selected",
            Supported => "live.supported",
            Untested => "live.untested",
            MultipleMatches => "live.multiple_matches",
            Name => "live.name",
            Address => "live.address",
            Signal => "live.signal",
            Power => "common.power",
            PowerOn => "live.power_on",
            PowerOff => "live.power_off",
            On => "common.on",
            Off => "common.off",
            Connected => "live.connected",
            Reconnecting => "live.reconnecting",
            NotLinked => "live.not_linked",
            NoModeYet => "live.no_mode_yet",
            ChooseModeFirst => "live.choose_mode_first",
            SavedForPowerOn => "live.saved_for_power_on",
            SentToLight => "live.sent_to_light",
            EngineAccepted => "live.engine_accepted",
            EngineAcceptedUnconfirmed => "live.engine_accepted_unconfirmed",
            LightIsOff => "live.light_is_off",
            LightIsOn => "live.light_is_on",
            EngineMarkedOnUnconfirmed => "live.engine_marked_on_unconfirmed",
            NoConfirmation => "live.no_confirmation",
            CommandNotSent => "live.command_not_sent",
            InvalidColor => "live.invalid_color",
            InvalidEffect => "live.invalid_effect",
            SelectionChanged => "live.selection_changed",
            KeyboardHint => "live.keyboard_hint",
            ScopeNote => "live.scope_note",
            PresetWarmWhite => "common.preset_warm_white",
            PresetWhite => "common.preset_white",
            PresetRed => "common.preset_red",
            PresetOrange => "common.preset_orange",
            PresetYellow => "common.preset_yellow",
            PresetGreen => "common.preset_green",
            PresetCyan => "common.preset_cyan",
            PresetBlue => "common.preset_blue",
            PresetViolet => "common.preset_violet",
            PresetPink => "common.preset_pink",
            PresetMagenta => "common.preset_magenta",
            PresetIce => "common.preset_ice",
            ErrorMissingRuntimeDir => "live.error_missing_runtime_dir",
            ErrorInsecureRuntimeDir => "live.error_insecure_runtime_dir",
            ErrorStartFailed => "live.error_start_failed",
            ErrorStartTimeout => "live.error_start_timeout",
            ErrorTimeout => "live.error_timeout",
            ErrorConnection => "live.error_connection",
            ErrorVersionMismatch => "live.error_version_mismatch",
            ErrorMessageTooLarge => "live.error_message_too_large",
            ErrorMalformed => "live.error_malformed",
            ErrorUnexpectedResponse => "live.error_unexpected_response",
            ErrorNotFound => "live.error_not_found",
            ErrorInvalidArgument => "live.error_invalid_argument",
            ErrorConflict => "live.error_conflict",
            ErrorBluetoothUnavailable => "live.error_bluetooth_unavailable",
            ErrorConfirmationRequired => "live.error_confirmation_required",
            ErrorWorkerStopped => "live.error_worker_stopped",
            AppName => "app.name",
            Ambilight => "live.ambilight",
            IndexedTitle => "common.indexed_title",
            UnitPercent => "common.unit_percent",
            UnitDbm => "live.unit_dbm",
            SignalUnknown => "live.signal_unknown",
            MiddleDot => "common.middle_dot",
            ScanDone => "live.scan_done",
            ScanError => "live.scan_error",
            ActionRejected => "live.action_rejected",
            ActionUncertain => "live.action_uncertain",
            ActionNotSent => "live.action_not_sent",
            NoLightsMessage => "live.no_lights_message",
            NoSupportedMessage => "live.no_supported_message",
            SelectionIdentity => "live.selection_identity",
            StatusPair => "live.status_pair",
            FieldValue => "live.field_value",
            SignalValue => "live.signal_value",
            SelectionHeader => "live.selection_header",
            PowerButton => "live.power_button",
            LabelColon => "live.label_colon",
            ConfirmDetails => "live.confirm_details",
            ModeFixed => "live.mode_fixed",
            ModeEffect => "live.mode_effect",
            ModeAmbilight => "live.mode_ambilight",
        }
    }
}

fn live_format(language: Language, key: LiveTx, args: &[(&str, &str)]) -> String {
    i18n::format(language, key.key(), args)
}

/// Returns the localized text for `key`.
pub fn live_text(language: Language, key: LiveTx) -> &'static str {
    i18n::translate(language, key.key())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveError {
    MissingRuntimeDir,
    StartFailed,
    StartTimeout,
    Timeout,
    Connection,
    VersionMismatch,
    InsecureRuntimeDir,
    MessageTooLarge,
    Malformed,
    UnexpectedResponse,
    NotFound,
    InvalidArgument,
    Conflict,
    BluetoothUnavailable,
    ConfirmationRequired,
    WorkerStopped,
}

impl LiveError {
    fn from_connect(error: IpcError) -> Self {
        match error {
            IpcError::MissingRuntimeDir => Self::MissingRuntimeDir,
            IpcError::InsecureRuntimeDir => Self::InsecureRuntimeDir,
            IpcError::StartFailed(_) => Self::StartFailed,
            IpcError::StartTimeout => Self::StartTimeout,
            IpcError::Timeout => Self::Timeout,
            IpcError::VersionMismatch => Self::VersionMismatch,
            IpcError::MessageTooLarge => Self::MessageTooLarge,
            IpcError::Malformed => Self::Malformed,
            IpcError::UnexpectedResponse => Self::UnexpectedResponse,
            IpcError::AlreadyRunning | IpcError::Io(_) => Self::Connection,
        }
    }

    fn from_read(error: IpcError) -> Self {
        Self::from_connect(error)
    }

    fn from_code(code: ErrorCode) -> Self {
        match code {
            ErrorCode::NotFound => Self::NotFound,
            ErrorCode::InvalidArgument => Self::InvalidArgument,
            ErrorCode::Conflict => Self::Conflict,
            ErrorCode::BluetoothUnavailable => Self::BluetoothUnavailable,
            ErrorCode::ConfirmationRequired => Self::ConfirmationRequired,
            ErrorCode::VersionMismatch => Self::VersionMismatch,
        }
    }
}

fn error_key(error: LiveError) -> LiveTx {
    match error {
        LiveError::MissingRuntimeDir => LiveTx::ErrorMissingRuntimeDir,
        LiveError::StartFailed => LiveTx::ErrorStartFailed,
        LiveError::StartTimeout => LiveTx::ErrorStartTimeout,
        LiveError::Timeout => LiveTx::ErrorTimeout,
        LiveError::Connection => LiveTx::ErrorConnection,
        LiveError::VersionMismatch => LiveTx::ErrorVersionMismatch,
        LiveError::InsecureRuntimeDir => LiveTx::ErrorInsecureRuntimeDir,
        LiveError::MessageTooLarge => LiveTx::ErrorMessageTooLarge,
        LiveError::Malformed => LiveTx::ErrorMalformed,
        LiveError::UnexpectedResponse => LiveTx::ErrorUnexpectedResponse,
        LiveError::NotFound => LiveTx::ErrorNotFound,
        LiveError::InvalidArgument => LiveTx::ErrorInvalidArgument,
        LiveError::Conflict => LiveTx::ErrorConflict,
        LiveError::BluetoothUnavailable => LiveTx::ErrorBluetoothUnavailable,
        LiveError::ConfirmationRequired => LiveTx::ErrorConfirmationRequired,
        LiveError::WorkerStopped => LiveTx::ErrorWorkerStopped,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveLight {
    pub name: String,
    pub address: String,
    pub rssi: Option<i8>,
    pub tested: bool,
    pub selectable: bool,
    pub state: Option<LightState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEffect {
    pub address: String,
    pub effect: u8,
    pub speed: u8,
    pub brightness: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandKind {
    LoadState,
    Scan,
    Power,
    Color,
    Brightness,
    Effect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    Power,
    Color,
    Brightness,
    Effect,
}

impl ActionKind {
    fn label(self) -> LiveTx {
        match self {
            Self::Power => LiveTx::Power,
            Self::Color => LiveTx::FixedColor,
            Self::Brightness => LiveTx::Brightness,
            Self::Effect => LiveTx::LightEffects,
        }
    }
}

enum Command {
    GetState,
    Scan,
    Power {
        address: String,
        on: bool,
        fallback_color: String,
        fallback_brightness: u8,
    },
    SetColor {
        address: String,
        color: String,
    },
    SetBrightness {
        address: String,
        brightness: u8,
    },
    SetEffect {
        address: String,
        effect: u8,
        speed: u8,
        brightness: u8,
    },
}

enum WriteFailure {
    Rejected(LiveError),
    Uncertain(LiveError),
    NotSent(LiveError),
}

enum ActionOutcome {
    Accepted {
        state: Option<State>,
    },
    Rejected {
        error: LiveError,
        state: Option<State>,
    },
    Uncertain {
        error: LiveError,
    },
    NotSent {
        error: LiveError,
    },
}

enum LiveEvent {
    State {
        result: Result<State, LiveError>,
    },
    Scan {
        lights: Result<Vec<LightInfo>, LiveError>,
        state: Option<State>,
    },
    Action {
        kind: ActionKind,
        address: String,
        outcome: ActionOutcome,
    },
}

fn start_background_engine(root: &Path) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let mut child = ProcessCommand::new(executable)
        .arg("--background")
        .env("XDG_RUNTIME_DIR", root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

struct Worker {
    root: Result<PathBuf, LiveError>,
}

impl Worker {
    fn connect(&self) -> Result<Client, LiveError> {
        let root = match &self.root {
            Ok(root) => root,
            Err(error) => return Err(*error),
        };
        let start_root = root.clone();
        Client::connect_with(root, CLIENT_TIMEOUT, START_TIMEOUT, move || {
            start_background_engine(&start_root)
        })
        .map_err(LiveError::from_connect)
    }

    fn handle(&self, command: Command) -> LiveEvent {
        match command {
            Command::GetState => LiveEvent::State {
                result: self.get_state(),
            },
            Command::Scan => self.scan(),
            Command::Power {
                address,
                on,
                fallback_color,
                fallback_brightness,
            } => {
                let kind = ActionKind::Power;
                let outcome = match self.connect() {
                    Ok(mut client) => run_power(
                        &mut client,
                        &address,
                        on,
                        &fallback_color,
                        fallback_brightness,
                    ),
                    Err(error) => ActionOutcome::NotSent { error },
                };
                LiveEvent::Action {
                    kind,
                    address,
                    outcome,
                }
            }
            Command::SetColor { address, color } => {
                let request = Request::SetColor(Target::Light(address.clone()), color);
                self.simple_action(ActionKind::Color, address, request)
            }
            Command::SetBrightness {
                address,
                brightness,
            } => {
                let request = Request::SetBrightness(Target::Light(address.clone()), brightness);
                self.simple_action(ActionKind::Brightness, address, request)
            }
            Command::SetEffect {
                address,
                effect,
                speed,
                brightness,
            } => {
                let request = Request::SetEffect(
                    Target::Light(address.clone()),
                    effect,
                    speed,
                    brightness,
                    true,
                );
                self.simple_action(ActionKind::Effect, address, request)
            }
        }
    }

    fn get_state(&self) -> Result<State, LiveError> {
        let mut client = self.connect()?;
        request_state(&mut client)
    }

    fn scan(&self) -> LiveEvent {
        let mut client = match self.connect() {
            Ok(client) => client,
            Err(error) => {
                return LiveEvent::Scan {
                    lights: Err(error),
                    state: None,
                };
            }
        };
        match client.request(&Request::Scan) {
            Ok(Response::Lights(lights)) => {
                let state = request_state(&mut client).ok();
                LiveEvent::Scan {
                    lights: Ok(lights),
                    state,
                }
            }
            Ok(Response::Error(code)) => LiveEvent::Scan {
                lights: Err(LiveError::from_code(code)),
                state: None,
            },
            Ok(_) => LiveEvent::Scan {
                lights: Err(LiveError::UnexpectedResponse),
                state: None,
            },
            Err(error) => LiveEvent::Scan {
                lights: Err(LiveError::from_read(error)),
                state: None,
            },
        }
    }

    fn simple_action(&self, kind: ActionKind, address: String, request: Request) -> LiveEvent {
        let outcome = match self.connect() {
            Ok(mut client) => match request_write(&mut client, &request) {
                Ok(()) => ActionOutcome::Accepted {
                    state: request_state(&mut client).ok(),
                },
                Err(WriteFailure::Rejected(error)) => ActionOutcome::Rejected {
                    error,
                    state: request_state(&mut client).ok(),
                },
                Err(WriteFailure::Uncertain(error)) => ActionOutcome::Uncertain { error },
                Err(WriteFailure::NotSent(error)) => ActionOutcome::NotSent { error },
            },
            Err(error) => ActionOutcome::NotSent { error },
        };
        LiveEvent::Action {
            kind,
            address,
            outcome,
        }
    }
}

fn request_state(client: &mut Client) -> Result<State, LiveError> {
    match client.request(&Request::GetState) {
        Ok(Response::State(state)) => Ok(state),
        Ok(Response::Error(code)) => Err(LiveError::from_code(code)),
        Ok(_) => Err(LiveError::UnexpectedResponse),
        Err(error) => Err(LiveError::from_read(error)),
    }
}

fn request_write(client: &mut Client, request: &Request) -> Result<(), WriteFailure> {
    match client.request(request) {
        Ok(Response::Accepted) => Ok(()),
        Ok(Response::Error(code)) => Err(WriteFailure::Rejected(LiveError::from_code(code))),
        Ok(_) => Err(WriteFailure::Uncertain(LiveError::UnexpectedResponse)),
        Err(error) => Err(classify_write_error(error)),
    }
}

fn classify_write_error(error: IpcError) -> WriteFailure {
    match error {
        IpcError::MissingRuntimeDir => WriteFailure::NotSent(LiveError::MissingRuntimeDir),
        IpcError::InsecureRuntimeDir => WriteFailure::NotSent(LiveError::InsecureRuntimeDir),
        IpcError::VersionMismatch => WriteFailure::NotSent(LiveError::VersionMismatch),
        IpcError::MessageTooLarge => WriteFailure::NotSent(LiveError::MessageTooLarge),
        IpcError::Timeout => WriteFailure::Uncertain(LiveError::Timeout),
        IpcError::Malformed => WriteFailure::Uncertain(LiveError::Malformed),
        IpcError::UnexpectedResponse => WriteFailure::Uncertain(LiveError::UnexpectedResponse),
        IpcError::StartTimeout => WriteFailure::NotSent(LiveError::StartTimeout),
        IpcError::StartFailed(_) | IpcError::AlreadyRunning | IpcError::Io(_) => {
            WriteFailure::Uncertain(LiveError::Connection)
        }
    }
}

fn run_power(
    client: &mut Client,
    address: &str,
    on: bool,
    fallback_color: &str,
    fallback_brightness: u8,
) -> ActionOutcome {
    let state = match request_state(client) {
        Ok(state) => state,
        Err(error) => return ActionOutcome::NotSent { error },
    };
    let link = state
        .lights
        .iter()
        .find(|light| light.address == address)
        .cloned();
    match power_sequence(
        client,
        address,
        &link,
        on,
        fallback_color,
        fallback_brightness,
    ) {
        Ok(()) => ActionOutcome::Accepted {
            state: request_state(client).ok(),
        },
        Err(WriteFailure::Rejected(error)) => ActionOutcome::Rejected {
            error,
            state: request_state(client).ok(),
        },
        Err(WriteFailure::Uncertain(error)) => ActionOutcome::Uncertain { error },
        Err(WriteFailure::NotSent(error)) => ActionOutcome::NotSent { error },
    }
}

fn power_sequence(
    client: &mut Client,
    address: &str,
    link: &Option<LightState>,
    on: bool,
    fallback_color: &str,
    fallback_brightness: u8,
) -> Result<(), WriteFailure> {
    let target = Target::Light(address.to_owned());
    if !on {
        if link.as_ref().is_some_and(|link| !link.enabled) {
            return Ok(());
        }
        return request_write(client, &Request::SetEnabled(target, false));
    }
    match link {
        Some(link) if link.mode.is_some() => {
            if link.enabled {
                Ok(())
            } else {
                request_write(client, &Request::SetEnabled(target, true))
            }
        }
        Some(link) => {
            // Off (or uncertain) without a remembered mode: store the visible
            // fixed color first so the final enable turns it on at the shown
            // brightness instead of a full-brightness flash.
            request_write(
                client,
                &Request::SetColor(target.clone(), fallback_color.to_owned()),
            )?;
            if fallback_brightness != MAX_PERCENT {
                request_write(
                    client,
                    &Request::SetBrightness(target.clone(), fallback_brightness),
                )?;
            }
            if !link.enabled {
                request_write(client, &Request::SetEnabled(target, true))?;
            }
            Ok(())
        }
        None => {
            request_write(
                client,
                &Request::SetColor(target.clone(), fallback_color.to_owned()),
            )?;
            if fallback_brightness != MAX_PERCENT {
                request_write(client, &Request::SetBrightness(target, fallback_brightness))?;
            }
            Ok(())
        }
    }
}

fn worker_loop(
    root: Result<PathBuf, LiveError>,
    commands: Receiver<Command>,
    events: Sender<LiveEvent>,
) {
    let worker = Worker { root };
    while let Ok(command) = commands.recv() {
        if events.send(worker.handle(command)).is_err() {
            break;
        }
    }
}

#[derive(Debug, Clone)]
struct FormState {
    fixed_color: [u8; 3],
    color_hex: String,
    color_hex_valid: bool,
    brightness: u8,
    effect: u8,
    effect_speed: u8,
    effect_brightness: u8,
}

impl Default for FormState {
    fn default() -> Self {
        Self {
            fixed_color: [255, 255, 255],
            color_hex: "#ffffff".into(),
            color_hex_valid: true,
            brightness: MAX_PERCENT,
            effect: 1,
            effect_speed: 50,
            effect_brightness: MAX_PERCENT,
        }
    }
}

#[derive(Debug, Clone)]
enum Feedback {
    Loading,
    Scanning,
    StateLoaded,
    ScanDone {
        total: usize,
        supported: usize,
    },
    NoLights,
    NoSupported,
    ScanError(LiveError),
    StateError(LiveError),
    Local(LiveTx),
    Action {
        kind: ActionKind,
        address: String,
        result: ActionResultFeedback,
    },
}

#[derive(Debug, Clone, Copy)]
enum ActionResultFeedback {
    Accepted,
    Rejected(LiveError),
    Uncertain(LiveError),
    NotSent(LiveError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Info,
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy)]
struct Palette {
    dark: bool,
    bg: Color32,
    panel: Color32,
    surface: Color32,
    surface_strong: Color32,
    selected: Color32,
    border: Color32,
    text: Color32,
    secondary: Color32,
    muted: Color32,
    accent: Color32,
    accent_bg: Color32,
    on_accent: Color32,
    focus: Color32,
    warn: Color32,
    warn_bg: Color32,
    ok: Color32,
    error: Color32,
    error_bg: Color32,
}

impl Palette {
    fn for_theme(theme: egui::Theme) -> Self {
        if theme == egui::Theme::Dark {
            Self {
                dark: true,
                bg: Color32::from_rgb(16, 19, 25),
                panel: Color32::from_rgb(22, 27, 36),
                surface: Color32::from_rgb(31, 38, 50),
                surface_strong: Color32::from_rgb(42, 52, 69),
                selected: Color32::from_rgb(32, 58, 86),
                border: Color32::from_rgb(86, 102, 128),
                text: Color32::from_rgb(238, 242, 248),
                secondary: Color32::from_rgb(196, 207, 222),
                muted: Color32::from_rgb(166, 180, 200),
                accent: Color32::from_rgb(94, 196, 255),
                accent_bg: Color32::from_rgb(28, 76, 108),
                on_accent: Color32::WHITE,
                focus: Color32::from_rgb(255, 209, 102),
                warn: Color32::from_rgb(255, 190, 104),
                warn_bg: Color32::from_rgb(58, 44, 20),
                ok: Color32::from_rgb(110, 231, 183),
                error: Color32::from_rgb(255, 138, 128),
                error_bg: Color32::from_rgb(72, 29, 29),
            }
        } else {
            Self {
                dark: false,
                bg: Color32::from_rgb(246, 248, 251),
                panel: Color32::WHITE,
                surface: Color32::WHITE,
                surface_strong: Color32::from_rgb(232, 240, 250),
                selected: Color32::from_rgb(219, 234, 254),
                border: Color32::from_rgb(148, 163, 184),
                text: Color32::from_rgb(15, 23, 42),
                secondary: Color32::from_rgb(51, 65, 85),
                muted: Color32::from_rgb(71, 85, 105),
                accent: Color32::from_rgb(3, 86, 155),
                accent_bg: Color32::from_rgb(3, 86, 155),
                on_accent: Color32::WHITE,
                focus: Color32::from_rgb(180, 83, 9),
                warn: Color32::from_rgb(138, 64, 0),
                warn_bg: Color32::from_rgb(255, 243, 205),
                ok: Color32::from_rgb(4, 106, 78),
                error: Color32::from_rgb(170, 24, 24),
                error_bg: Color32::from_rgb(254, 226, 226),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UiAction {
    Scan,
    Power(bool),
    ApplyColor,
    ApplyBrightness,
    ApplyEffect,
    ConfirmEffect,
    CancelEffect,
}

pub struct LiveApp {
    language: Language,
    commands: Option<Sender<Command>>,
    events: Receiver<LiveEvent>,
    busy: Option<CommandKind>,
    scanned: Option<Vec<LightInfo>>,
    state: Option<State>,
    lights: Vec<LiveLight>,
    selected: Option<String>,
    form: FormState,
    pending_effect: Option<PendingEffect>,
    feedback: Option<Feedback>,
    styled: bool,
    palette: Palette,
}

impl LiveApp {
    #[must_use]
    pub fn new(language: Language) -> Self {
        let root = default_runtime_root().map_err(|_| LiveError::MissingRuntimeDir);
        Self::with_runtime_result(language, root)
    }

    #[must_use]
    pub fn with_runtime_root(language: Language, runtime_root: PathBuf) -> Self {
        Self::with_runtime_result(language, Ok(runtime_root))
    }

    #[must_use]
    pub fn with_runtime_error(language: Language, error: LiveError) -> Self {
        Self::with_runtime_result(language, Err(error))
    }

    fn with_runtime_result(language: Language, root: Result<PathBuf, LiveError>) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        thread::spawn(move || worker_loop(root, command_rx, event_tx));
        let mut app = Self {
            language,
            commands: Some(command_tx),
            events: event_rx,
            busy: None,
            scanned: None,
            state: None,
            lights: Vec::new(),
            selected: None,
            form: FormState::default(),
            pending_effect: None,
            feedback: Some(Feedback::Loading),
            styled: false,
            palette: Palette::for_theme(egui::Theme::Light),
        };
        app.send(CommandKind::LoadState, Command::GetState);
        app
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    pub fn lights(&self) -> &[LiveLight] {
        &self.lights
    }

    pub fn selected_address(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn select(&mut self, index: usize) -> bool {
        let Some(light) = self.lights.get(index) else {
            return false;
        };
        if !light.selectable {
            return false;
        }
        self.selected = Some(light.address.clone());
        self.pending_effect = None;
        self.feedback = None;
        true
    }

    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    pub fn poll(&mut self) {
        loop {
            match self.events.try_recv() {
                Ok(event) => self.apply_event(event),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if self.busy.take().is_some() {
                        self.feedback = Some(Feedback::Local(LiveTx::ErrorWorkerStopped));
                    }
                    break;
                }
            }
        }
    }

    pub fn scan(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.pending_effect = None;
        self.send(CommandKind::Scan, Command::Scan);
    }

    pub fn set_power(&mut self, enabled: bool) {
        if self.busy.is_some() || self.pending_effect.is_some() {
            return;
        }
        let address = match self.current_target() {
            Ok(address) => address,
            Err(key) => {
                self.feedback = Some(Feedback::Local(key));
                return;
            }
        };
        self.send(
            CommandKind::Power,
            Command::Power {
                address,
                on: enabled,
                fallback_color: rgb_hex(self.form.fixed_color),
                fallback_brightness: self.form.brightness,
            },
        );
    }

    pub fn apply_color(&mut self) {
        if self.busy.is_some() || self.pending_effect.is_some() {
            return;
        }
        let address = match self.current_target() {
            Ok(address) => address,
            Err(key) => {
                self.feedback = Some(Feedback::Local(key));
                return;
            }
        };
        if !self.form.color_hex_valid {
            self.feedback = Some(Feedback::Local(LiveTx::InvalidColor));
            return;
        }
        self.send(
            CommandKind::Color,
            Command::SetColor {
                address,
                color: rgb_hex(self.form.fixed_color),
            },
        );
    }

    pub fn apply_brightness(&mut self) {
        if self.busy.is_some() || self.pending_effect.is_some() {
            return;
        }
        let address = match self.current_target() {
            Ok(address) => address,
            Err(key) => {
                self.feedback = Some(Feedback::Local(key));
                return;
            }
        };
        self.send(
            CommandKind::Brightness,
            Command::SetBrightness {
                address,
                brightness: self.form.brightness,
            },
        );
    }

    pub fn apply_effect(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let address = match self.current_target() {
            Ok(address) => address,
            Err(key) => {
                self.feedback = Some(Feedback::Local(key));
                return;
            }
        };
        if !valid_effect(
            self.form.effect,
            self.form.effect_speed,
            self.form.effect_brightness,
        ) {
            self.feedback = Some(Feedback::Local(LiveTx::InvalidEffect));
            return;
        }
        self.pending_effect = Some(PendingEffect {
            address,
            effect: self.form.effect,
            speed: self.form.effect_speed,
            brightness: self.form.effect_brightness,
        });
    }

    pub fn confirm_effect(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(pending) = self.pending_effect.take() else {
            return;
        };
        let target = match self.current_target() {
            Ok(address) => address,
            Err(key) => {
                self.feedback = Some(Feedback::Local(key));
                return;
            }
        };
        if target != pending.address {
            self.feedback = Some(Feedback::Local(LiveTx::SelectionChanged));
            return;
        }
        if !valid_effect(pending.effect, pending.speed, pending.brightness) {
            self.feedback = Some(Feedback::Local(LiveTx::InvalidEffect));
            return;
        }
        self.send(
            CommandKind::Effect,
            Command::SetEffect {
                address: pending.address,
                effect: pending.effect,
                speed: pending.speed,
                brightness: pending.brightness,
            },
        );
    }

    pub fn cancel_effect(&mut self) {
        if self.pending_effect.take().is_some() {
            self.feedback = Some(Feedback::Local(LiveTx::Cancelled));
        }
    }

    pub fn pending_effect(&self) -> Option<&PendingEffect> {
        self.pending_effect.as_ref()
    }

    pub fn feedback_text(&self) -> String {
        let language = self.language;
        match &self.feedback {
            None => self.selection_summary(),
            Some(Feedback::Loading) => live_text(language, LiveTx::LoadingState).to_owned(),
            Some(Feedback::Scanning) => live_text(language, LiveTx::Scanning).to_owned(),
            Some(Feedback::StateLoaded) => live_text(language, LiveTx::StateLoaded).to_owned(),
            Some(Feedback::ScanDone { total, supported }) => {
                let total = total.to_string();
                let supported = supported.to_string();
                live_format(
                    language,
                    LiveTx::ScanDone,
                    &[("total", &total), ("supported", &supported)],
                )
            }
            Some(Feedback::NoLights) => self.no_lights_message(),
            Some(Feedback::NoSupported) => self.no_supported_message(),
            Some(Feedback::ScanError(error)) => live_format(
                language,
                LiveTx::ScanError,
                &[
                    ("error", live_text(language, error_key(*error))),
                    ("search_again", live_text(language, LiveTx::SearchAgain)),
                ],
            ),
            Some(Feedback::StateError(error)) => live_text(language, error_key(*error)).to_owned(),
            Some(Feedback::Local(key)) => live_text(language, *key).to_owned(),
            Some(Feedback::Action {
                kind,
                address,
                result,
            }) => match result {
                ActionResultFeedback::Accepted => self.accepted_message(*kind, address),
                ActionResultFeedback::Rejected(error) => live_format(
                    language,
                    LiveTx::ActionRejected,
                    &[
                        ("action", live_text(language, kind.label())),
                        ("error", live_text(language, error_key(*error))),
                    ],
                ),
                ActionResultFeedback::Uncertain(error) => live_format(
                    language,
                    LiveTx::ActionUncertain,
                    &[
                        ("action", live_text(language, kind.label())),
                        (
                            "no_confirmation",
                            live_text(language, LiveTx::NoConfirmation),
                        ),
                        ("error", live_text(language, error_key(*error))),
                    ],
                ),
                ActionResultFeedback::NotSent(error) => live_format(
                    language,
                    LiveTx::ActionNotSent,
                    &[
                        ("action", live_text(language, kind.label())),
                        (
                            "command_not_sent",
                            live_text(language, LiveTx::CommandNotSent),
                        ),
                        ("error", live_text(language, error_key(*error))),
                    ],
                ),
            },
        }
    }

    pub fn empty_state_message(&self) -> Option<String> {
        let scanned = self.scanned.as_ref()?;
        if scanned.is_empty() {
            Some(self.no_lights_message())
        } else if !self.lights.iter().any(|light| light.selectable) {
            Some(self.no_supported_message())
        } else {
            None
        }
    }

    fn no_lights_message(&self) -> String {
        let language = self.language;
        live_format(
            language,
            LiveTx::NoLightsMessage,
            &[
                ("no_lights", live_text(language, LiveTx::NoLightsFound)),
                ("check_power", live_text(language, LiveTx::CheckPower)),
                ("search_again", live_text(language, LiveTx::SearchAgain)),
            ],
        )
    }

    fn no_supported_message(&self) -> String {
        let language = self.language;
        live_format(
            language,
            LiveTx::NoSupportedMessage,
            &[
                (
                    "no_supported",
                    live_text(language, LiveTx::NoSupportedLights),
                ),
                ("check_power", live_text(language, LiveTx::CheckPower)),
                ("search_again", live_text(language, LiveTx::SearchAgain)),
            ],
        )
    }

    pub fn set_color_rgb(&mut self, rgb: [u8; 3]) {
        self.form.fixed_color = rgb;
        self.form.color_hex = rgb_hex(rgb);
        self.form.color_hex_valid = true;
    }

    pub fn set_color_hex(&mut self, hex: &str) -> bool {
        self.form.color_hex = hex.to_owned();
        match parse_hex_color(hex) {
            Some(rgb) => {
                self.form.fixed_color = rgb;
                self.form.color_hex_valid = true;
                true
            }
            None => {
                self.form.color_hex_valid = false;
                false
            }
        }
    }

    pub fn color_rgb(&self) -> [u8; 3] {
        self.form.fixed_color
    }

    pub fn set_brightness(&mut self, value: u8) {
        self.form.brightness = value.min(MAX_PERCENT);
    }

    pub fn brightness(&self) -> u8 {
        self.form.brightness
    }

    pub fn set_effect_values(&mut self, effect: u8, speed: u8, brightness: u8) {
        self.form.effect = effect;
        self.form.effect_speed = speed.min(MAX_PERCENT);
        self.form.effect_brightness = brightness.min(MAX_PERCENT);
    }

    pub fn effect_values(&self) -> (u8, u8, u8) {
        (
            self.form.effect,
            self.form.effect_speed,
            self.form.effect_brightness,
        )
    }

    fn send(&mut self, kind: CommandKind, command: Command) {
        let Some(commands) = &self.commands else {
            self.feedback = Some(Feedback::Local(LiveTx::ErrorWorkerStopped));
            return;
        };
        match commands.send(command) {
            Ok(()) => {
                self.busy = Some(kind);
                match kind {
                    CommandKind::LoadState => self.feedback = Some(Feedback::Loading),
                    CommandKind::Scan => self.feedback = Some(Feedback::Scanning),
                    _ => {}
                }
            }
            Err(_) => {
                self.feedback = Some(Feedback::Local(LiveTx::ErrorWorkerStopped));
            }
        }
    }

    fn current_target(&self) -> Result<String, LiveTx> {
        let Some(address) = self.selected.as_deref() else {
            return Err(LiveTx::SelectLightFirst);
        };
        if self
            .lights
            .iter()
            .any(|light| light.address == address && light.selectable)
        {
            Ok(address.to_owned())
        } else {
            Err(LiveTx::SelectLightFirst)
        }
    }

    fn apply_event(&mut self, event: LiveEvent) {
        match event {
            LiveEvent::State { result } => {
                self.busy = None;
                match result {
                    Ok(state) => {
                        self.state = Some(state);
                        self.rebuild_lights();
                        self.feedback = Some(Feedback::StateLoaded);
                    }
                    Err(error) => {
                        self.feedback = Some(Feedback::StateError(error));
                    }
                }
            }
            LiveEvent::Scan { lights, state } => {
                self.busy = None;
                if let Some(state) = state {
                    self.state = Some(state);
                }
                match lights {
                    Ok(list) => {
                        let total = list.len();
                        self.scanned = Some(list);
                        self.pending_effect = None;
                        self.rebuild_lights();
                        if total == 0 {
                            self.selected = None;
                            self.feedback = Some(Feedback::NoLights);
                        } else {
                            let supported =
                                self.lights.iter().filter(|light| light.selectable).count();
                            if self.selected.is_some()
                                && !self.lights.iter().any(|light| {
                                    Some(&light.address) == self.selected.as_ref()
                                        && light.selectable
                                })
                            {
                                self.selected = None;
                            }
                            self.feedback = if supported == 0 {
                                Some(Feedback::NoSupported)
                            } else {
                                Some(Feedback::ScanDone { total, supported })
                            };
                        }
                    }
                    Err(error) => {
                        self.feedback = Some(Feedback::ScanError(error));
                    }
                }
            }
            LiveEvent::Action {
                kind,
                address,
                outcome,
            } => {
                self.busy = None;
                match outcome {
                    ActionOutcome::Accepted { state } => {
                        if let Some(state) = state {
                            self.state = Some(state);
                            self.rebuild_lights();
                        }
                        self.feedback = Some(Feedback::Action {
                            kind,
                            address,
                            result: ActionResultFeedback::Accepted,
                        });
                    }
                    ActionOutcome::Rejected { error, state } => {
                        if let Some(state) = state {
                            self.state = Some(state);
                            self.rebuild_lights();
                        }
                        self.feedback = Some(Feedback::Action {
                            kind,
                            address,
                            result: ActionResultFeedback::Rejected(error),
                        });
                    }
                    ActionOutcome::Uncertain { error } => {
                        self.feedback = Some(Feedback::Action {
                            kind,
                            address,
                            result: ActionResultFeedback::Uncertain(error),
                        });
                    }
                    ActionOutcome::NotSent { error } => {
                        self.feedback = Some(Feedback::Action {
                            kind,
                            address,
                            result: ActionResultFeedback::NotSent(error),
                        });
                    }
                }
            }
        }
    }

    fn rebuild_lights(&mut self) {
        let Some(scanned) = &self.scanned else {
            self.lights.clear();
            return;
        };
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for info in scanned {
            *counts.entry(info.address.as_str()).or_default() += 1;
        }
        let state_lights = self
            .state
            .as_ref()
            .map(|state| state.lights.as_slice())
            .unwrap_or(&[]);
        let rows = scanned
            .iter()
            .map(|info| {
                let count = counts.get(info.address.as_str()).copied().unwrap_or(0);
                let selectable = info.tested && count == 1;
                let state = state_lights
                    .iter()
                    .find(|light| light.address == info.address)
                    .cloned();
                LiveLight {
                    name: info.name.clone(),
                    address: info.address.clone(),
                    rssi: info.rssi,
                    tested: info.tested,
                    selectable,
                    state,
                }
            })
            .collect();
        self.lights = rows;
        if let Some(selected) = &self.selected {
            let still_valid = self
                .lights
                .iter()
                .any(|light| &light.address == selected && light.selectable);
            if !still_valid {
                self.selected = None;
                self.pending_effect = None;
            }
        }
    }

    fn selection_summary(&self) -> String {
        let language = self.language;
        let Some(address) = &self.selected else {
            return live_text(language, LiveTx::SelectLightFirst).to_owned();
        };
        let Some(light) = self.lights.iter().find(|light| &light.address == address) else {
            return live_text(language, LiveTx::SelectLightFirst).to_owned();
        };
        let mut parts = vec![live_format(
            language,
            LiveTx::SelectionIdentity,
            &[("name", &light.name), ("address", &light.address)],
        )];
        match &light.state {
            Some(state) => {
                parts.push(
                    live_text(
                        language,
                        if state.enabled {
                            LiveTx::On
                        } else {
                            LiveTx::Off
                        },
                    )
                    .to_owned(),
                );
                parts.push(
                    live_text(
                        language,
                        if state.connected {
                            LiveTx::Connected
                        } else {
                            LiveTx::Reconnecting
                        },
                    )
                    .to_owned(),
                );
                if let Some(mode) = &state.mode {
                    parts.push(mode_summary(language, mode));
                }
            }
            None => parts.push(live_text(language, LiveTx::NotLinked).to_owned()),
        }
        let separator = text_separator(language);
        parts.join(&separator)
    }

    fn accepted_message(&self, kind: ActionKind, address: &str) -> String {
        let language = self.language;
        let link = self
            .state
            .as_ref()
            .and_then(|state| state.lights.iter().find(|light| light.address == address));
        match kind {
            ActionKind::Power => match link {
                Some(link) if link.enabled => {
                    if link.connected {
                        live_text(language, LiveTx::LightIsOn).to_owned()
                    } else {
                        live_text(language, LiveTx::EngineMarkedOnUnconfirmed).to_owned()
                    }
                }
                Some(link) => {
                    if link.connected {
                        live_text(language, LiveTx::LightIsOff).to_owned()
                    } else {
                        live_text(language, LiveTx::EngineAcceptedUnconfirmed).to_owned()
                    }
                }
                None => live_text(language, LiveTx::EngineAccepted).to_owned(),
            },
            ActionKind::Color | ActionKind::Brightness | ActionKind::Effect => match link {
                Some(link) if !link.enabled => {
                    live_text(language, LiveTx::SavedForPowerOn).to_owned()
                }
                Some(link) if link.connected => live_text(language, LiveTx::SentToLight).to_owned(),
                Some(_) => live_text(language, LiveTx::EngineAcceptedUnconfirmed).to_owned(),
                None => live_text(language, LiveTx::EngineAccepted).to_owned(),
            },
        }
    }

    fn feedback_tone(&self) -> Tone {
        match &self.feedback {
            Some(Feedback::Action { result, .. }) => match result {
                ActionResultFeedback::Accepted => Tone::Ok,
                ActionResultFeedback::Rejected(_)
                | ActionResultFeedback::Uncertain(_)
                | ActionResultFeedback::NotSent(_) => Tone::Error,
            },
            Some(Feedback::ScanError(_) | Feedback::StateError(_)) => Tone::Error,
            Some(Feedback::NoLights | Feedback::NoSupported) => Tone::Warn,
            Some(Feedback::Local(key)) => match key {
                LiveTx::InvalidColor
                | LiveTx::InvalidEffect
                | LiveTx::SelectionChanged
                | LiveTx::Cancelled
                | LiveTx::SelectLightFirst => Tone::Warn,
                _ => Tone::Error,
            },
            _ => Tone::Info,
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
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
            if self.pending_effect.is_some() {
                match key {
                    egui::Key::Y => self.confirm_effect(),
                    egui::Key::Escape | egui::Key::N => self.cancel_effect(),
                    egui::Key::L => self.language = self.language.toggle(),
                    _ => {}
                }
                continue;
            }
            match key {
                egui::Key::L => self.language = self.language.toggle(),
                egui::Key::S => self.scan(),
                egui::Key::Num1
                | egui::Key::Num2
                | egui::Key::Num3
                | egui::Key::Num4
                | egui::Key::Num5
                | egui::Key::Num6
                | egui::Key::Num7
                | egui::Key::Num8
                | egui::Key::Num9 => {
                    let index = match key {
                        egui::Key::Num1 => 0,
                        egui::Key::Num2 => 1,
                        egui::Key::Num3 => 2,
                        egui::Key::Num4 => 3,
                        egui::Key::Num5 => 4,
                        egui::Key::Num6 => 5,
                        egui::Key::Num7 => 6,
                        egui::Key::Num8 => 7,
                        _ => 8,
                    };
                    self.select(index);
                }
                egui::Key::P => {
                    let selected_enabled = self
                        .selected
                        .as_ref()
                        .and_then(|address| {
                            self.lights.iter().find(|light| &light.address == address)
                        })
                        .and_then(|light| light.state.as_ref())
                        .is_some_and(|state| state.enabled);
                    self.set_power(!selected_enabled);
                }
                egui::Key::C => self.apply_color(),
                egui::Key::B => self.apply_brightness(),
                egui::Key::E => self.apply_effect(),
                _ => {}
            }
        }
    }

    fn perform_ui_action(&mut self, action: UiAction) {
        match action {
            UiAction::Scan => self.scan(),
            UiAction::Power(enabled) => self.set_power(enabled),
            UiAction::ApplyColor => self.apply_color(),
            UiAction::ApplyBrightness => self.apply_brightness(),
            UiAction::ApplyEffect => self.apply_effect(),
            UiAction::ConfirmEffect => self.confirm_effect(),
            UiAction::CancelEffect => self.cancel_effect(),
        }
    }

    /// Renders the live window content into an egui root `Ui`.
    pub fn render(&mut self, ui: &mut egui::Ui) {
        self.poll();
        let ctx = ui.ctx().clone();
        if !self.styled {
            install_styles(&ctx);
            self.styled = true;
        }
        self.palette = Palette::for_theme(ctx.theme());
        self.handle_keyboard(&ctx);
        let p = self.palette;
        let language = self.language;
        let busy = self.busy;
        let mut language_choice = None;
        let mut header_action = None;
        egui::Panel::top("live_header")
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(live_text(language, LiveTx::AppName))
                            .size(21.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(choice) = i18n::language_picker(
                            ui,
                            language,
                            i18n::LanguagePickerStyle {
                                text: p.text,
                                selected_text: p.on_accent,
                                surface: p.surface,
                                accent_bg: p.accent_bg,
                                accent: p.accent,
                                border: p.border,
                                focus: p.focus,
                                button_size: egui::vec2(82.0, 32.0),
                            },
                        ) {
                            language_choice = Some(choice);
                        }
                        let scan_label = live_text(language, LiveTx::Scan);
                        let scan = primary_button(p, scan_label);
                        let response = ui.add_enabled(busy.is_none(), scan);
                        focus_ring(ui, &response, p);
                        if response.clicked() {
                            header_action = Some(UiAction::Scan);
                        }
                        if let Some(kind) = busy {
                            let key = match kind {
                                CommandKind::Scan => LiveTx::Scanning,
                                CommandKind::LoadState => LiveTx::LoadingState,
                                _ => LiveTx::LoadingState,
                            };
                            ui.label(
                                RichText::new(live_text(language, key))
                                    .color(p.secondary)
                                    .strong(),
                            );
                        }
                    });
                });
            });
        if let Some(language) = language_choice {
            self.set_language(language);
        }
        if let Some(action) = header_action {
            self.perform_ui_action(action);
        }

        let language = self.language;
        let p = self.palette;
        let feedback = self.feedback_text();
        let tone = self.feedback_tone();
        let hint = live_text(language, LiveTx::KeyboardHint);
        let status_fill = match tone {
            Tone::Error => p.error_bg,
            Tone::Warn => p.warn_bg,
            _ => p.panel,
        };
        egui::Panel::bottom("live_status")
            .frame(
                egui::Frame::new()
                    .fill(status_fill)
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                let color = match tone {
                    Tone::Info => p.accent,
                    Tone::Ok => p.ok,
                    Tone::Warn => p.warn,
                    Tone::Error => p.error,
                };
                ui.label(RichText::new(feedback).strong().color(color));
                ui.add_space(4.0);
                ui.label(RichText::new(hint).small().color(p.muted));
            });

        let empty_message = self.empty_state_message();
        let rows = self.lights.clone();
        let selected = self.selected.clone();
        let selected_light = selected
            .as_ref()
            .and_then(|address| rows.iter().find(|light| &light.address == address).cloned());
        let mut form = self.form.clone();
        let pending = self.pending_effect.clone();
        let busy = self.busy.is_some();
        let mut select_index = None;
        let mut action = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let available = ui.available_width();
                        let controls = RenderControls {
                            language,
                            palette: p,
                            busy,
                            selected: selected.as_deref(),
                            selected_light: selected_light.as_ref(),
                            pending: pending.as_ref(),
                            empty_message: empty_message.as_deref(),
                        };
                        if available >= 860.0 {
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(310.0);
                                    render_light_list(
                                        ui,
                                        &rows,
                                        &controls,
                                        &mut select_index,
                                        &mut action,
                                    );
                                });
                                ui.add_space(14.0);
                                ui.separator();
                                ui.add_space(14.0);
                                ui.vertical(|ui| {
                                    render_controls(ui, &controls, &mut form, &mut action);
                                });
                            });
                        } else {
                            render_light_list(ui, &rows, &controls, &mut select_index, &mut action);
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(10.0);
                            render_controls(ui, &controls, &mut form, &mut action);
                        }
                    });
            });
        self.form = form;
        if let Some(index) = select_index {
            self.select(index);
        }
        if let Some(action) = action {
            self.perform_ui_action(action);
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}

impl eframe::App for LiveApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

/// Launches the live control window using the glow renderer and accesskit.
///
/// # Errors
///
/// Returns an [`eframe::Error`] when the window or graphics context cannot start.
pub fn run(language: Language) -> eframe::Result {
    let title = live_text(language, LiveTx::AppName);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([720.0, 520.0])
            .with_title(title),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |_cc| Ok(Box::new(LiveApp::new(language)))),
    )
}

struct RenderControls<'a> {
    language: Language,
    palette: Palette,
    busy: bool,
    selected: Option<&'a str>,
    selected_light: Option<&'a LiveLight>,
    pending: Option<&'a PendingEffect>,
    empty_message: Option<&'a str>,
}

fn render_light_list(
    ui: &mut egui::Ui,
    rows: &[LiveLight],
    controls: &RenderControls<'_>,
    select_index: &mut Option<usize>,
    action: &mut Option<UiAction>,
) {
    let p = controls.palette;
    let language = controls.language;
    ui.label(
        RichText::new(live_text(language, LiveTx::ScannedLights))
            .strong()
            .color(p.secondary),
    );
    ui.add_space(4.0);
    if let Some(message) = controls.empty_message {
        egui::Frame::new()
            .fill(p.warn_bg)
            .stroke(Stroke::new(1.0, p.warn))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.label(RichText::new(message).strong().color(p.warn));
                ui.add_space(4.0);
                let button = egui::Button::new(
                    RichText::new(live_text(language, LiveTx::SearchAgain))
                        .strong()
                        .color(p.on_accent),
                )
                .fill(p.accent_bg)
                .stroke(Stroke::new(1.0, p.accent))
                .corner_radius(8);
                let response = ui.add_enabled(!controls.busy, button);
                focus_ring(ui, &response, p);
                if response.clicked() {
                    *action = Some(UiAction::Scan);
                }
            });
        ui.add_space(8.0);
    }
    if rows.is_empty() {
        if controls.empty_message.is_none() {
            ui.label(
                RichText::new(live_text(language, LiveTx::PressScan))
                    .color(p.secondary)
                    .size(15.0),
            );
        }
        return;
    }
    for (index, light) in rows.iter().enumerate() {
        let selected = controls.selected == Some(light.address.as_str());
        egui::Frame::new()
            .fill(if selected { p.selected } else { p.surface })
            .stroke(Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected { p.accent } else { p.border },
            ))
            .corner_radius(10)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let item_index = index.saturating_add(1).to_string();
                    let item_title = live_format(
                        language,
                        LiveTx::IndexedTitle,
                        &[("index", &item_index), ("label", &light.name)],
                    );
                    ui.label(RichText::new(item_title).strong().size(16.0).color(p.text));
                    if !light.tested {
                        ui.label(
                            RichText::new(live_text(language, LiveTx::Untested))
                                .small()
                                .strong()
                                .color(p.warn)
                                .background_color(p.warn_bg),
                        );
                    } else if !light.selectable {
                        ui.label(
                            RichText::new(live_text(language, LiveTx::MultipleMatches))
                                .small()
                                .strong()
                                .color(p.warn)
                                .background_color(p.warn_bg),
                        );
                    } else {
                        ui.label(
                            RichText::new(live_text(language, LiveTx::Supported))
                                .small()
                                .strong()
                                .color(p.ok),
                        );
                    }
                });
                let address_line = live_format(
                    language,
                    LiveTx::FieldValue,
                    &[
                        ("label", live_text(language, LiveTx::Address)),
                        ("value", &light.address),
                    ],
                );
                ui.label(RichText::new(address_line).color(p.secondary).size(14.0));
                let signal = match light.rssi {
                    Some(rssi) => {
                        let rssi = rssi.to_string();
                        live_format(
                            language,
                            LiveTx::SignalValue,
                            &[
                                ("rssi", &rssi),
                                ("unit", live_text(language, LiveTx::UnitDbm)),
                            ],
                        )
                    }
                    None => live_text(language, LiveTx::SignalUnknown).to_owned(),
                };
                let signal_line = live_format(
                    language,
                    LiveTx::FieldValue,
                    &[
                        ("label", live_text(language, LiveTx::Signal)),
                        ("value", &signal),
                    ],
                );
                ui.label(RichText::new(signal_line).color(p.secondary).size(14.0));
                if let Some(state) = &light.state {
                    let on_off = live_text(
                        language,
                        if state.enabled {
                            LiveTx::On
                        } else {
                            LiveTx::Off
                        },
                    );
                    let connection = live_text(
                        language,
                        if state.connected {
                            LiveTx::Connected
                        } else {
                            LiveTx::Reconnecting
                        },
                    );
                    let status_pair = live_format(
                        language,
                        LiveTx::StatusPair,
                        &[("state", on_off), ("connection", connection)],
                    );
                    ui.label(RichText::new(status_pair).strong().color(if state.enabled {
                        if state.connected { p.ok } else { p.warn }
                    } else {
                        p.secondary
                    }));
                    if let Some(mode) = &state.mode {
                        ui.label(
                            RichText::new(mode_summary(language, mode))
                                .color(p.secondary)
                                .size(14.0),
                        );
                    }
                } else {
                    ui.label(
                        RichText::new(live_text(language, LiveTx::NotLinked))
                            .color(p.muted)
                            .size(14.0),
                    );
                }
                ui.add_space(4.0);
                let label = live_text(
                    language,
                    if selected {
                        LiveTx::Selected
                    } else {
                        LiveTx::Select
                    },
                );
                let button = egui::Button::new(RichText::new(label).strong().color(if selected {
                    p.on_accent
                } else {
                    p.text
                }))
                .fill(if selected {
                    p.accent_bg
                } else {
                    p.surface_strong
                })
                .stroke(Stroke::new(1.0, if selected { p.accent } else { p.border }))
                .corner_radius(8)
                .min_size(egui::vec2(120.0, 32.0));
                let response = ui.add_enabled(light.selectable && !controls.busy, button);
                focus_ring(ui, &response, p);
                if response.clicked() {
                    *select_index = Some(index);
                }
            });
        ui.add_space(8.0);
    }
}

fn render_controls(
    ui: &mut egui::Ui,
    controls: &RenderControls<'_>,
    form: &mut FormState,
    action: &mut Option<UiAction>,
) {
    let p = controls.palette;
    let language = controls.language;
    if controls.pending.is_some() {
        render_confirmation(ui, controls, action);
    }
    let Some(light) = controls.selected_light else {
        ui.label(
            RichText::new(live_text(language, LiveTx::SelectLightFirst))
                .strong()
                .size(16.0)
                .color(p.secondary),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(live_text(language, LiveTx::ScopeNote))
                .color(p.muted)
                .size(14.0),
        );
        return;
    };
    let selection_header = live_format(
        language,
        LiveTx::SelectionHeader,
        &[
            ("label", live_text(language, LiveTx::Name)),
            ("name", &light.name),
            ("address", &light.address),
        ],
    );
    ui.heading(RichText::new(selection_header).color(p.text));
    let enabled = light.state.as_ref().is_some_and(|state| state.enabled);
    let power_label = live_text(
        language,
        if enabled {
            LiveTx::PowerOff
        } else {
            LiveTx::PowerOn
        },
    );
    ui.horizontal_wrapped(|ui| {
        let power_label = live_format(
            language,
            LiveTx::PowerButton,
            &[
                ("label", live_text(language, LiveTx::Power)),
                ("value", power_label),
            ],
        );
        let button = egui::Button::new(RichText::new(power_label).strong().color(p.on_accent))
            .fill(if enabled {
                p.surface_strong
            } else {
                p.accent_bg
            })
            .stroke(Stroke::new(1.0, p.accent))
            .corner_radius(8)
            .min_size(egui::vec2(170.0, 34.0));
        let response = ui.add_enabled(!controls.busy && controls.pending.is_none(), button);
        focus_ring(ui, &response, p);
        if response.clicked() {
            *action = Some(UiAction::Power(!enabled));
        }
        if let Some(state) = &light.state {
            let on_off = live_text(
                language,
                if state.enabled {
                    LiveTx::On
                } else {
                    LiveTx::Off
                },
            );
            let connection = live_text(
                language,
                if state.connected {
                    LiveTx::Connected
                } else {
                    LiveTx::Reconnecting
                },
            );
            let status_pair = live_format(
                language,
                LiveTx::StatusPair,
                &[("state", on_off), ("connection", connection)],
            );
            ui.label(
                RichText::new(status_pair)
                    .strong()
                    .color(if state.connected { p.ok } else { p.warn }),
            );
        } else {
            ui.label(
                RichText::new(live_text(language, LiveTx::NotLinked))
                    .strong()
                    .color(p.muted),
            );
        }
    });
    ui.add_space(6.0);
    ui.label(
        RichText::new(live_text(language, LiveTx::ThisLightShows))
            .strong()
            .size(16.0)
            .color(p.text),
    );
    let mode_text = light
        .state
        .as_ref()
        .and_then(|state| state.mode.as_ref())
        .map_or_else(
            || live_text(language, LiveTx::NoModeYet).to_owned(),
            |mode| mode_summary(language, mode),
        );
    ui.label(RichText::new(mode_text).color(p.secondary));
    ui.add_space(8.0);

    let blocked = controls.busy || controls.pending.is_some();

    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(live_text(language, LiveTx::FixedColor))
                    .strong()
                    .size(16.0)
                    .color(p.text),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(live_text(language, LiveTx::Color))
                        .strong()
                        .color(p.text),
                );
                let response = ui.color_edit_button_srgb(&mut form.fixed_color);
                focus_ring(ui, &response, p);
                if response.changed() {
                    form.color_hex = rgb_hex(form.fixed_color);
                    form.color_hex_valid = true;
                }
                let hex_label = live_format(
                    language,
                    LiveTx::LabelColon,
                    &[("label", live_text(language, LiveTx::Hex))],
                );
                ui.label(RichText::new(hex_label).strong().color(p.text));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut form.color_hex)
                        .desired_width(96.0)
                        .text_color(p.text)
                        .background_color(p.panel),
                );
                focus_ring(ui, &response, p);
                if response.changed() {
                    match parse_hex_color(&form.color_hex) {
                        Some(rgb) => {
                            form.fixed_color = rgb;
                            form.color_hex_valid = true;
                        }
                        None => form.color_hex_valid = false,
                    }
                }
                if !form.color_hex_valid {
                    ui.label(
                        RichText::new(live_text(language, LiveTx::InvalidColor))
                            .strong()
                            .color(p.error),
                    );
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (preset, key) in PRESETS {
                    let foreground = contrast_text(preset);
                    let current = form.fixed_color == preset;
                    let button = egui::Button::new(
                        RichText::new(live_text(language, key))
                            .strong()
                            .color(foreground),
                    )
                    .fill(Color32::from_rgb(preset[0], preset[1], preset[2]))
                    .stroke(Stroke::new(
                        if current { 2.0 } else { 1.0 },
                        if current { p.focus } else { p.border },
                    ))
                    .corner_radius(8)
                    .min_size(egui::vec2(92.0, 32.0));
                    let response = ui.add(button);
                    focus_ring(ui, &response, p);
                    if response.clicked() {
                        form.fixed_color = preset;
                        form.color_hex = rgb_hex(preset);
                        form.color_hex_valid = true;
                    }
                }
            });
            ui.add_space(6.0);
            let button = primary_button(p, live_text(language, LiveTx::ApplyColor));
            let response = ui.add_enabled(
                !blocked && form.color_hex_valid && controls.selected.is_some(),
                button,
            );
            focus_ring(ui, &response, p);
            if response.clicked() {
                *action = Some(UiAction::ApplyColor);
            }
        });
    ui.add_space(8.0);

    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(live_text(language, LiveTx::Brightness))
                    .strong()
                    .size(16.0)
                    .color(p.text),
            );
            ui.spacing_mut().slider_width = (ui.available_width() - 150.0).clamp(140.0, 340.0);
            let response = ui.add(
                egui::Slider::new(&mut form.brightness, 0..=MAX_PERCENT)
                    .suffix(live_text(language, LiveTx::UnitPercent)),
            );
            focus_ring(ui, &response, p);
            let has_mode = light
                .state
                .as_ref()
                .is_some_and(|state| state.mode.is_some());
            if !has_mode {
                ui.label(
                    RichText::new(live_text(language, LiveTx::ChooseModeFirst))
                        .color(p.warn)
                        .size(14.0),
                );
            }
            let button = primary_button(p, live_text(language, LiveTx::ApplyBrightness));
            let response =
                ui.add_enabled(!blocked && controls.selected.is_some() && has_mode, button);
            focus_ring(ui, &response, p);
            if response.clicked() {
                *action = Some(UiAction::ApplyBrightness);
            }
        });
    ui.add_space(8.0);

    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(live_text(language, LiveTx::LightEffects))
                    .strong()
                    .size(16.0)
                    .color(p.text),
            );
            ui.spacing_mut().slider_width = (ui.available_width() - 190.0).clamp(130.0, 320.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(live_text(language, LiveTx::EffectNumber))
                        .strong()
                        .color(p.text),
                );
                let response = ui.add(egui::Slider::new(&mut form.effect, 1..=MAX_EFFECT_ID));
                focus_ring(ui, &response, p);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(live_text(language, LiveTx::Speed))
                        .strong()
                        .color(p.text),
                );
                let response = ui.add(
                    egui::Slider::new(&mut form.effect_speed, 0..=MAX_PERCENT)
                        .suffix(live_text(language, LiveTx::UnitPercent)),
                );
                focus_ring(ui, &response, p);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(live_text(language, LiveTx::Brightness))
                        .strong()
                        .color(p.text),
                );
                let response = ui.add(
                    egui::Slider::new(&mut form.effect_brightness, 0..=MAX_PERCENT)
                        .suffix(live_text(language, LiveTx::UnitPercent)),
                );
                focus_ring(ui, &response, p);
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(live_text(language, LiveTx::EffectWarning))
                    .strong()
                    .color(p.warn)
                    .background_color(p.warn_bg),
            );
            ui.add_space(4.0);
            let button = primary_button(p, live_text(language, LiveTx::ApplyEffect));
            let response = ui.add_enabled(!blocked && controls.selected.is_some(), button);
            focus_ring(ui, &response, p);
            if response.clicked() {
                *action = Some(UiAction::ApplyEffect);
            }
        });
    ui.add_space(6.0);
    ui.label(
        RichText::new(live_text(language, LiveTx::ScopeNote))
            .color(p.muted)
            .size(14.0),
    );
}

fn render_confirmation(
    ui: &mut egui::Ui,
    controls: &RenderControls<'_>,
    action: &mut Option<UiAction>,
) {
    let p = controls.palette;
    let language = controls.language;
    let Some(pending) = controls.pending else {
        return;
    };
    egui::Frame::new()
        .fill(p.warn_bg)
        .stroke(Stroke::new(1.5, p.warn))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(live_text(language, LiveTx::EffectConfirmQuestion))
                    .strong()
                    .size(16.0)
                    .color(p.warn),
            );
            let effect = pending.effect.to_string();
            let speed = pending.speed.to_string();
            let brightness = pending.brightness.to_string();
            let details = live_format(
                language,
                LiveTx::ConfirmDetails,
                &[
                    ("effect_label", live_text(language, LiveTx::EffectNumber)),
                    ("effect", &effect),
                    ("speed_label", live_text(language, LiveTx::Speed)),
                    ("speed", &speed),
                    ("percent", live_text(language, LiveTx::UnitPercent)),
                    ("brightness_label", live_text(language, LiveTx::Brightness)),
                    ("brightness", &brightness),
                    ("address", &pending.address),
                ],
            );
            ui.label(RichText::new(details).color(p.text));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let confirm = egui::Button::new(
                    RichText::new(live_text(language, LiveTx::ConfirmEffect))
                        .strong()
                        .color(p.on_accent),
                )
                .fill(p.warn)
                .stroke(Stroke::new(1.0, p.warn))
                .corner_radius(8)
                .min_size(egui::vec2(150.0, 34.0));
                let response = ui.add_enabled(!controls.busy, confirm);
                focus_ring(ui, &response, p);
                if response.clicked() {
                    *action = Some(UiAction::ConfirmEffect);
                }
                let cancel = egui::Button::new(
                    RichText::new(live_text(language, LiveTx::Cancel)).color(p.text),
                )
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .min_size(egui::vec2(110.0, 34.0));
                let response = ui.add_enabled(!controls.busy, cancel);
                focus_ring(ui, &response, p);
                if response.clicked() {
                    *action = Some(UiAction::CancelEffect);
                }
            });
        });
    ui.add_space(8.0);
}

fn primary_button(palette: Palette, label: &str) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_owned())
            .strong()
            .color(palette.on_accent),
    )
    .fill(palette.accent_bg)
    .stroke(Stroke::new(1.0, palette.accent))
    .corner_radius(8)
    .min_size(egui::vec2(130.0, 34.0))
}

fn mode_summary(language: Language, mode: &Mode) -> String {
    let percent = live_text(language, LiveTx::UnitPercent);
    let brightness_label = live_text(language, LiveTx::Brightness);
    match mode {
        Mode::Fixed(color, brightness) => {
            let brightness = brightness.to_string();
            live_format(
                language,
                LiveTx::ModeFixed,
                &[
                    ("label", live_text(language, LiveTx::FixedColor)),
                    ("color", color),
                    ("brightness_label", brightness_label),
                    ("brightness", &brightness),
                    ("percent", percent),
                ],
            )
        }
        Mode::Effect(effect, speed, brightness) => {
            let effect = effect.to_string();
            let speed = speed.to_string();
            let brightness = brightness.to_string();
            live_format(
                language,
                LiveTx::ModeEffect,
                &[
                    ("label", live_text(language, LiveTx::LightEffects)),
                    ("effect", &effect),
                    ("speed_label", live_text(language, LiveTx::Speed)),
                    ("speed", &speed),
                    ("brightness_label", brightness_label),
                    ("brightness", &brightness),
                    ("percent", percent),
                ],
            )
        }
        Mode::Ambilight(brightness) => {
            let brightness = brightness.to_string();
            live_format(
                language,
                LiveTx::ModeAmbilight,
                &[
                    ("ambilight", live_text(language, LiveTx::Ambilight)),
                    ("brightness_label", brightness_label),
                    ("brightness", &brightness),
                    ("percent", percent),
                ],
            )
        }
    }
}

fn text_separator(language: Language) -> String {
    let dot = live_text(language, LiveTx::MiddleDot);
    format!(" {dot} ")
}

fn valid_effect(effect: u8, speed: u8, brightness: u8) -> bool {
    (1..=MAX_EFFECT_ID).contains(&effect) && speed <= MAX_PERCENT && brightness <= MAX_PERCENT
}

fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let bytes = value.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return None;
    }
    let channel = |start: usize| -> Option<u8> {
        let digits = std::str::from_utf8(bytes.get(start..start + 2)?).ok()?;
        u8::from_str_radix(digits, 16).ok()
    };
    Some([channel(1)?, channel(3)?, channel(5)?])
}

fn rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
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

const PRESETS: [([u8; 3], LiveTx); 12] = [
    ([255, 180, 107], LiveTx::PresetWarmWhite),
    ([255, 255, 255], LiveTx::PresetWhite),
    ([230, 57, 70], LiveTx::PresetRed),
    ([255, 127, 42], LiveTx::PresetOrange),
    ([245, 200, 60], LiveTx::PresetYellow),
    ([46, 204, 113], LiveTx::PresetGreen),
    ([50, 190, 230], LiveTx::PresetCyan),
    ([58, 134, 255], LiveTx::PresetBlue),
    ([155, 93, 229], LiveTx::PresetViolet),
    ([255, 120, 170], LiveTx::PresetPink),
    ([220, 70, 200], LiveTx::PresetMagenta),
    ([190, 225, 255], LiveTx::PresetIce),
];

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

fn apply_style(style: &mut egui::Style, p: Palette) {
    let mut visuals = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.faint_bg_color = p.surface_strong;
    visuals.extreme_bg_color = p.panel;
    visuals.override_text_color = Some(p.text);
    visuals.weak_text_color = Some(p.secondary);
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.error;
    visuals.hyperlink_color = p.accent;
    visuals.selection = egui::style::Selection {
        bg_fill: p.selected,
        stroke: Stroke::new(1.5, p.accent),
    };
    visuals.widgets.noninteractive = widget_visuals(p.panel, Stroke::new(1.0, p.border), p.text);
    visuals.widgets.inactive = widget_visuals(p.surface, Stroke::new(1.0, p.border), p.text);
    visuals.widgets.hovered = widget_visuals(p.surface_strong, Stroke::new(1.5, p.accent), p.text);
    visuals.widgets.active = widget_visuals(p.surface_strong, Stroke::new(2.0, p.focus), p.text);
    visuals.widgets.open = widget_visuals(p.surface_strong, Stroke::new(1.0, p.accent), p.text);
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size = egui::vec2(40.0, 32.0);
    style.spacing.slider_width = 180.0;
    for (text_style, size) in [
        (egui::TextStyle::Body, 15.0),
        (egui::TextStyle::Button, 15.0),
        (egui::TextStyle::Heading, 21.0),
        (egui::TextStyle::Small, 12.5),
    ] {
        style
            .text_styles
            .insert(text_style, egui::FontId::proportional(size));
    }
}

fn install_styles(ctx: &egui::Context) {
    crate::fonts::install_system_fallback(ctx);
    for (theme, palette) in [
        (egui::Theme::Light, Palette::for_theme(egui::Theme::Light)),
        (egui::Theme::Dark, Palette::for_theme(egui::Theme::Dark)),
    ] {
        ctx.style_mut_of(theme, |style| apply_style(style, palette));
    }
}

fn focus_ring(ui: &egui::Ui, response: &egui::Response, p: Palette) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            9.0,
            Stroke::new(2.0, p.focus),
            egui::StrokeKind::Inside,
        );
    }
}
