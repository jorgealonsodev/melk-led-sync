//! Bounded discovery of compatible lights by advertised name (PRD §7 F2).

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use btleplug::api::{
    AddressType, BDAddr, Central, CentralEvent, Manager as _, Peripheral as _,
    PeripheralProperties, ScanFilter,
};
use btleplug::platform::{Adapter, Manager};

/// Name prefixes accepted as compatible lights (PRD §7 F2).
pub const COMPATIBLE_PREFIXES: [&str; 2] = ["MELK", "ELK-BLE"];
/// The only model whose command set has been verified (PRD §9.1).
pub const TESTED_MODEL: &str = "MELK-OF10";

/// A compatible light observed during one bounded scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibleLight {
    /// Raw advertised name, preserved as observed (including any unit suffix).
    pub name: String,
    /// Bluetooth address; match with `address_type` (PRD §6.3).
    pub address: BDAddr,
    /// Public or random address type when the platform reports it.
    pub address_type: Option<AddressType>,
    /// Most recent RSSI in dBm, or `None` when the platform reported none.
    pub rssi: Option<i16>,
}

impl CompatibleLight {
    /// First whitespace-delimited token of the raw advertised name.
    #[must_use]
    pub fn model(&self) -> &str {
        self.name.split_whitespace().next().unwrap_or_default()
    }

    /// Whether this model has a verified command set.
    #[must_use]
    pub fn is_tested(&self) -> bool {
        self.model() == TESTED_MODEL
    }
}

/// Stage of discovery that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryStage {
    Manager,
    Adapters,
    Events,
    StartScan,
    Scan,
    StopScan,
}

impl fmt::Display for DiscoveryStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Manager => "failed to open Bluetooth manager",
            Self::Adapters => "failed to list Bluetooth adapters",
            Self::Events => "failed to subscribe to Bluetooth scan events",
            Self::StartScan => "failed to start Bluetooth scan",
            Self::Scan => "Bluetooth scan failed",
            Self::StopScan => "failed to stop Bluetooth scan",
        })
    }
}

/// Why a bounded scan could not complete.
#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    /// No Bluetooth adapter is present.
    #[error("no Bluetooth adapter is available")]
    NoAdapter,
    /// A `btleplug` operation failed.
    #[error("{stage}: {source}")]
    Backend {
        stage: DiscoveryStage,
        #[source]
        source: btleplug::Error,
    },
    /// The adapter event stream ended before the scan deadline.
    #[error("Bluetooth scan event stream ended unexpectedly")]
    StreamEnded,
}

fn backend_error(stage: DiscoveryStage, source: btleplug::Error) -> DiscoveryError {
    DiscoveryError::Backend { stage, source }
}

type DeviceKey = (BDAddr, Option<u8>);

#[derive(Default)]
struct Collector {
    devices: BTreeMap<DeviceKey, CompatibleLight>,
}

impl Collector {
    fn observe(&mut self, properties: &PeripheralProperties) {
        let local = properties.local_name.as_deref();
        let advertisement = properties.advertisement_name.as_deref();
        let Some(name) = [local, advertisement].into_iter().flatten().find(|name| {
            COMPATIBLE_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
        }) else {
            return;
        };
        let key = (
            properties.address,
            properties.address_type.map(|kind| kind.num()),
        );
        match self.devices.get_mut(&key) {
            Some(device) => {
                device.name = name.to_owned();
                if properties.rssi.is_some() {
                    device.rssi = properties.rssi;
                }
            }
            None => {
                self.devices.insert(
                    key,
                    CompatibleLight {
                        name: name.to_owned(),
                        address: properties.address,
                        address_type: properties.address_type,
                        rssi: properties.rssi,
                    },
                );
            }
        }
    }
}

type SessionFuture<'a, T> = Pin<Box<dyn Future<Output = btleplug::Result<T>> + Send + 'a>>;

trait ScanSession {
    fn start(&mut self) -> SessionFuture<'_, ()>;
    fn next_properties(&mut self) -> SessionFuture<'_, Option<PeripheralProperties>>;
    fn stop(&mut self) -> SessionFuture<'_, ()>;
}

struct AdapterSession {
    adapter: Adapter,
    events: Pin<Box<dyn futures::Stream<Item = CentralEvent> + Send>>,
}

impl AdapterSession {
    async fn new(adapter: Adapter) -> btleplug::Result<Self> {
        let events = adapter.events().await?;
        Ok(Self { adapter, events })
    }
}

impl ScanSession for AdapterSession {
    fn start(&mut self) -> SessionFuture<'_, ()> {
        Box::pin(async move { self.adapter.start_scan(ScanFilter::default()).await })
    }

    fn next_properties(&mut self) -> SessionFuture<'_, Option<PeripheralProperties>> {
        use futures::StreamExt as _;

        Box::pin(async move {
            while let Some(event) = self.events.next().await {
                let id = match event {
                    CentralEvent::DeviceDiscovered(id)
                    | CentralEvent::DeviceUpdated(id)
                    | CentralEvent::RssiUpdate { id, .. } => id,
                    _ => continue,
                };
                let peripheral = self.adapter.peripheral(&id).await?;
                if let Some(properties) = peripheral.properties().await? {
                    return Ok(Some(properties));
                }
            }
            Ok(None)
        })
    }

    fn stop(&mut self) -> SessionFuture<'_, ()> {
        Box::pin(async move { self.adapter.stop_scan().await })
    }
}

