use std::cell::Cell;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use melk_led_sync_ipc::{
    Client, ErrorCode, IpcError, LightInfo, LightState, MAX_MESSAGE_BYTES, Mode, PROTOCOL_VERSION,
    Request, Response, Server, State, Target, may_flash, runtime_dir,
};
use serde::Serialize;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("mls-ipc-{}-{n}", std::process::id()));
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

fn fake(request: Request) -> Result<Response, ErrorCode> {
    Ok(match request {
        Request::Scan => Response::Lights(vec![LightInfo {
            name: "MELK-OF10".into(),
            address: "AA:BB".into(),
            rssi: Some(-40),
            tested: true,
        }]),
        Request::GetState => Response::State(State {
            paused: false,
            lights: vec![LightState {
                address: "AA:BB".into(),
                alias: Some("Left".into()),
                connected: true,
                enabled: true,
                mode: Some(Mode::Fixed("#ff8800".into(), 80)),
            }],
        }),
        Request::SetEffect(_, 7, _, _, _) => return Err(ErrorCode::Conflict),
        _ => Response::Accepted,
    })
}

fn sock(scratch: &Scratch) -> PathBuf {
    runtime_dir(scratch.root())
        .expect("dir")
        .join("control.sock")
}

fn raw(path: &Path) -> (UnixStream, BufReader<UnixStream>) {
    let stream = UnixStream::connect(path).expect("raw connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    let reader = BufReader::new(stream.try_clone().expect("clone"));
    (stream, reader)
}

fn send(stream: &mut UnixStream, message: &impl Serialize) {
    let mut bytes = serde_json::to_vec(message).expect("serialize");
    bytes.push(b'\n');
    stream.write_all(&bytes).expect("write");
}

fn closed(stream: &mut UnixStream) -> bool {
    let mut byte = [0u8; 1];
    match stream.read(&mut byte) {
        Ok(0) => true,
        Err(error) => matches!(
            error.kind(),
            std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::BrokenPipe
        ),
        Ok(_) => false,
    }
}

fn await_serve(handle: thread::JoinHandle<Result<(), IpcError>>) -> Result<(), IpcError> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(handle.join().expect("serve thread"));
    });
    rx.recv_timeout(Duration::from_secs(1))
        .expect("serve stopped promptly")
}

#[test]
fn messages_validation_and_private_dir() {
    let color = Request::SetColor(Target::Light("AA:BB:CC:DD:EE:01".into()), "#c8501e".into());
    let json = serde_json::to_string(&color).expect("json");
    assert!(json.contains("\"set_color\""));
    assert_eq!(
        serde_json::from_str::<Request>(&json).expect("parse"),
        color
    );
    assert_eq!(color.validate(), Ok(()));
    let invalid = |req: Request| assert_eq!(req.validate(), Err(ErrorCode::InvalidArgument));
    invalid(Request::SetColor(Target::All, "orange".into()));
    invalid(Request::SetBrightness(Target::All, 101));
    invalid(Request::SetEffect(Target::All, 1, 50, 101, true));
    invalid(Request::SetEffect(Target::All, 0, 50, 50, true));
    invalid(Request::SetEnabled(Target::Light(" ".into()), true));
    assert!(!may_flash(1));
    assert!(may_flash(194));
    assert_eq!(
        Request::SetEffect(Target::All, 194, 50, 50, false).validate(),
        Err(ErrorCode::ConfirmationRequired)
    );
    assert_eq!(
        Request::SetEffect(Target::All, 194, 50, 50, true).validate(),
        Ok(())
    );
    let state = Response::State(State {
        paused: false,
        lights: vec![],
    });
    let encoded = serde_json::to_string(&state).expect("state");
    assert_eq!(
        serde_json::from_str::<Response>(&encoded).expect("parse"),
        state
    );
    let scratch = Scratch::new();
    let dir = runtime_dir(scratch.root()).expect("runtime dir");
    assert_eq!(
        fs::symlink_metadata(&dir).expect("meta").mode() & 0o777,
        0o700
    );
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod");
    assert!(matches!(
        runtime_dir(scratch.root()),
        Err(IpcError::InsecureRuntimeDir)
    ));
}

