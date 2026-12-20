//! Local control channel for melk-led-sync (PRD §10.4, §12): JSON lines over
//! `$XDG_RUNTIME_DIR/melk-led-sync/control.sock`. No engine, UI or hardware.
#![forbid(unsafe_code)]

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use melk_led_sync_core::melk_of10::{MAX_EFFECT_NUMBER, MAX_PERCENT};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
pub const IO_TIMEOUT: Duration = Duration::from_secs(2);
pub const START_TIMEOUT: Duration = Duration::from_secs(5);
const APP_DIR: &str = "melk-led-sync";
const SOCKET_FILE: &str = "control.sock";
const LOCK_FILE: &str = "instance.lock";
const RETRY_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    All,
    Light(String),
}

/// `SetEffect(target, effect, speed, brightness, allow_flashing)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "params", rename_all = "snake_case")]
pub enum Request {
    Hello(u32),
    Scan,
    SetColor(Target, String),
    SetEffect(Target, u8, u8, u8, bool),
    SetBrightness(Target, u8),
    SetEnabled(Target, bool),
    GetState,
    Quit,
}

impl Request {
    /// Validates ranges, target and flash confirmation.
    pub fn validate(&self) -> Result<(), ErrorCode> {
        let valid_target = |target: &Target| match target {
            Target::All => true,
            Target::Light(address) => {
                !address.trim().is_empty()
                    && address.len() <= 128
                    && !address.chars().any(char::is_control)
            }
        };
        match self {
            Self::Hello(_) | Self::Scan | Self::GetState | Self::Quit => Ok(()),
            Self::SetColor(target, color) => {
                let hex = color.len() == 7
                    && color
                        .strip_prefix('#')
                        .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()));
                if valid_target(target) && hex {
                    Ok(())
                } else {
                    Err(ErrorCode::InvalidArgument)
                }
            }
            Self::SetEffect(target, effect, speed, brightness, allow_flashing) => {
                let ranges = (1..=MAX_EFFECT_NUMBER).contains(effect)
                    && *speed <= MAX_PERCENT
                    && *brightness <= MAX_PERCENT;
                if !valid_target(target) || !ranges {
                    Err(ErrorCode::InvalidArgument)
                } else if may_flash(*effect) && !*allow_flashing {
                    Err(ErrorCode::ConfirmationRequired)
                } else {
                    Ok(())
                }
            }
            Self::SetBrightness(target, brightness) => {
                if valid_target(target) && *brightness <= MAX_PERCENT {
                    Ok(())
                } else {
                    Err(ErrorCode::InvalidArgument)
                }
            }
            Self::SetEnabled(target, _) => {
                if valid_target(target) {
                    Ok(())
                } else {
                    Err(ErrorCode::InvalidArgument)
                }
            }
        }
    }
}

/// Catalogued effect families that may flash (PRD §9.7).
#[must_use]
pub fn may_flash(effect: u8) -> bool {
    matches!(effect, 53..=54 | 182..=200)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotFound,
    InvalidArgument,
    Conflict,
    BluetoothUnavailable,
    ConfirmationRequired,
    VersionMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightInfo {
    pub name: String,
    pub address: String,
    pub rssi: Option<i8>,
    pub tested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Fixed(String, u8),
    Effect(u8, u8, u8),
    Ambilight(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightState {
    pub address: String,
    pub alias: Option<String>,
    pub connected: bool,
    pub enabled: bool,
    pub mode: Option<Mode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub paused: bool,
    pub lights: Vec<LightState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "params", rename_all = "snake_case")]
pub enum Response {
    Hello(u32),
    Accepted,
    Lights(Vec<LightInfo>),
    State(State),
    Error(ErrorCode),
}

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("XDG_RUNTIME_DIR is not set")]
    MissingRuntimeDir,
    #[error("runtime directory is not owned by the current user with mode 0700")]
    InsecureRuntimeDir,
    #[error("another engine already holds the instance lock")]
    AlreadyRunning,
    #[error("failed to start the engine: {0}")]
    StartFailed(#[source] std::io::Error),
    #[error("engine did not start within the retry deadline")]
    StartTimeout,
    #[error("local channel timed out")]
    Timeout,
    #[error("message exceeds 64 KiB")]
    MessageTooLarge,
    #[error("malformed message")]
    Malformed,
    #[error("protocol version mismatch")]
    VersionMismatch,
    #[error("unexpected response from engine")]
    UnexpectedResponse,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub fn default_runtime_root() -> Result<PathBuf, IpcError> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or(IpcError::MissingRuntimeDir)
}

/// Creates or validates `$XDG_RUNTIME_DIR/melk-led-sync` with mode 0700.
pub fn runtime_dir(runtime_root: &Path) -> Result<PathBuf, IpcError> {
    let dir = runtime_root.join(APP_DIR);
    match fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.into()),
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir() || meta.mode() & 0o777 != 0o700 || meta.uid() != effective_uid()? {
        return Err(IpcError::InsecureRuntimeDir);
    }
    Ok(dir)
}

