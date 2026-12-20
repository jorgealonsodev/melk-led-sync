use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use btleplug::api::bleuuid::uuid_from_u16;
use btleplug::api::{AddressType, BDAddr, CharPropFlags, Characteristic};
use melk_led_sync_ble::CompatibleLight;
use melk_led_sync_ble::transport::{
    COMMAND_CHARACTERISTIC_UUID, CommandLink, ExecutionEnv, Executor, RuntimeEnv, SequenceOutcome,
    Target, TransportError, TransportFuture, select_command_characteristic,
};
use melk_led_sync_core::melk_of10::{Command, encode};
use melk_led_sync_core::sequence::{LightState, WantedState};

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn light(name: &str, address: [u8; 6], kind: Option<AddressType>) -> CompatibleLight {
    CompatibleLight {
        name: name.to_owned(),
        address: address.into(),
        address_type: kind,
        rssi: Some(-40),
    }
}

fn cmd_bytes(commands: &[Command]) -> Vec<Vec<u8>> {
    commands
        .iter()
        .map(|&command| encode(command).expect("command encodes"))
        .collect()
}

fn characteristic(uuid: u16, properties: CharPropFlags) -> Characteristic {
    Characteristic {
        uuid: uuid_from_u16(uuid),
        service_uuid: uuid_from_u16(0xfff0),
        properties,
        descriptors: BTreeSet::new(),
    }
}

#[derive(Default)]
struct FakeEnv {
    version: Arc<AtomicU64>,
    bump_at_delay: Option<usize>,
    delays: Vec<Duration>,
}

impl FakeEnv {
    fn new(version: u64) -> Self {
        Self {
            version: Arc::new(AtomicU64::new(version)),
            ..Self::default()
        }
    }

    fn version_handle(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.version)
    }
}

impl ExecutionEnv for FakeEnv {
    fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    fn delay(&mut self, duration: Duration) -> TransportFuture<'_, ()> {
        let index = self.delays.len();
        self.delays.push(duration);
        if self.bump_at_delay == Some(index) {
            let _ = self.version.fetch_add(1, Ordering::AcqRel);
        }
        Box::pin(async {})
    }
}

#[derive(Default)]
struct FakeLink {
    writes: Vec<Vec<u8>>,
    attempts: usize,
    fail_at: Option<usize>,
    pending_at: Option<usize>,
    bump_at: Option<(usize, Arc<AtomicU64>)>,
}

impl CommandLink for FakeLink {
    fn write_without_response<'a>(
        &'a mut self,
        bytes: &'a [u8],
    ) -> TransportFuture<'a, Result<(), btleplug::Error>> {
        let attempt = self.attempts;
        self.attempts += 1;
        if self.fail_at == Some(attempt) {
            self.fail_at = None;
            return Box::pin(async {
                Err(btleplug::Error::RuntimeError("write failed".to_owned()))
            });
        }
        self.writes.push(bytes.to_vec());
        if self.pending_at == Some(attempt) {
            self.pending_at = None;
            return Box::pin(std::future::pending());
        }
        let bump = self
            .bump_at
            .as_ref()
            .filter(|(at, _)| *at == attempt)
            .map(|(_, version)| Arc::clone(version));
        if let Some(version) = bump {
            return Box::pin(async move {
                let _ = version.fetch_add(1, Ordering::AcqRel);
                Ok(())
            });
        }
        Box::pin(async { Ok(()) })
    }
}

fn effect() -> WantedState {
    WantedState::Effect(61, 70, 40)
}

fn color(red: u8, green: u8, blue: u8) -> Command {
    Command::Color { red, green, blue }
}

#[test]
fn target_requires_tested_of10_and_matches_address_and_type() {
    let address: BDAddr = [1, 2, 3, 4, 5, 6].into();
    let tested = light(
        "MELK-OF10   4A2F",
        [1, 2, 3, 4, 5, 6],
        Some(AddressType::Public),
    );
    let target = Target::from_light(&tested).expect("tested model accepted");
    assert!(target.matches(address, Some(AddressType::Public)));
    assert!(target.matches(address, None));
    assert!(!target.matches(address, Some(AddressType::Random)));
    assert!(!target.matches([9, 2, 3, 4, 5, 6].into(), Some(AddressType::Public)));
    for name in ["MELK-OF21   9C01", "ELK-BLEDOM"] {
        let untested = light(name, [1; 6], Some(AddressType::Public));
        let error = Target::from_light(&untested).expect_err("untested model rejected");
        assert!(matches!(error, TransportError::UntestedModel { .. }));
        assert!(error.to_string().contains(untested.model()));
    }
}

