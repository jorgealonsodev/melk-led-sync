//! Background engine for melk-led-sync manual control (PRD §§10.4, 12).
//!
//! Generic request logic lives in [`Engine`] and talks to Bluetooth through
//! [`Backend`]; [`BleBackend`] is the real `btleplug` adapter. [`serve`] wires
//! any backend to the private IPC [`Server`] for isolated fake tests, while
//! [`run`] and [`run_at`] start the real engine for `melk-led-sync-app
//! --background` and return after `Request::Quit`.
//!
//! # Client timeouts
//!
//! Synchronous scan and BLE apply requests can outlast the IPC crate default
//! 2 s read timeout: scan is bounded to [`SCAN_TIMEOUT`] and BLE apply to
//! [`BLE_APPLY_TIMEOUT`]. Clients must use `Client::connect_with` with a read
//! timeout of at least [`MIN_CLIENT_TIMEOUT`] and keep the 5 s start deadline.
#![forbid(unsafe_code)]

mod ble;
mod engine;

use std::path::Path;
use std::time::Duration;

use melk_led_sync_ipc::{IpcError, Server, default_runtime_root};
use thiserror::Error;

pub use ble::BleBackend;
pub use engine::{AddressKind, Backend, BackendError, Engine, ScannedLight};
pub use melk_led_sync_core::sequence::WantedState;

/// Bound for one discovery scan (PRD §9.5).
pub const SCAN_TIMEOUT: Duration = Duration::from_secs(5);
/// Bound for opening the light plus its command sequence.
pub const BLE_APPLY_TIMEOUT: Duration = Duration::from_secs(20);
/// Minimum IPC client read timeout covering scan and BLE apply.
pub const MIN_CLIENT_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error("failed to start the Bluetooth runtime: {0}")]
    Runtime(#[source] std::io::Error),
}

/// Starts the real engine on `$XDG_RUNTIME_DIR` until `Request::Quit`.
///
/// # Errors
///
/// Returns [`EngineError`] when the runtime directory, instance lock or socket
/// cannot be prepared, or the Bluetooth runtime cannot start.
pub fn run() -> Result<(), EngineError> {
    let root = default_runtime_root()?;
    run_at(&root)
}

/// Starts the real engine with an explicit runtime root (tests and startup).
///
/// # Errors
///
/// Same as [`run`].
pub fn run_at(runtime_root: &Path) -> Result<(), EngineError> {
    serve(runtime_root, BleBackend::new()?)
}

/// Serves `backend` over the private IPC channel until `Request::Quit`.
///
/// # Errors
///
/// Returns [`EngineError::Ipc`] if the server cannot bind or serve.
pub fn serve<B: Backend + Send + 'static>(
    runtime_root: &Path,
    backend: B,
) -> Result<(), EngineError> {
    let server = Server::bind(runtime_root)?;
    let mut engine = Engine::new(backend);
    server.serve(move |request| engine.handle(request))?;
    Ok(())
}