fn effective_uid() -> Result<u32, IpcError> {
    let status = fs::read_to_string("/proc/self/status")?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|rest| rest.split_whitespace().nth(1))
        .and_then(|uid| uid.parse().ok())
        .ok_or(IpcError::InsecureRuntimeDir)
}

fn map_io(error: std::io::Error) -> IpcError {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => IpcError::Timeout,
        _ => IpcError::Io(error),
    }
}

fn read_line(
    reader: &mut BufReader<UnixStream>,
    limit: usize,
) -> Result<Option<Vec<u8>>, IpcError> {
    let max = limit.checked_add(1).ok_or(IpcError::MessageTooLarge)?;
    let max = u64::try_from(max).map_err(|_| IpcError::MessageTooLarge)?;
    let mut buffer = Vec::new();
    reader
        .by_ref()
        .take(max)
        .read_until(b'\n', &mut buffer)
        .map_err(map_io)?;
    if buffer.is_empty() {
        return Ok(None);
    }
    if buffer.last() != Some(&b'\n') {
        return Err(IpcError::MessageTooLarge);
    }
    buffer.pop();
    Ok(Some(buffer))
}

fn read_message<T: DeserializeOwned>(
    reader: &mut BufReader<UnixStream>,
) -> Result<Option<T>, IpcError> {
    match read_line(reader, MAX_MESSAGE_BYTES)? {
        None => Ok(None),
        Some(line) => serde_json::from_slice(&line)
            .map(Some)
            .map_err(|_| IpcError::Malformed),
    }
}

fn write_line(writer: &mut UnixStream, message: &impl Serialize) -> Result<(), IpcError> {
    let mut line = serde_json::to_vec(message).map_err(|_| IpcError::Malformed)?;
    if line.len() > MAX_MESSAGE_BYTES {
        return Err(IpcError::MessageTooLarge);
    }
    line.push(b'\n');
    writer.write_all(&line).map_err(map_io)?;
    writer.flush().map_err(map_io)
}

pub struct Server {
    listener: UnixListener,
    _lock: File,
    socket_path: PathBuf,
    io_timeout: Duration,
}

impl Server {
    pub fn bind(runtime_root: &Path) -> Result<Self, IpcError> {
        Self::bind_with(runtime_root, IO_TIMEOUT)
    }

    pub fn bind_with(runtime_root: &Path, io_timeout: Duration) -> Result<Self, IpcError> {
        let dir = runtime_dir(runtime_root)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(dir.join(LOCK_FILE))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(IpcError::AlreadyRunning),
            Err(TryLockError::Error(error)) => return Err(IpcError::Io(error)),
        }
        let socket_path = dir.join(SOCKET_FILE);
        match fs::remove_file(&socket_path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let listener = UnixListener::bind(&socket_path)?;
        if let Err(error) = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600)) {
            let _ = fs::remove_file(&socket_path);
            return Err(error.into());
        }
        Ok(Self {
            listener,
            _lock: lock,
            socket_path,
            io_timeout,
        })
    }

    #[must_use]
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    /// Serves connections until a client sends [`Request::Quit`]. Malformed
    /// or oversized messages close only that connection.
    pub fn serve<F>(self, handler: F) -> Result<(), IpcError>
    where
        F: FnMut(Request) -> Result<Response, ErrorCode> + Send + 'static,
    {
        let handler = Arc::new(Mutex::new(handler));
        let quit = Arc::new(AtomicBool::new(false));
        let active: Arc<Mutex<Vec<(usize, UnixStream)>>> = Arc::new(Mutex::new(Vec::new()));
        let mut threads = Vec::new();
        for stream in self.listener.incoming() {
            if quit.load(Ordering::Acquire) {
                break;
            }
            let stream = match stream {
                Ok(stream) => stream,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            };
            if quit.load(Ordering::Acquire) {
                break;
            }
            let id = threads.len();
            let handler = Arc::clone(&handler);
            let quit_flag = Arc::clone(&quit);
            let active_conns = Arc::clone(&active);
            let socket = self.socket_path.clone();
            let timeout = self.io_timeout;
            threads.push(thread::spawn(move || {
                if let Ok(monitor) = stream.try_clone() {
                    active_conns
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((id, monitor));
                }
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    handle_connection(
                        stream,
                        id,
                        &handler,
                        &quit_flag,
                        &active_conns,
                        &socket,
                        timeout,
                    );
                }));
                active_conns
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .retain(|(conn_id, _)| *conn_id != id);
            }));
        }
        for thread in threads {
            let _ = thread.join();
        }
        Ok(())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket_path);
    }
}