#[test]
fn server_single_instance_commands_and_handler_errors() {
    let scratch = Scratch::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let server = Server::bind(scratch.root()).expect("bind");
    let socket = server.socket_path().to_path_buf();
    assert!(matches!(
        Server::bind(scratch.root()),
        Err(IpcError::AlreadyRunning)
    ));
    let count = Arc::clone(&calls);
    let serving = thread::spawn(move || {
        server.serve(move |request| {
            count.fetch_add(1, Ordering::SeqCst);
            fake(request)
        })
    });
    let hook = Cell::new(false);
    let mut client = Client::connect(scratch.root(), || {
        hook.set(true);
        Ok(())
    })
    .expect("connect");
    assert!(!hook.get());
    assert!(
        matches!(client.request(&Request::Scan).expect("scan"), Response::Lights(lights) if lights.len() == 1)
    );
    assert_eq!(
        client
            .request(&Request::SetColor(Target::All, "bad".into()))
            .expect("bad color"),
        Response::Error(ErrorCode::InvalidArgument)
    );
    assert_eq!(
        client
            .request(&Request::SetEffect(Target::All, 194, 10, 20, false))
            .expect("flash"),
        Response::Error(ErrorCode::ConfirmationRequired)
    );
    assert_eq!(
        client
            .request(&Request::SetEffect(
                Target::Light("AA:BB".into()),
                194,
                10,
                20,
                true
            ))
            .expect("effect"),
        Response::Accepted
    );
    assert_eq!(
        client
            .request(&Request::SetEffect(Target::All, 7, 10, 20, true))
            .expect("handler error"),
        Response::Error(ErrorCode::Conflict)
    );
    assert_eq!(
        client
            .request(&Request::SetBrightness(Target::All, 100))
            .expect("brightness"),
        Response::Accepted
    );
    assert_eq!(
        client
            .request(&Request::SetEnabled(Target::All, false))
            .expect("enabled"),
        Response::Accepted
    );
    assert!(matches!(
        client.request(&Request::GetState).expect("state"),
        Response::State(_)
    ));
    assert_eq!(
        client.request(&Request::Quit).expect("quit"),
        Response::Accepted
    );
    serving.join().expect("join").expect("serve");
    assert_eq!(calls.load(Ordering::SeqCst), 7);
    assert!(!socket.exists());
    drop(Server::bind(scratch.root()).expect("lock released"));
}

#[test]
fn server_isolates_bad_clients_and_enforces_deadlines() {
    let scratch = Scratch::new();
    let server = Server::bind_with(scratch.root(), Duration::from_millis(80)).expect("bind");
    let socket = server.socket_path().to_path_buf();
    let serving = thread::spawn(move || server.serve(fake));
    let (mut wrong, mut wrong_reader) = raw(&socket);
    send(&mut wrong, &Request::Hello(PROTOCOL_VERSION + 1));
    let mut line = String::new();
    wrong_reader.read_line(&mut line).expect("version reply");
    assert_eq!(
        serde_json::from_str::<Response>(line.trim()).expect("parse"),
        Response::Error(ErrorCode::VersionMismatch)
    );
    drop((wrong, wrong_reader));
    let (mut malformed, _) = raw(&socket);
    malformed.write_all(b"not json\n").expect("garbage");
    assert!(closed(&mut malformed));
    let (mut huge, mut huge_reader) = raw(&socket);
    send(&mut huge, &Request::Hello(PROTOCOL_VERSION));
    line.clear();
    huge_reader.read_line(&mut line).expect("hello reply");
    assert_eq!(
        serde_json::from_str::<Response>(line.trim()).expect("parse"),
        Response::Hello(PROTOCOL_VERSION)
    );
    let mut oversized = vec![b'x'; MAX_MESSAGE_BYTES + 2];
    oversized.push(b'\n');
    let _ = huge.write_all(&oversized);
    assert!(closed(&mut huge));
    let (mut idle, _) = raw(&socket);
    let mut client = Client::connect(scratch.root(), || Ok(())).expect("connect");
    assert!(matches!(
        client.request(&Request::GetState).expect("state"),
        Response::State(_)
    ));
    assert!(closed(&mut idle));
    drop(client);
    let mut client = Client::connect(scratch.root(), || Ok(())).expect("reconnect");
    assert_eq!(
        client.request(&Request::Quit).expect("quit"),
        Response::Accepted
    );
    serving.join().expect("join").expect("serve");
}

#[test]
fn quit_stops_without_ack_and_when_handler_panics() {
    let scratch = Scratch::new();
    let server = Server::bind_with(scratch.root(), Duration::from_secs(30)).expect("bind");
    let socket = server.socket_path().to_path_buf();
    let serving = thread::spawn(move || {
        server.serve(|request| {
            if request == Request::Quit {
                thread::sleep(Duration::from_millis(80));
            }
            Ok(Response::Accepted)
        })
    });
    let (mut stream, mut reader) = raw(&socket);
    send(&mut stream, &Request::Hello(PROTOCOL_VERSION));
    let mut line = String::new();
    reader.read_line(&mut line).expect("hello");
    send(&mut stream, &Request::Quit);
    drop((stream, reader));
    await_serve(serving).expect("quit stops without acknowledgement");

    let scratch = Scratch::new();
    let server = Server::bind_with(scratch.root(), Duration::from_secs(30)).expect("bind");
    let serving = thread::spawn(move || {
        server.serve(|request| {
            assert!(request != Request::Quit, "quit handler panics");
            Ok(Response::Accepted)
        })
    });
    let mut client = Client::connect_with(
        scratch.root(),
        Duration::from_secs(1),
        Duration::from_secs(1),
        || Ok(()),
    )
    .expect("connect");
    let _ = client.request(&Request::Quit);
    await_serve(serving).expect("quit stops after handler panic");
}

