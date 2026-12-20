//! MELK-OF10 command transport and version-gated sequence execution (PRD §§9.1, 9.4, 12).
//! Commands are written without response to `fff3` on an explicit tested target.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use btleplug::api::bleuuid::uuid_from_u16;
use btleplug::api::{
    AddressType, BDAddr, Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    WriteType,
};
use btleplug::platform::{Manager, Peripheral};
use melk_led_sync_core::melk_of10::{EncodeError, encode};
use melk_led_sync_core::sequence::{LightState, Step, WantedState, plan_connect, plan_transition};

use crate::discovery::CompatibleLight;

/// Full UUID of the command characteristic (PRD §9.1).
pub const COMMAND_CHARACTERISTIC_UUID: &str = "0000fff3-0000-1000-8000-00805f9b34fb";
/// Short form of [`COMMAND_CHARACTERISTIC_UUID`].
pub const COMMAND_CHARACTERISTIC_SHORT_UUID: u16 = 0xfff3;

/// Boxed future returned by the transport traits.
pub type TransportFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// An explicitly selected MELK-OF10 target from discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    address: BDAddr,
    address_type: Option<AddressType>,
}

impl Target {
    /// Creates a target, rejecting models other than `MELK-OF10`.
    pub fn from_light(light: &CompatibleLight) -> Result<Self, TransportError> {
        if !light.is_tested() {
            return Err(TransportError::UntestedModel {
                model: light.model().to_owned(),
            });
        }
        Ok(Self {
            address: light.address,
            address_type: light.address_type,
        })
    }

    /// Whether a reported address and type identify this target (PRD §6.3).
    #[must_use]
    pub fn matches(&self, address: BDAddr, address_type: Option<AddressType>) -> bool {
        address == self.address
            && match (self.address_type, address_type) {
                (Some(expected), Some(actual)) => expected == actual,
                _ => true,
            }
    }
}

/// Why the transport could not be prepared or a sequence failed.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("model {model} is untested; only MELK-OF10 is supported")]
    UntestedModel { model: String },
    #[error("no Bluetooth adapter is available")]
    NoAdapter,
    #[error("no peripheral matches the explicit target")]
    TargetNotFound,
    #[error("{stage}: {source}")]
    Backend {
        stage: &'static str,
        #[source]
        source: btleplug::Error,
    },
    #[error("the light does not expose characteristic {COMMAND_CHARACTERISTIC_UUID}")]
    MissingCharacteristic,
    #[error("characteristic {COMMAND_CHARACTERISTIC_UUID} does not support write without response")]
    WriteWithoutResponseUnsupported,
    #[error("invalid wanted state: {0}")]
    Plan(#[from] EncodeError),
    #[error("write failed at step {step}: {source}")]
    Write {
        step: usize,
        #[source]
        source: btleplug::Error,
    },
}

/// Result of running one planned sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceOutcome {
    Completed,
    Interrupted {
        planned_version: u64,
        current_version: u64,
    },
}

/// A connected command sink writing raw command bytes without response.
pub trait CommandLink {
    fn write_without_response<'a>(
        &'a mut self,
        bytes: &'a [u8],
    ) -> TransportFuture<'a, Result<(), btleplug::Error>>;
}

/// Time and wanted-state version source used while executing a sequence.
pub trait ExecutionEnv {
    fn version(&self) -> u64;
    fn delay(&mut self, duration: Duration) -> TransportFuture<'_, ()>;
}

/// Validates and returns characteristic `fff3`, requiring write without response.
pub fn select_command_characteristic(
    characteristics: &BTreeSet<Characteristic>,
) -> Result<Characteristic, TransportError> {
    let uuid = uuid_from_u16(COMMAND_CHARACTERISTIC_SHORT_UUID);
    let characteristic = characteristics
        .iter()
        .find(|characteristic| characteristic.uuid == uuid)
        .ok_or(TransportError::MissingCharacteristic)?;
    if !characteristic
        .properties
        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE)
    {
        return Err(TransportError::WriteWithoutResponseUnsupported);
    }
    Ok(characteristic.clone())
}

/// A real `btleplug` connection to one validated MELK-OF10 target.
pub struct ConnectedLight {
    peripheral: Peripheral,
    characteristic: Characteristic,
}