/// Runs one read-only scan bounded by `timeout` and returns compatible lights.
///
/// Only lights whose advertised name starts with [`COMPATIBLE_PREFIXES`] are
/// returned, deduplicated by address and address type. Missing RSSI stays
/// `None` and never erases a previously observed value. Scanning is stopped on
/// timeout and on every error after it started. Nothing is paired, connected,
/// written or powered on.
///
/// # Errors
///
/// Returns [`DiscoveryError::NoAdapter`] when no adapter exists,
/// [`DiscoveryError::Backend`] for `btleplug` failures (including errors while
/// stopping the scan), and [`DiscoveryError::StreamEnded`] if the event stream
/// ends before the deadline.
pub async fn discover(timeout: Duration) -> Result<Vec<CompatibleLight>, DiscoveryError> {
    let manager = Manager::new()
        .await
        .map_err(|error| backend_error(DiscoveryStage::Manager, error))?;
    let adapters = manager
        .adapters()
        .await
        .map_err(|error| backend_error(DiscoveryStage::Adapters, error))?;
    let adapter = adapters
        .into_iter()
        .next()
        .ok_or(DiscoveryError::NoAdapter)?;
    let mut session = AdapterSession::new(adapter)
        .await
        .map_err(|error| backend_error(DiscoveryStage::Events, error))?;
    run_discovery(&mut session, timeout).await
}

async fn run_discovery<S: ScanSession>(
    session: &mut S,
    timeout: Duration,
) -> Result<Vec<CompatibleLight>, DiscoveryError> {
    session
        .start()
        .await
        .map_err(|error| backend_error(DiscoveryStage::StartScan, error))?;
    let mut collector = Collector::default();
    let scan_error = match tokio::time::timeout(timeout, collect(session, &mut collector)).await {
        Ok(Ok(())) => Some(DiscoveryError::StreamEnded),
        Ok(Err(error)) => Some(error),
        Err(_) => None,
    };
    let stop_result = session.stop().await;
    if let Some(error) = scan_error {
        return Err(error);
    }
    stop_result.map_err(|error| backend_error(DiscoveryStage::StopScan, error))?;
    Ok(collector.devices.into_values().collect())
}

