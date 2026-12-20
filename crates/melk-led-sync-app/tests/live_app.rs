use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use melk_led_sync_engine::{
    AddressKind, Backend, BackendError, EngineError, ScannedLight, WantedState, serve,
};
use melk_led_sync_ipc::{Client, Request, Response, State};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const APP: &str = env!("CARGO_BIN_EXE_melk-led-sync-app");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("mls-app-{}-{n}", std::process::id()));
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
    scan_calls: usize,
}

struct FakeBackend(Arc<Mutex<FakeShared>>);

impl Backend for FakeBackend {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<ScannedLight>, BackendError> {
        let mut shared = self.0.lock().expect("lock");
        shared.scan_calls += 1;
        Ok(shared.scans.clone())
    }

    fn apply(&mut self, target: &ScannedLight, wanted: WantedState) -> Result<(), BackendError> {
        let mut shared = self.0.lock().expect("lock");
        shared.applied.push((target.address.clone(), wanted));
        Ok(())
    }
}

fn wait_for_socket(root: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let socket = root.join("melk-led-sync").join("control.sock");
        if socket.exists() {
            return;
        }
        assert!(Instant::now() < deadline, "engine socket did not appear");
        thread::sleep(Duration::from_millis(20));
    }
}

fn connect_without_start(root: &Path) -> Result<Client, melk_led_sync_ipc::IpcError> {
    Client::connect_with(
        root,
        Duration::from_secs(2),
        Duration::from_millis(100),
        || Err(std::io::Error::other("engine must already be running")),
    )
}

fn start_fake_engine(
    root: &Path,
    scans: Vec<ScannedLight>,
) -> (Arc<Mutex<FakeShared>>, JoinHandle<Result<(), EngineError>>) {
    let shared = Arc::new(Mutex::new(FakeShared {
        scans,
        ..FakeShared::default()
    }));
    let backend = FakeBackend(Arc::clone(&shared));
    let serve_root = root.to_path_buf();
    let serving = thread::spawn(move || serve(&serve_root, backend));
    wait_for_socket(root);
    (shared, serving)
}

fn stop_fake_engine(root: &Path, serving: JoinHandle<Result<(), EngineError>>) {
    let mut client = connect_without_start(root).expect("connect for quit");
    assert_eq!(
        client.request(&Request::Quit).expect("quit"),
        Response::Accepted
    );
    serving.join().expect("serve thread").expect("serve");
}

#[test]
fn background_mode_serves_isolated_ipc_and_quits() {
    let scratch = Scratch::new();
    let mut child = Command::new(APP)
        .arg("--background")
        .env("XDG_RUNTIME_DIR", scratch.root())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn background app");
    wait_for_socket(scratch.root());
    let mut client = connect_without_start(scratch.root()).expect("connect to background app");
    assert_eq!(
        client.request(&Request::GetState).expect("state"),
        Response::State(State {
            paused: false,
            lights: vec![],
        })
    );
    assert_eq!(
        client.request(&Request::Quit).expect("quit"),
        Response::Accepted
    );
    drop(client);
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = child.try_wait().expect("try wait") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("background app did not stop after Quit");
        }
        thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "background exit status: {status}");
}

