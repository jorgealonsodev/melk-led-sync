use std::collections::BTreeMap;
use std::time::Duration;

use melk_led_sync_ipc::{ErrorCode, LightInfo, LightState, Mode, Request, Response, State, Target};
use thiserror::Error;

use crate::{SCAN_TIMEOUT, WantedState};

/// Bluetooth address kind kept independently of `btleplug`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressKind {
    Public,
    Random,
}

/// One compatible light reported by a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedLight {
    pub name: String,
    pub address: String,
    pub address_type: Option<AddressKind>,
    pub rssi: Option<i16>,
    pub tested: bool,
}

/// Why a backend operation did not complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BackendError {
    #[error("Bluetooth is unavailable")]
    Unavailable,
    #[error("the light was not found")]
    NotFound,
    #[error("the light may not have received the command")]
    Uncertain,
}

/// Generic Bluetooth operations used by [`Engine`].
pub trait Backend {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<ScannedLight>, BackendError>;
    fn apply(&mut self, target: &ScannedLight, wanted: WantedState) -> Result<(), BackendError>;
}

struct Link {
    target: ScannedLight,
    alias: Option<String>,
    connected: bool,
    enabled: bool,
    mode: Option<Mode>,
}

pub struct Engine<B: Backend> {
    backend: B,
    scanned: Option<Vec<ScannedLight>>,
    links: BTreeMap<String, Link>,
}

impl<B: Backend> Engine<B> {
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            scanned: None,
            links: BTreeMap::new(),
        }
    }

    pub fn handle(&mut self, request: Request) -> Result<Response, ErrorCode> {
        request.validate()?;
        match request {
            Request::Scan => self.scan(),
            Request::SetColor(target, color) => self.set_color(&target, color),
            Request::SetEffect(target, effect, speed, brightness, allow_flashing) => {
                if !allow_flashing {
                    return Err(ErrorCode::ConfirmationRequired);
                }
                self.set_effect(&target, effect, speed, brightness)
            }
            Request::SetBrightness(target, brightness) => self.set_brightness(&target, brightness),
            Request::SetEnabled(target, enabled) => self.set_enabled(&target, enabled),
            Request::GetState => Ok(Response::State(self.state())),
            Request::Quit => Ok(Response::Accepted),
            Request::Hello(_) => Err(ErrorCode::InvalidArgument),
        }
    }

    fn scan(&mut self) -> Result<Response, ErrorCode> {
        let lights = self.backend.scan(SCAN_TIMEOUT).map_err(map_backend)?;
        let response = lights
            .iter()
            .map(|light| LightInfo {
                name: light.name.clone(),
                address: light.address.clone(),
                rssi: light.rssi.and_then(|value| i8::try_from(value).ok()),
                tested: light.tested,
            })
            .collect();
        self.scanned = Some(lights);
        Ok(Response::Lights(response))
    }

    fn set_color(&mut self, target: &Target, color: String) -> Result<Response, ErrorCode> {
        let address = self.ensure_link(target)?;
        let (enabled, current) = self.snapshot(&address)?;
        let brightness = match current {
            Some(Mode::Fixed(_, brightness)) => brightness,
            _ => 100,
        };
        let mode = Mode::Fixed(color, brightness);
        let wanted = mode_wanted(&mode).ok_or(ErrorCode::InvalidArgument)?;
        if enabled {
            self.apply_now(&address, wanted)?;
        }
        self.set_mode(&address, mode)?;
        Ok(Response::Accepted)
    }

    fn set_effect(
        &mut self,
        target: &Target,
        effect: u8,
        speed: u8,
        brightness: u8,
    ) -> Result<Response, ErrorCode> {
        let address = self.ensure_link(target)?;
        let (enabled, _) = self.snapshot(&address)?;
        let mode = Mode::Effect(effect, speed, brightness);
        let wanted = mode_wanted(&mode).ok_or(ErrorCode::InvalidArgument)?;
        if enabled {
            self.apply_now(&address, wanted)?;
        }
        self.set_mode(&address, mode)?;
        Ok(Response::Accepted)
    }

    fn set_brightness(&mut self, target: &Target, brightness: u8) -> Result<Response, ErrorCode> {
        let address = match target {
            Target::All => return Err(ErrorCode::InvalidArgument),
            Target::Light(address) => address.clone(),
        };
        if !self.links.contains_key(&address) {
            let _ = resolve_scanned(&self.scanned, &address)?;
            return Err(ErrorCode::InvalidArgument);
        }
        let (enabled, current) = self.snapshot(&address)?;
        let Some(current) = current else {
            return Err(ErrorCode::InvalidArgument);
        };
        let mode = match current {
            Mode::Fixed(color, _) => Mode::Fixed(color, brightness),
            Mode::Effect(effect, speed, _) => Mode::Effect(effect, speed, brightness),
            Mode::Ambilight(_) => Mode::Ambilight(brightness),
        };
        if enabled && let Some(wanted) = mode_wanted(&mode) {
            self.apply_now(&address, wanted)?;
        }
        self.set_mode(&address, mode)?;
        Ok(Response::Accepted)
    }

    fn set_enabled(&mut self, target: &Target, enabled: bool) -> Result<Response, ErrorCode> {
        let address = self.ensure_link(target)?;
        let (current_enabled, mode) = self.snapshot(&address)?;
        if current_enabled == enabled {
            return Ok(Response::Accepted);
        }
        if enabled {
            if let Some(wanted) = mode.as_ref().and_then(mode_wanted) {
                self.apply_now(&address, wanted)?;
            }
        } else {
            self.apply_now(&address, WantedState::Off)?;
        }
        let link = self.links.get_mut(&address).ok_or(ErrorCode::NotFound)?;
        link.enabled = enabled;
        Ok(Response::Accepted)
    }

    fn ensure_link(&mut self, target: &Target) -> Result<String, ErrorCode> {
        let address = match target {
            Target::All => return Err(ErrorCode::InvalidArgument),
            Target::Light(address) => address.clone(),
        };
        if !self.links.contains_key(&address) {
            let target = resolve_scanned(&self.scanned, &address)?;
            self.links.insert(
                address.clone(),
                Link {
                    target,
                    alias: None,
                    connected: false,
                    enabled: true,
                    mode: None,
                },
            );
        }
        Ok(address)
    }

    fn snapshot(&self, address: &str) -> Result<(bool, Option<Mode>), ErrorCode> {
        let link = self.links.get(address).ok_or(ErrorCode::NotFound)?;
        Ok((link.enabled, link.mode.clone()))
    }

    fn set_mode(&mut self, address: &str, mode: Mode) -> Result<(), ErrorCode> {
        let link = self.links.get_mut(address).ok_or(ErrorCode::NotFound)?;
        link.mode = Some(mode);
        Ok(())
    }

    fn apply_now(&mut self, address: &str, wanted: WantedState) -> Result<(), ErrorCode> {
        let link = self.links.get_mut(address).ok_or(ErrorCode::NotFound)?;
        match self.backend.apply(&link.target, wanted) {
            Ok(()) => {
                link.connected = true;
                Ok(())
            }
            Err(error) => {
                link.connected = false;
                Err(map_backend(error))
            }
        }
    }

    fn state(&self) -> State {
        State {
            paused: false,
            lights: self
                .links
                .values()
                .map(|link| LightState {
                    address: link.target.address.clone(),
                    alias: link.alias.clone(),
                    connected: link.connected,
                    enabled: link.enabled,
                    mode: link.mode.clone(),
                })
                .collect(),
        }
    }
}

