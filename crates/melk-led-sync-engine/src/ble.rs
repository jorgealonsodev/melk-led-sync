use std::sync::atomic::AtomicU64;
use std::time::Duration;

use btleplug::api::{AddressType, BDAddr};
use melk_led_sync_ble::transport::{ConnectedLight, Executor, RuntimeEnv, Target, TransportError};
use melk_led_sync_ble::{CompatibleLight, discover};
use melk_led_sync_core::sequence::WantedState;

use crate::engine::{AddressKind, Backend, BackendError, ScannedLight};
use crate::{BLE_APPLY_TIMEOUT, EngineError};

/// Real `btleplug` adapter with a bounded two-worker Tokio runtime.
pub struct BleBackend {
    runtime: tokio::runtime::Runtime,
}

impl BleBackend {
    /// Starts the runtime used by scan and write operations.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Runtime`] if the runtime cannot be created.
    pub fn new() -> Result<Self, EngineError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(EngineError::Runtime)?;
        Ok(Self { runtime })
    }
}

impl Backend for BleBackend {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<ScannedLight>, BackendError> {
        let lights = self
            .runtime
            .block_on(discover(timeout))
            .map_err(|_| BackendError::Unavailable)?;
        Ok(lights
            .into_iter()
            .map(|light| {
                let tested = light.is_tested();
                ScannedLight {
                    name: light.name,
                    address: light.address.to_string(),
                    address_type: light.address_type.map(kind),
                    rssi: light.rssi,
                    tested,
                }
            })
            .collect())
    }

    fn apply(&mut self, target: &ScannedLight, wanted: WantedState) -> Result<(), BackendError> {
        let address: BDAddr = target.address.parse().map_err(|_| BackendError::NotFound)?;
        let light = CompatibleLight {
            name: target.name.clone(),
            address,
            address_type: target.address_type.map(bt_type),
            rssi: target.rssi,
        };
        let target = Target::from_light(&light).map_err(map_transport)?;
        let version = AtomicU64::new(0);
        let operation = async {
            let mut light = ConnectedLight::open(&target).await?;
            let mut env = RuntimeEnv::new(&version);
            let mut executor = Executor::new(&mut light, &mut env);
            executor.apply(wanted).await?;
            Ok::<(), TransportError>(())
        };
        match self
            .runtime
            .block_on(tokio::time::timeout(BLE_APPLY_TIMEOUT, operation))
        {
            Err(_) => Err(BackendError::Uncertain),
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(map_transport(error)),
        }
    }
}

fn kind(kind: AddressType) -> AddressKind {
    match kind {
        AddressType::Public => AddressKind::Public,
        AddressType::Random => AddressKind::Random,
    }
}

fn bt_type(kind: AddressKind) -> AddressType {
    match kind {
        AddressKind::Public => AddressType::Public,
        AddressKind::Random => AddressType::Random,
    }
}

fn map_transport(error: TransportError) -> BackendError {
    match error {
        TransportError::TargetNotFound | TransportError::UntestedModel { .. } => {
            BackendError::NotFound
        }
        TransportError::Write { .. } => BackendError::Uncertain,
        _ => BackendError::Unavailable,
    }
}