#[test]
fn command_characteristic_requires_write_without_response() {
    assert_eq!(
        uuid_from_u16(0xfff3).to_string(),
        COMMAND_CHARACTERISTIC_UUID
    );
    let writable = BTreeSet::from([
        characteristic(0xfff1, CharPropFlags::READ),
        characteristic(
            0xfff3,
            CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE,
        ),
    ]);
    let selected = select_command_characteristic(&writable).expect("validated characteristic");
    assert_eq!(selected.uuid, uuid_from_u16(0xfff3));

    let wrong_uuid = BTreeSet::from([characteristic(
        0xfff4,
        CharPropFlags::WRITE_WITHOUT_RESPONSE,
    )]);
    let error = select_command_characteristic(&wrong_uuid).expect_err("missing fff3 rejected");
    assert!(matches!(error, TransportError::MissingCharacteristic));
    assert!(error.to_string().contains("does not expose characteristic"));
    assert!(error.to_string().contains(COMMAND_CHARACTERISTIC_UUID));
    let acknowledged = BTreeSet::from([characteristic(0xfff3, CharPropFlags::WRITE)]);
    let error = select_command_characteristic(&acknowledged).expect_err("acknowledged rejected");
    assert!(matches!(
        error,
        TransportError::WriteWithoutResponseUnsupported
    ));
    assert!(
        error
            .to_string()
            .contains("does not support write without response")
    );
}

#[tokio::test]
async fn apply_runs_planned_sequence_then_transitions_incrementally() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let color = WantedState::Color(0x12, 0x34, 0x56);
        let outcome = executor.apply(color).await.expect("full color");
        assert_eq!(outcome, SequenceOutcome::Completed);
        assert_eq!(executor.state(), LightState::Color(0x12, 0x34, 0x56));
        assert_eq!(
            executor.apply(color).await.expect("no-op"),
            SequenceOutcome::Completed
        );
        let changed = WantedState::Color(0, 150, 255);
        assert_eq!(
            executor.apply(changed).await.expect("change"),
            SequenceOutcome::Completed
        );
        assert_eq!(executor.state(), LightState::Color(0, 150, 255));
    }
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            color(0x12, 0x34, 0x56),
            Command::Brightness { percent: 100 },
            color(0, 150, 255),
        ])
    );
    assert_eq!(env.delays, [ms(0), ms(150), ms(150), ms(0)]);
}

#[tokio::test]
async fn connect_uses_init_only_when_needed_and_keeps_effect_speed_delay() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(4);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let outcome = executor
            .connect(effect(), true)
            .await
            .expect("init connect");
        assert_eq!(outcome, SequenceOutcome::Completed);
        assert_eq!(executor.state(), LightState::Effect(61, 70, 40));
    }
    assert_eq!(
        env.delays,
        [ms(0), ms(150), ms(150), ms(150), ms(150), ms(300)]
    );
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::Init1,
            Command::Init2,
            Command::PowerOn,
            Command::Brightness { percent: 70 },
            Command::StartEffect { effect: 61 },
            Command::EffectSpeed { percent: 40 },
        ])
    );
    let mut plain_link = FakeLink::default();
    let mut plain_env = FakeEnv::new(5);
    {
        let mut plain = Executor::new(&mut plain_link, &mut plain_env);
        plain.connect(effect(), false).await.expect("plain connect");
    }
    assert_eq!(
        plain_link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            Command::Brightness { percent: 70 },
            Command::StartEffect { effect: 61 },
            Command::EffectSpeed { percent: 40 },
        ])
    );
    assert_eq!(plain_env.delays, [ms(0), ms(150), ms(150), ms(300)]);
}

#[tokio::test]
async fn version_change_after_delay_interrupts_write_and_next_is_full_replay() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    env.bump_at_delay = Some(1);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let outcome = executor.apply(effect()).await.expect("interruption");
        assert_eq!(
            outcome,
            SequenceOutcome::Interrupted {
                planned_version: 1,
                current_version: 2
            }
        );
        assert_eq!(executor.state(), LightState::Unknown);
        assert_eq!(
            executor.apply(effect()).await.expect("replay"),
            SequenceOutcome::Completed
        );
        assert_eq!(executor.state(), LightState::Effect(61, 70, 40));
    }
    assert_eq!(
        env.delays,
        [ms(0), ms(150), ms(0), ms(150), ms(150), ms(300)]
    );
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            Command::PowerOn,
            Command::Brightness { percent: 70 },
            Command::StartEffect { effect: 61 },
            Command::EffectSpeed { percent: 40 },
        ])
    );
}

#[tokio::test]
async fn version_change_during_first_delay_writes_nothing() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    env.bump_at_delay = Some(0);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let outcome = executor.apply(WantedState::Off).await.expect("interrupted");
        assert_eq!(
            outcome,
            SequenceOutcome::Interrupted {
                planned_version: 1,
                current_version: 2
            }
        );
        assert_eq!(executor.state(), LightState::Unknown);
    }
    assert_eq!(env.delays, [ms(0)]);
    assert!(link.writes.is_empty());
    assert_eq!(link.attempts, 0);
}