fn map_backend(error: BackendError) -> ErrorCode {
    match error {
        BackendError::NotFound => ErrorCode::NotFound,
        BackendError::Unavailable | BackendError::Uncertain => ErrorCode::BluetoothUnavailable,
    }
}

fn resolve_scanned(
    scanned: &Option<Vec<ScannedLight>>,
    address: &str,
) -> Result<ScannedLight, ErrorCode> {
    let Some(scanned) = scanned else {
        return Err(ErrorCode::NotFound);
    };
    let mut matches = scanned.iter().filter(|light| light.address == address);
    let Some(found) = matches.next() else {
        return Err(ErrorCode::NotFound);
    };
    if matches.next().is_some() || !found.tested {
        return Err(ErrorCode::InvalidArgument);
    }
    Ok(found.clone())
}

fn mode_wanted(mode: &Mode) -> Option<WantedState> {
    match mode {
        Mode::Fixed(color, brightness) => {
            let (red, green, blue) = parse_hex(color)?;
            Some(WantedState::Color(
                scale_channel(red, *brightness),
                scale_channel(green, *brightness),
                scale_channel(blue, *brightness),
            ))
        }
        Mode::Effect(effect, speed, brightness) => {
            Some(WantedState::Effect(*effect, *brightness, *speed))
        }
        Mode::Ambilight(_) => None,
    }
}

fn parse_hex(value: &str) -> Option<(u8, u8, u8)> {
    let bytes = value.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return None;
    }
    let channel = |start: usize| -> Option<u8> {
        let digits = std::str::from_utf8(bytes.get(start..start + 2)?).ok()?;
        u8::from_str_radix(digits, 16).ok()
    };
    Some((channel(1)?, channel(3)?, channel(5)?))
}

fn scale_channel(value: u8, brightness: u8) -> u8 {
    let scaled = u16::from(value)
        .checked_mul(u16::from(brightness))
        .and_then(|product| product.checked_add(50))
        .map_or(u16::from(u8::MAX), |sum| sum / 100);
    u8::try_from(scaled).unwrap_or(u8::MAX)
}