impl ConnectedLight {
    /// Opens the explicit target and validates `fff3`; never scans or pairs.
    /// The connection is closed if service discovery or validation fails.
    pub async fn open(target: &Target) -> Result<Self, TransportError> {
        let manager = Manager::new()
            .await
            .map_err(|e| err("open Bluetooth manager", e))?;
        let adapters = manager
            .adapters()
            .await
            .map_err(|e| err("list Bluetooth adapters", e))?;
        let adapter = adapters
            .into_iter()
            .next()
            .ok_or(TransportError::NoAdapter)?;
        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|e| err("list Bluetooth peripherals", e))?;
        let mut selected = None;
        for peripheral in peripherals {
            if peripheral.address() != target.address {
                continue;
            }
            let properties = peripheral
                .properties()
                .await
                .map_err(|e| err("read peripheral properties", e))?;
            let reported_type = properties.and_then(|properties| properties.address_type);
            if target.matches(peripheral.address(), reported_type) {
                selected = Some(peripheral);
                break;
            }
        }
        let peripheral = selected.ok_or(TransportError::TargetNotFound)?;
        peripheral
            .connect()
            .await
            .map_err(|e| err("connect to the light", e))?;
        let result = match peripheral.discover_services().await {
            Ok(()) => select_command_characteristic(&peripheral.characteristics()),
            Err(source) => Err(err("discover GATT services", source)),
        };
        match result {
            Ok(characteristic) => Ok(Self {
                peripheral,
                characteristic,
            }),
            Err(error) => {
                let _ = peripheral.disconnect().await;
                Err(error)
            }
        }
    }
}

impl CommandLink for ConnectedLight {
    fn write_without_response<'a>(
        &'a mut self,
        bytes: &'a [u8],
    ) -> TransportFuture<'a, Result<(), btleplug::Error>> {
        Box::pin(async move {
            self.peripheral
                .write(&self.characteristic, bytes, WriteType::WithoutResponse)
                .await
        })
    }
}

/// Executes core-planned sequences with timing and version gating.
/// After a stale version or write error the next `apply` is a full replay.
pub struct Executor<'a, L: CommandLink, E: ExecutionEnv> {
    link: &'a mut L,
    env: &'a mut E,
    known: LightState,
}

impl<'a, L: CommandLink, E: ExecutionEnv> Executor<'a, L, E> {
    /// Starts with an unknown light state.
    pub fn new(link: &'a mut L, env: &'a mut E) -> Self {
        Self {
            link,
            env,
            known: LightState::Unknown,
        }
    }

    /// Last state completed by this executor, or [`LightState::Unknown`].
    #[must_use]
    pub fn state(&self) -> LightState {
        self.known
    }

    /// Plans and runs a transition from the last completed state.
    pub async fn apply(&mut self, wanted: WantedState) -> Result<SequenceOutcome, TransportError> {
        let steps = plan_transition(self.known, wanted)?;
        self.execute(wanted, steps).await
    }

    /// Plans and runs the connection sequence, including init when requested.
    pub async fn connect(
        &mut self,
        wanted: WantedState,
        needs_init: bool,
    ) -> Result<SequenceOutcome, TransportError> {
        let steps = plan_connect(wanted, needs_init)?;
        self.execute(wanted, steps).await
    }

    async fn execute(
        &mut self,
        wanted: WantedState,
        steps: Vec<Step>,
    ) -> Result<SequenceOutcome, TransportError> {
        let planned_version = self.env.version();
        for (step_index, step) in steps.into_iter().enumerate() {
            self.env.delay(step.delay_before).await;
            if let Some(outcome) = self.stale_interruption(planned_version) {
                return Ok(outcome);
            }
            let bytes = match encode(step.command) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.known = LightState::Unknown;
                    return Err(TransportError::Plan(error));
                }
            };
            self.known = LightState::Unknown;
            if let Err(source) = self.link.write_without_response(&bytes).await {
                return Err(TransportError::Write {
                    step: step_index,
                    source,
                });
            }
            if let Some(outcome) = self.stale_interruption(planned_version) {
                return Ok(outcome);
            }
        }
        self.known = state_of(wanted);
        Ok(SequenceOutcome::Completed)
    }

    fn stale_interruption(&mut self, planned_version: u64) -> Option<SequenceOutcome> {
        let current_version = self.env.version();
        if current_version == planned_version {
            return None;
        }
        self.known = LightState::Unknown;
        Some(SequenceOutcome::Interrupted {
            planned_version,
            current_version,
        })
    }
}

fn state_of(wanted: WantedState) -> LightState {
    match wanted {
        WantedState::Off => LightState::Off,
        WantedState::Color(red, green, blue) => LightState::Color(red, green, blue),
        WantedState::Effect(effect, brightness, speed) => {
            LightState::Effect(effect, brightness, speed)
        }
    }
}

/// Production environment using tokio delays and an atomic wanted-state version.
pub struct RuntimeEnv<'a>(&'a AtomicU64);

impl<'a> RuntimeEnv<'a> {
    /// Reads the wanted-state version from `version`.
    #[must_use]
    pub fn new(version: &'a AtomicU64) -> Self {
        Self(version)
    }
}

impl ExecutionEnv for RuntimeEnv<'_> {
    fn version(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    fn delay(&mut self, duration: Duration) -> TransportFuture<'_, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

fn err(stage: &'static str, source: btleplug::Error) -> TransportError {
    TransportError::Backend { stage, source }
}