async fn collect<S: ScanSession>(
    session: &mut S,
    collector: &mut Collector,
) -> Result<(), DiscoveryError> {
    loop {
        match session
            .next_properties()
            .await
            .map_err(|error| backend_error(DiscoveryStage::Scan, error))?
        {
            Some(properties) => collector.observe(&properties),
            None => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    enum FakeStep {
        Properties(PeripheralProperties),
        Error(btleplug::Error),
        End,
        Pending,
    }

    struct FakeSession {
        steps: VecDeque<FakeStep>,
        fail_start: bool,
        started: bool,
        stopped: bool,
    }

    impl FakeSession {
        fn new(steps: impl IntoIterator<Item = FakeStep>) -> Self {
            Self {
                steps: steps.into_iter().collect(),
                fail_start: false,
                started: false,
                stopped: false,
            }
        }
    }

    impl ScanSession for FakeSession {
        fn start(&mut self) -> SessionFuture<'_, ()> {
            Box::pin(async move {
                self.started = true;
                if self.fail_start {
                    Err(btleplug::Error::NoAdapterAvailable)
                } else {
                    Ok(())
                }
            })
        }

        fn next_properties(&mut self) -> SessionFuture<'_, Option<PeripheralProperties>> {
            Box::pin(async move {
                match self.steps.pop_front().unwrap_or(FakeStep::End) {
                    FakeStep::Properties(properties) => Ok(Some(properties)),
                    FakeStep::Error(error) => Err(error),
                    FakeStep::End => Ok(None),
                    FakeStep::Pending => std::future::pending().await,
                }
            })
        }

        fn stop(&mut self) -> SessionFuture<'_, ()> {
            Box::pin(async move {
                self.stopped = true;
                Ok(())
            })
        }
    }

    fn light(
        address: [u8; 6],
        address_type: Option<AddressType>,
        name: Option<&str>,
        rssi: Option<i16>,
    ) -> PeripheralProperties {
        PeripheralProperties {
            address: address.into(),
            address_type,
            local_name: name.map(str::to_owned),
            rssi,
            ..PeripheralProperties::default()
        }
    }

    fn public(byte: u8, name: Option<&str>, rssi: Option<i16>) -> PeripheralProperties {
        light([byte; 6], Some(AddressType::Public), name, rssi)
    }

    fn names(devices: &[CompatibleLight]) -> Vec<&str> {
        devices.iter().map(|device| device.name.as_str()).collect()
    }

    #[test]
    fn filters_compatible_prefixes_and_marks_models() {
        let mut collector = Collector::default();
        collector.observe(&public(1, Some("MELK-OF10"), Some(-40)));
        collector.observe(&public(2, Some("MELK-OF21"), Some(-55)));
        collector.observe(&public(3, Some("ELK-BLEDOM"), None));
        collector.observe(&public(4, Some("Other"), Some(-20)));
        collector.observe(&public(5, None, Some(-30)));
        let mut advertisement = public(6, None, Some(-70));
        advertisement.advertisement_name = Some("MELK-OF10".to_owned());
        collector.observe(&advertisement);

        let devices: Vec<_> = collector.devices.into_values().collect();
        assert_eq!(
            names(&devices),
            ["MELK-OF10", "MELK-OF21", "ELK-BLEDOM", "MELK-OF10"]
        );
        assert!(devices[0].is_tested());
        assert!(!devices[1].is_tested());
        assert!(!devices[2].is_tested());
        assert!(devices[3].is_tested());
        assert_eq!(devices[0].address, [1; 6].into());
        assert_eq!(devices[0].address_type, Some(AddressType::Public));
        assert_eq!(devices[0].rssi, Some(-40));
        assert_eq!(devices[2].rssi, None);
    }

    #[test]
    fn recognizes_exact_model_token_with_padded_unit_suffixes() {
        let cases = [
            ("MELK-OF10", true, "MELK-OF10"),
            ("MELK-OF10   4A2F", true, "MELK-OF10"),
            ("MELK-OF10\t B7C3", true, "MELK-OF10"),
            ("MELK-OF21   9C01", false, "MELK-OF21"),
            ("MELK-OF100   9C01", false, "MELK-OF100"),
            ("MELK-OF10X   9C01", false, "MELK-OF10X"),
            ("ELK-BLEDOM   9C01", false, "ELK-BLEDOM"),
        ];
        for (raw, tested, model) in cases {
            let mut collector = Collector::default();
            collector.observe(&public(1, Some(raw), Some(-40)));
            let device = collector
                .devices
                .into_values()
                .next()
                .expect("compatible light");
            assert_eq!(device.name, raw, "raw name preserved");
            assert_eq!(device.model(), model, "model token extracted");
            assert_eq!(device.is_tested(), tested, "tested classification");
        }
    }

    #[test]
    fn deduplicates_by_address_and_type_and_preserves_rssi() {
        let mut collector = Collector::default();
        collector.observe(&public(9, Some("MELK-OF10"), Some(-60)));
        collector.observe(&public(9, Some("MELK-OF10"), None));
        collector.observe(&public(9, Some("MELK-OF10"), Some(-50)));
        collector.observe(&light(
            [9; 6],
            Some(AddressType::Random),
            Some("MELK-OF21"),
            None,
        ));

        let devices: Vec<_> = collector.devices.into_values().collect();
        assert_eq!(devices.len(), 2);
        let public = devices
            .iter()
            .find(|device| device.address_type == Some(AddressType::Public))
            .expect("public entry exists");
        let random = devices
            .iter()
            .find(|device| device.address_type == Some(AddressType::Random))
            .expect("random entry exists");
        assert_eq!(public.rssi, Some(-50));
        assert_eq!(random.rssi, None);
    }

    #[tokio::test]
    async fn bounded_scan_returns_observed_devices_and_stops_scan() {
        let mut session = FakeSession::new([
            FakeStep::Properties(public(7, Some("MELK-OF10"), Some(-42))),
            FakeStep::Pending,
        ]);
        let devices = run_discovery(&mut session, Duration::from_millis(10))
            .await
            .expect("bounded scan succeeds");
        assert_eq!(names(&devices), ["MELK-OF10"]);
        assert!(session.started);
        assert!(session.stopped);
    }

    #[tokio::test]
    async fn scan_error_stops_discovery_and_reports_stage() {
        let mut session = FakeSession::new([FakeStep::Error(btleplug::Error::RuntimeError(
            "boom".to_owned(),
        ))]);
        let error = run_discovery(&mut session, Duration::from_secs(1))
            .await
            .expect_err("scan error is returned");
        assert!(matches!(
            error,
            DiscoveryError::Backend {
                stage: DiscoveryStage::Scan,
                ..
            }
        ));
        assert!(session.started);
        assert!(session.stopped);
    }

    #[tokio::test]
    async fn ended_event_stream_is_an_error_and_stops_scan() {
        let mut session = FakeSession::new([]);
        let error = run_discovery(&mut session, Duration::from_secs(1))
            .await
            .expect_err("stream end is an error");
        assert!(matches!(error, DiscoveryError::StreamEnded));
        assert!(session.stopped);
    }

    #[tokio::test]
    async fn start_failure_reports_stage_without_stopping() {
        let mut session = FakeSession::new([]);
        session.fail_start = true;
        let error = run_discovery(&mut session, Duration::from_secs(1))
            .await
            .expect_err("start failure is returned");
        assert!(matches!(
            error,
            DiscoveryError::Backend {
                stage: DiscoveryStage::StartScan,
                ..
            }
        ));
        assert!(session.started);
        assert!(!session.stopped);
    }
}