#[test]
fn live_window_renders_under_xvfb_with_fake_engine_and_never_scans_or_writes() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let (shared, serving) = start_fake_engine(
        root,
        vec![ScannedLight {
            name: "MELK-OF10".into(),
            address: "AA:AA:AA:AA:AA:01".into(),
            address_type: Some(AddressKind::Public),
            rssi: Some(-40),
            tested: true,
        }],
    );
    let script_path = root.join("screenshot-check.sh");
    let shot = root.join("live.png");
    let log = root.join("app.log");
    let xvfb_log = root.join("xvfb.log");
    fs::write(
        &script_path,
        r#"#!/usr/bin/env bash
set -euo pipefail
APP="$1"
SHOT="$2"
LOG="$3"
app_pid=""
cleanup() {
    if [[ -n "$app_pid" ]]; then
        kill "$app_pid" 2>/dev/null || true
        wait "$app_pid" 2>/dev/null || true
    fi
}
trap cleanup EXIT
env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 LIBGL_ALWAYS_SOFTWARE=1 "$APP" >"$LOG" 2>&1 &
app_pid=$!
window_id=""
for _ in $(seq 1 100); do
    if ! kill -0 "$app_pid" 2>/dev/null; then
        echo "live app exited early" >&2
        cat "$LOG" >&2
        exit 1
    fi
    while IFS= read -r candidate; do
        [[ -n "$candidate" ]] || continue
        candidate_pid="$(xdotool getwindowpid "$candidate" 2>/dev/null || true)"
        [[ "$candidate_pid" == "$app_pid" ]] || continue
        map_state="$(xwininfo -id "$candidate" 2>/dev/null |
            awk -F: '/Map State/ { gsub(/^[ \t]+/, "", $2); print $2; exit }' || true)"
        if [[ "$map_state" == "IsViewable" ]]; then
            window_id="$candidate"
            break
        fi
    done < <(xdotool search --onlyvisible --pid "$app_pid" 2>/dev/null || true)
    [[ -n "$window_id" ]] && break
    sleep 0.1
done
if [[ -z "$window_id" ]]; then
    echo "live window for PID $app_pid did not appear" >&2
    cat "$LOG" >&2
    exit 1
fi
sleep 0.5
if ! kill -0 "$app_pid" 2>/dev/null; then
    echo "live app exited before screenshot" >&2
    cat "$LOG" >&2
    exit 1
fi
import -window "$window_id" "$SHOT"
if [[ ! -s "$SHOT" ]]; then
    echo "screenshot missing or empty" >&2
    exit 1
fi
dims="$(identify -format '%w %h %m %k' "$SHOT")"
read -r shot_width shot_height image_type colors <<<"$dims"
if [[ "$image_type" != "PNG" ]] ||
    [[ ! "$shot_width" =~ ^[0-9]+$ ]] || ((shot_width < 720)) ||
    [[ ! "$shot_height" =~ ^[0-9]+$ ]] || ((shot_height < 520)) ||
    [[ ! "$colors" =~ ^[0-9]+$ ]] || ((colors < 16)); then
    echo "screenshot validation failed: $dims" >&2
    exit 1
fi
echo "OK $window_id ${shot_width}x${shot_height} $image_type $colors"
"#,
    )
    .expect("write screenshot script");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o700)).expect("script mode");

    #[allow(
        clippy::suspicious_command_arg_space,
        reason = "xvfb-run -s takes the screen options as one string"
    )]
    let output = Command::new("xvfb-run")
        .arg("-a")
        .arg("-e")
        .arg(&xvfb_log)
        .arg("-s")
        .arg("-screen 0 1280x800x24")
        .arg("bash")
        .arg(&script_path)
        .arg(APP)
        .arg(&shot)
        .arg(&log)
        .env("XDG_RUNTIME_DIR", root)
        .output()
        .expect("run xvfb");
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let app_log = fs::read_to_string(&log).unwrap_or_default();
        let xvfb = fs::read_to_string(&xvfb_log).unwrap_or_default();
        panic!(
            "xvfb screenshot failed: {}\nstdout:\n{stdout}\nstderr:\n{stderr}\napp log:\n{app_log}\nxvfb log:\n{xvfb}",
            output.status
        );
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("OK ") && stdout.contains("PNG"),
        "unexpected xvfb output: {stdout}"
    );
    println!("live screenshot check: {}", stdout.trim());

    {
        let shared = shared.lock().expect("lock");
        assert_eq!(shared.scan_calls, 0, "launch must not scan automatically");
        assert!(shared.applied.is_empty(), "launch must not write");
    }
    stop_fake_engine(root, serving);
}