#[tokio::test]
async fn write_error_stops_without_retry_and_next_apply_replays_full() {
    let mut link = FakeLink {
        fail_at: Some(1),
        ..FakeLink::default()
    };
    let mut env = FakeEnv::new(9);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let wanted = WantedState::Color(1, 2, 3);
        let error = executor.apply(wanted).await.expect_err("write error");
        assert!(matches!(error, TransportError::Write { step: 1, .. }));
        assert!(error.to_string().starts_with("write failed at step 1"));
        assert_eq!(executor.state(), LightState::Unknown);
        assert_eq!(
            executor.apply(wanted).await.expect("replay"),
            SequenceOutcome::Completed
        );
        assert_eq!(executor.state(), LightState::Color(1, 2, 3));
    }
    assert_eq!(env.delays, [ms(0), ms(150), ms(0), ms(150), ms(150)]);
    assert_eq!(link.attempts, 5);
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            Command::PowerOn,
            color(1, 2, 3),
            Command::Brightness { percent: 100 },
        ])
    );
}

#[tokio::test]
async fn invalid_wanted_state_is_rejected_without_side_effects() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        executor
            .apply(WantedState::Color(9, 8, 7))
            .await
            .expect("initial color");
        let error = executor
            .apply(WantedState::Effect(0, 50, 50))
            .await
            .expect_err("invalid");
        assert!(matches!(error, TransportError::Plan(_)));
        assert_eq!(
            error.to_string(),
            "invalid wanted state: effect number 0 is outside 1..=220"
        );
        assert_eq!(executor.state(), LightState::Color(9, 8, 7));
    }
    assert_eq!(link.writes.len(), 3);
    assert_eq!(link.attempts, 3);
    assert_eq!(env.delays, [ms(0), ms(150), ms(150)]);
}

#[tokio::test]
async fn version_bump_during_final_write_interrupts_and_next_apply_replays_full() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    link.bump_at = Some((2, env.version_handle()));
    {
        let mut executor = Executor::new(&mut link, &mut env);
        let color = WantedState::Color(1, 2, 3);
        let outcome = executor
            .apply(color)
            .await
            .expect("final write interrupted");
        assert_eq!(
            outcome,
            SequenceOutcome::Interrupted {
                planned_version: 1,
                current_version: 2
            }
        );
        assert_eq!(executor.state(), LightState::Unknown);
        let outcome = executor.apply(color).await.expect("full replay");
        assert_eq!(outcome, SequenceOutcome::Completed);
        assert_eq!(executor.state(), LightState::Color(1, 2, 3));
    }
    assert_eq!(
        env.delays,
        [ms(0), ms(150), ms(150), ms(0), ms(150), ms(150)]
    );
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            color(1, 2, 3),
            Command::Brightness { percent: 100 },
            Command::PowerOn,
            color(1, 2, 3),
            Command::Brightness { percent: 100 },
        ])
    );
}

#[tokio::test]
async fn cancelled_write_keeps_state_unknown_and_next_apply_replays_full() {
    let mut link = FakeLink::default();
    let mut env = FakeEnv::new(1);
    link.pending_at = Some(3);
    {
        let mut executor = Executor::new(&mut link, &mut env);
        executor
            .apply(WantedState::Color(1, 2, 3))
            .await
            .expect("initial color");
        {
            let mut future = Box::pin(executor.apply(WantedState::Color(4, 5, 6)));
            tokio::select! {
                biased;
                result = &mut future => panic!("pending write completed: {result:?}"),
                _ = tokio::task::yield_now() => {}
            }
        }
        assert_eq!(executor.state(), LightState::Unknown);
        let outcome = executor
            .apply(WantedState::Color(4, 5, 6))
            .await
            .expect("full replay");
        assert_eq!(outcome, SequenceOutcome::Completed);
        assert_eq!(executor.state(), LightState::Color(4, 5, 6));
    }
    assert_eq!(
        env.delays,
        [ms(0), ms(150), ms(150), ms(0), ms(0), ms(150), ms(150)]
    );
    assert_eq!(
        link.writes,
        cmd_bytes(&[
            Command::PowerOn,
            color(1, 2, 3),
            Command::Brightness { percent: 100 },
            color(4, 5, 6),
            Command::PowerOn,
            color(4, 5, 6),
            Command::Brightness { percent: 100 },
        ])
    );
}

#[tokio::test]
async fn runtime_env_reads_version_and_waits() {
    let version = AtomicU64::new(7);
    let mut env = RuntimeEnv::new(&version);
    assert_eq!(env.version(), 7);
    version.store(8, Ordering::Release);
    env.delay(ms(0)).await;
    assert_eq!(env.version(), 8);
}