#[test]
fn quit_closes_persistent_clients_promptly_and_gates_later_commands() {
    let scratch = Scratch::new();
    let seen = Arc::new(Mutex::new(0usize));
    let count = Arc::clone(&seen);
    let server = Server::bind_with(scratch.root(), Duration::from_secs(30)).expect("bind");
    let socket = server.socket_path().to_path_buf();
    let serving = thread::spawn(move || {
        server.serve(move |request| {
            *count.lock().expect("lock") += 1;
            fake(request)
        })
    });
    let mut active = Client::connect(scratch.root(), || Ok(())).expect("connect active");
    assert!(active.request(&Request::GetState).is_ok());
    let (mut idle, _) = raw(&socket);
    let mut quitter = Client::connect(scratch.root(), || Ok(())).expect("connect quitter");
    assert_eq!(
        quitter.request(&Request::Quit).expect("quit ack"),
        Response::Accepted
    );
    let before = *seen.lock().expect("lock");
    await_serve(serving).expect("serve stops promptly");
    assert!(closed(&mut idle));
    assert!(active.request(&Request::GetState).is_err());
    assert_eq!(*seen.lock().expect("lock"), before);
    assert!(Client::connect(scratch.root(), || Err(std::io::Error::other("no engine"))).is_err());
}

#[test]
fn client_never_retries_lost_request_write() {
    let scratch = Scratch::new();
    let path = sock(&scratch);
    let observed = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&observed);
    let listener = UnixListener::bind(&path).expect("fake bind");
    let fake_server = thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("hello");
        assert!(matches!(
            serde_json::from_str::<Request>(line.trim()).expect("parse"),
            Request::Hello(version) if version == PROTOCOL_VERSION
        ));
        let mut writer = stream;
        writer
            .write_all(b"{\"type\":\"hello\",\"params\":1}\n")
            .expect("reply");
        line.clear();
        reader.read_line(&mut line).expect("request");
        assert!(matches!(
            serde_json::from_str::<Request>(line.trim()).expect("parse"),
            Request::SetColor(..)
        ));
        count.fetch_add(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(180));
        listener.set_nonblocking(true).expect("nonblocking");
        assert!(listener.accept().is_err(), "client retried a write");
    });
    let mut client = Client::connect_with(
        scratch.root(),
        Duration::from_millis(60),
        Duration::from_millis(300),
        || Ok(()),
    )
    .expect("connect");
    let result = client.request(&Request::SetColor(Target::All, "#ff8800".into()));
    assert!(matches!(result, Err(IpcError::Timeout)));
    fake_server.join().expect("fake join");
    assert_eq!(observed.load(Ordering::SeqCst), 1);
}

#[test]
fn client_does_not_retry_mismatched_handshake() {
    let scratch = Scratch::new();
    let path = sock(&scratch);
    let listener = UnixListener::bind(&path).expect("fake bind");
    let fake_server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("hello");
        stream
            .write_all(b"{\"type\":\"error\",\"params\":\"version_mismatch\"}\n")
            .expect("reply");
    });
    let used = Cell::new(false);
    let result = Client::connect(scratch.root(), || {
        used.set(true);
        Ok(())
    });
    assert!(matches!(result, Err(IpcError::VersionMismatch)));
    assert!(!used.get());
    fake_server.join().expect("fake join");
}

#[test]
fn client_starts_once_and_retries_until_ready() {
    let scratch = Scratch::new();
    let path = sock(&scratch);
    let calls = Arc::new(AtomicUsize::new(0));
    let handles = Arc::new(Mutex::new(None));
    let hook_calls = Arc::clone(&calls);
    let hook_handles = Arc::clone(&handles);
    let hook_path = path.clone();
    let client = Client::connect_with(
        scratch.root(),
        Duration::from_millis(100),
        Duration::from_millis(800),
        move || {
            hook_calls.fetch_add(1, Ordering::SeqCst);
            let handle = thread::spawn(move || {
                thread::sleep(Duration::from_millis(60));
                let listener = UnixListener::bind(hook_path).expect("bind");
                let (mut stream, _) = listener.accept().expect("accept");
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let mut line = String::new();
                reader.read_line(&mut line).expect("hello");
                stream
                    .write_all(b"{\"type\":\"hello\",\"params\":1}\n")
                    .expect("reply");
            });
            *hook_handles.lock().expect("lock") = Some(handle);
            Ok(())
        },
    )
    .expect("connect after retry");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    if let Some(handle) = handles.lock().expect("lock").take() {
        handle.join().expect("fake join");
    }
    drop(client);
    let empty = Scratch::new();
    let used = Cell::new(false);
    let result = Client::connect_with(
        empty.root(),
        Duration::from_millis(30),
        Duration::from_millis(100),
        || {
            used.set(true);
            Ok(())
        },
    );
    assert!(matches!(result, Err(IpcError::StartTimeout)));
    assert!(used.get());
    let failed = Client::connect_with(
        empty.root(),
        Duration::from_millis(30),
        Duration::from_millis(100),
        || Err(std::io::Error::other("spawn failed")),
    );
    assert!(matches!(failed, Err(IpcError::StartFailed(_))));
}