fn handle_connection<F>(
    stream: UnixStream,
    id: usize,
    handler: &Mutex<F>,
    quit: &AtomicBool,
    active: &Mutex<Vec<(usize, UnixStream)>>,
    socket: &Path,
    timeout: Duration,
) where
    F: FnMut(Request) -> Result<Response, ErrorCode>,
{
    if stream.set_read_timeout(Some(timeout)).is_err()
        || stream.set_write_timeout(Some(timeout)).is_err()
    {
        return;
    }
    let mut writer = stream;
    let Ok(reader_stream) = writer.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader_stream);
    let Some(Request::Hello(version)) = read_message::<Request>(&mut reader).ok().flatten() else {
        return;
    };
    if version != PROTOCOL_VERSION {
        let _ = write_line(&mut writer, &Response::Error(ErrorCode::VersionMismatch));
        return;
    }
    if write_line(&mut writer, &Response::Hello(PROTOCOL_VERSION)).is_err() {
        return;
    }
    loop {
        let Ok(Some(request)) = read_message::<Request>(&mut reader) else {
            return;
        };
        if quit.load(Ordering::Acquire) {
            return;
        }
        let is_quit = request == Request::Quit;
        if is_quit {
            quit.store(true, Ordering::Release);
            {
                let connections = active
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                for (conn_id, monitor) in connections.iter() {
                    if *conn_id != id {
                        let _ = monitor.shutdown(Shutdown::Both);
                    }
                }
            }
            let _ = UnixStream::connect(socket);
        }
        let response = if matches!(request, Request::Hello(_)) {
            Response::Error(ErrorCode::InvalidArgument)
        } else if let Err(code) = request.validate() {
            Response::Error(code)
        } else {
            let mut guard = handler
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if quit.load(Ordering::Acquire) && !is_quit {
                return;
            }
            match catch_unwind(AssertUnwindSafe(|| guard(request))) {
                Ok(response) => response.unwrap_or_else(Response::Error),
                Err(_) => return,
            }
        };
        let write_failed = write_line(&mut writer, &response).is_err();
        if is_quit || write_failed {
            return;
        }
    }
}

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Client {
    /// Connects with [`IO_TIMEOUT`] and retries through `start` once for up to
    /// [`START_TIMEOUT`]. Request writes are never retried.
    pub fn connect(
        runtime_root: &Path,
        start: impl FnOnce() -> std::io::Result<()>,
    ) -> Result<Self, IpcError> {
        Self::connect_with(runtime_root, IO_TIMEOUT, START_TIMEOUT, start)
    }

    pub fn connect_with(
        runtime_root: &Path,
        io_timeout: Duration,
        start_timeout: Duration,
        start: impl FnOnce() -> std::io::Result<()>,
    ) -> Result<Self, IpcError> {
        let socket = runtime_dir(runtime_root)?.join(SOCKET_FILE);
        let deadline = Instant::now()
            .checked_add(start_timeout)
            .ok_or(IpcError::StartTimeout)?;
        let mut start = Some(start);
        let mut started = false;
        loop {
            match connect_once(&socket, io_timeout) {
                Ok(client) => return Ok(client),
                Err(IpcError::Io(error))
                    if matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::ConnectionRefused
                    ) =>
                {
                    if !started {
                        if let Some(start) = start.take() {
                            start().map_err(IpcError::StartFailed)?;
                        }
                        started = true;
                    }
                    let remaining = deadline
                        .checked_duration_since(Instant::now())
                        .ok_or(IpcError::StartTimeout)?;
                    if remaining.is_zero() {
                        return Err(IpcError::StartTimeout);
                    }
                    thread::sleep(remaining.min(RETRY_INTERVAL));
                }
                Err(error) => return Err(error),
            }
        }
    }

    pub fn request(&mut self, request: &Request) -> Result<Response, IpcError> {
        write_line(&mut self.writer, request)?;
        read_message(&mut self.reader)?.ok_or(IpcError::Malformed)
    }
}

fn connect_once(socket: &Path, io_timeout: Duration) -> Result<Client, IpcError> {
    let stream = UnixStream::connect(socket).map_err(map_io)?;
    stream.set_read_timeout(Some(io_timeout)).map_err(map_io)?;
    stream.set_write_timeout(Some(io_timeout)).map_err(map_io)?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    write_line(&mut writer, &Request::Hello(PROTOCOL_VERSION))?;
    let response: Response = read_message(&mut reader)?.ok_or(IpcError::Malformed)?;
    match response {
        Response::Hello(PROTOCOL_VERSION) => Ok(Client { reader, writer }),
        Response::Error(ErrorCode::VersionMismatch) => Err(IpcError::VersionMismatch),
        _ => Err(IpcError::UnexpectedResponse),
    }
}
