use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use melk_led_sync_engine::{
    AddressKind, Backend, BackendError, EngineError, ScannedLight, WantedState, serve,
};
use melk_led_sync_ipc::{Client, ErrorCode, LightInfo, Mode, Request, Response, State, Target};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const A: &str = "AA:AA:AA:AA:AA:01";
const B: &str = "BB:BB:BB:BB:BB:02";
const C: &str = "CC:CC:CC:CC:CC:03";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("mls-engine-{}-{n}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("scratch root");
        Self(root)
    }

    fn root(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct FakeShared {
    scans: Vec<ScannedLight>,
    applied: Vec<(String, WantedState)>,
    calls: usize,
    fail_next: bool,
}

struct FakeBackend(Arc<Mutex<FakeShared>>);

impl Backend for FakeBackend {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<ScannedLight>, BackendError> {
        Ok(self.0.lock().expect("lock").scans.clone())
    }

    fn apply(&mut self, target: &ScannedLight, wanted: WantedState) -> Result<(), BackendError> {
        let mut shared = self.0.lock().expect("lock");
        shared.calls += 1;
        if shared.fail_next {
            shared.fail_next = false;
            return Err(BackendError::Uncertain);
        }
        shared.applied.push((target.address.clone(), wanted));
        Ok(())
    }
}

fn light(address: &str, name: &str, tested: bool) -> ScannedLight {
    ScannedLight {
        name: name.into(),
        address: address.into(),
        address_type: Some(AddressKind::Public),
        rssi: Some(-40),
        tested,
    }
}

struct Harness {
    _scratch: Scratch,
    shared: Arc<Mutex<FakeShared>>,
    client: Client,
    serving: JoinHandle<Result<(), EngineError>>,
}

fn start(scans: Vec<ScannedLight>) -> Harness {
    let scratch = Scratch::new();
    let shared = Arc::new(Mutex::new(FakeShared {
        scans,
        ..FakeShared::default()
    }));
    let backend = FakeBackend(Arc::clone(&shared));
    let root = scratch.root().to_path_buf();
    let serving = thread::spawn(move || serve(&root, backend));
    let client = Client::connect_with(
        scratch.root(),
        Duration::from_secs(2),
        Duration::from_secs(1),
        || Ok(()),
    )
    .expect("connect");
    Harness {
        _scratch: scratch,
        shared,
        client,
        serving,
    }
}

fn finish(mut client: Client, serving: JoinHandle<Result<(), EngineError>>) {
    assert_eq!(
        client.request(&Request::Quit).expect("quit"),
        Response::Accepted
    );
    serving.join().expect("join").expect("serve");
}

fn state(client: &mut Client) -> State {
    match client.request(&Request::GetState).expect("state") {
        Response::State(state) => state,
        other => panic!("expected state, got {other:?}"),
    }
}

fn accept(client: &mut Client, request: &Request) {
    assert_eq!(
        client.request(request).expect("request"),
        Response::Accepted,
        "request {request:?}"
    );
}

fn last_wanted(shared: &Arc<Mutex<FakeShared>>, wanted: WantedState) {
    assert_eq!(
        shared.lock().expect("lock").applied.last(),
        Some(&(A.to_owned(), wanted))
    );
}

#[test]
fn explicit_scanned_supported_target_only_and_no_automatic_writes() {
    let ambiguous = ScannedLight {
        address_type: Some(AddressKind::Random),
        ..light(C, "MELK-OF10", true)
    };
    let Harness {
        _scratch,
        shared,
        mut client,
        serving,
        ..
    } = start(vec![
        light(A, "MELK-OF10", true),
        light(B, "MELK-OF21", false),
        light(C, "MELK-OF10", true),
        ambiguous,
    ]);
    assert_eq!(
        state(&mut client),
        State {
            paused: false,
            lights: vec![],
        }
    );
    let infos = |address: &str, name: &str, tested: bool| LightInfo {
        name: name.into(),
        address: address.into(),
        rssi: Some(-40),
        tested,
    };
    assert_eq!(
        client.request(&Request::Scan).expect("scan"),
        Response::Lights(vec![
            infos(A, "MELK-OF10", true),
            infos(B, "MELK-OF21", false),
            infos(C, "MELK-OF10", true),
            infos(C, "MELK-OF10", true),
        ])
    );
    for (address, code) in [
        (None, ErrorCode::InvalidArgument),
        (Some(B), ErrorCode::InvalidArgument),
        (Some(C), ErrorCode::InvalidArgument),
        (Some("DD:DD:DD:DD:DD:04"), ErrorCode::NotFound),
    ] {
        let target = address.map_or(Target::All, |address| Target::Light(address.into()));
        let request = Request::SetColor(target, "#ff8000".into());
        assert_eq!(
            client.request(&request).expect("reject"),
            Response::Error(code)
        );
    }
    assert_eq!(
        shared.lock().expect("lock").calls,
        0,
        "scan, rejections and state reads never write"
    );
    assert!(state(&mut client).lights.is_empty());

    accept(
        &mut client,
        &Request::SetColor(Target::Light(A.into()), "#ff8000".into()),
    );
    {
        let shared = shared.lock().expect("lock");
        assert_eq!(shared.calls, 1);
        assert_eq!(
            shared.applied,
            vec![(A.into(), WantedState::Color(255, 128, 0))]
        );
    }
    assert_eq!(
        state(&mut client),
        State {
            paused: false,
            lights: vec![melk_led_sync_ipc::LightState {
                address: A.into(),
                alias: None,
                connected: true,
                enabled: true,
                mode: Some(Mode::Fixed("#ff8000".into(), 100)),
            }],
        }
    );
    finish(client, serving);
}

#[test]
fn every_effect_requires_flash_confirmation() {
    let Harness {
        _scratch,
        shared,
        mut client,
        serving,
        ..
    } = start(vec![light(A, "MELK-OF10", true)]);
    let _ = client.request(&Request::Scan).expect("scan");
    for effect in [1, 194] {
        let request = Request::SetEffect(Target::Light(A.into()), effect, 50, 80, false);
        assert_eq!(
            client.request(&request).expect("confirmation"),
            Response::Error(ErrorCode::ConfirmationRequired)
        );
    }
    assert_eq!(shared.lock().expect("lock").calls, 0);
    assert!(state(&mut client).lights.is_empty());

    let light = Target::Light(A.into());
    accept(
        &mut client,
        &Request::SetEffect(light.clone(), 1, 50, 80, true),
    );
    assert_eq!(
        state(&mut client).lights[0].mode,
        Some(Mode::Effect(1, 50, 80))
    );
    accept(
        &mut client,
        &Request::SetEffect(light.clone(), 61, 20, 30, true),
    );
    assert_eq!(
        state(&mut client).lights[0].mode,
        Some(Mode::Effect(61, 20, 30))
    );
    assert_eq!(
        shared.lock().expect("lock").applied,
        vec![
            (A.into(), WantedState::Effect(1, 80, 50)),
            (A.into(), WantedState::Effect(61, 30, 20)),
        ]
    );
    finish(client, serving);
}

#[test]
fn enabled_remembers_mode_and_scales_fixed_brightness() {
    let Harness {
        _scratch,
        shared,
        mut client,
        serving,
        ..
    } = start(vec![light(A, "MELK-OF10", true)]);
    let _ = client.request(&Request::Scan).expect("scan");
    let light = || Target::Light(A.into());

    accept(&mut client, &Request::SetColor(light(), "#ff8040".into()));
    last_wanted(&shared, WantedState::Color(255, 128, 64));
    // 50% of 255 rounds to 128 in the fixed-color mode.
    accept(&mut client, &Request::SetBrightness(light(), 50));
    last_wanted(&shared, WantedState::Color(128, 64, 32));
    assert_eq!(
        state(&mut client).lights[0].mode,
        Some(Mode::Fixed("#ff8040".into(), 50))
    );

    accept(&mut client, &Request::SetEnabled(light(), false));
    last_wanted(&shared, WantedState::Off);
    let off = state(&mut client);
    assert!(!off.lights[0].enabled);
    assert_eq!(off.lights[0].mode, Some(Mode::Fixed("#ff8040".into(), 50)));

    let writes = shared.lock().expect("lock").applied.len();
    accept(&mut client, &Request::SetBrightness(light(), 25));
    assert_eq!(
        shared.lock().expect("lock").applied.len(),
        writes,
        "changing a remembered mode while off does not write"
    );
    let off = state(&mut client);
    assert!(!off.lights[0].enabled);
    assert_eq!(off.lights[0].mode, Some(Mode::Fixed("#ff8040".into(), 25)));

    accept(&mut client, &Request::SetEnabled(light(), true));
    last_wanted(&shared, WantedState::Color(64, 32, 16));
    let on = state(&mut client);
    assert!(on.lights[0].enabled);
    assert_eq!(on.lights[0].mode, Some(Mode::Fixed("#ff8040".into(), 25)));

    accept(&mut client, &Request::SetEffect(light(), 61, 70, 80, true));
    last_wanted(&shared, WantedState::Effect(61, 80, 70));
    accept(&mut client, &Request::SetBrightness(light(), 40));
    last_wanted(&shared, WantedState::Effect(61, 40, 70));
    assert_eq!(
        state(&mut client).lights[0].mode,
        Some(Mode::Effect(61, 70, 40))
    );
    accept(&mut client, &Request::SetEnabled(light(), false));
    accept(&mut client, &Request::SetEnabled(light(), true));
    last_wanted(&shared, WantedState::Effect(61, 40, 70));
    finish(client, serving);
}

#[test]
fn uncertain_write_is_not_retried_and_keeps_committed_state() {
    let Harness {
        _scratch,
        shared,
        mut client,
        serving,
        ..
    } = start(vec![light(A, "MELK-OF10", true)]);
    let _ = client.request(&Request::Scan).expect("scan");
    let light = || Target::Light(A.into());
    shared.lock().expect("lock").fail_next = true;
    let request = Request::SetColor(light(), "#ff8040".into());
    assert_eq!(
        client.request(&request).expect("uncertain"),
        Response::Error(ErrorCode::BluetoothUnavailable)
    );
    {
        let shared = shared.lock().expect("lock");
        assert_eq!(
            shared.calls, 1,
            "no automatic retry after an uncertain write"
        );
        assert!(shared.applied.is_empty());
    }
    let failed = state(&mut client);
    assert_eq!(failed.lights.len(), 1, "explicit link stays selected");
    assert!(failed.lights[0].enabled);
    assert!(!failed.lights[0].connected);
    assert_eq!(failed.lights[0].mode, None);

    accept(&mut client, &Request::SetColor(light(), "#ff8040".into()));
    assert_eq!(shared.lock().expect("lock").calls, 2);
    shared.lock().expect("lock").fail_next = true;
    let request = Request::SetEnabled(light(), false);
    assert_eq!(
        client.request(&request).expect("uncertain"),
        Response::Error(ErrorCode::BluetoothUnavailable)
    );
    assert_eq!(shared.lock().expect("lock").calls, 3);
    let kept = state(&mut client);
    assert!(kept.lights[0].enabled);
    assert!(!kept.lights[0].connected);
    assert_eq!(
        kept.lights[0].mode,
        Some(Mode::Fixed("#ff8040".into(), 100))
    );

    accept(&mut client, &Request::SetEnabled(light(), false));
    assert_eq!(shared.lock().expect("lock").calls, 4);
    assert!(!state(&mut client).lights[0].enabled);
    finish(client, serving);
}
