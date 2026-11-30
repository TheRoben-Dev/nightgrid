//! The read-only status and tunnel switch for `nightgrid status` and
//! `nightgrid tunnel` (D-210).
//!
//! On Linux the running app listens on a Unix socket in `$XDG_RUNTIME_DIR`
//! (`dev.nightgrid.Nightgrid.sock`, mode 0600, and every caller's user id is
//! checked against ours). It is not a network listener. It answers two
//! requests, one JSON line each: `{"op":"status"}` and
//! `{"op":"tunnel","start":true,"id":3}`. Nothing else can be asked.
//! Elsewhere there is no socket; the command line then reads the store.
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

use std::path::PathBuf;

use nightgrid_core::desktop::{self, HostState, HostStatusLine, StateClock, StatusReport, TunnelLine};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
#[cfg(target_os = "linux")]
use tauri::Manager;

#[cfg(target_os = "linux")]
use crate::metrics_cmd::PollState;
#[cfg(target_os = "linux")]
use crate::state::AppState;

/// A request on the socket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    Status,
    Tunnel { start: bool, id: i32 },
}

/// The answer, one JSON line.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// The socket's path: `$XDG_RUNTIME_DIR/dev.nightgrid.Nightgrid.sock`.
pub fn socket_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_absolute())?;
    Some(dir.join(format!("{}.sock", desktop::APP_ID)))
}

/// When each host entered its current state, as this run saw it.
static CLOCK: std::sync::Mutex<Option<StateClock>> = std::sync::Mutex::new(None);

#[cfg(target_os = "linux")]
fn host_state(p: Option<&PollState>, has_sample: bool) -> HostState {
    match p {
        Some(PollState::Ok) => HostState::Up,
        Some(PollState::Connecting) if has_sample => HostState::Up,
        Some(PollState::Offline) => HostState::Down,
        // Asleep, away, rebooting, waiting for a login, metrics off: not
        // known to be up or down.
        _ => HostState::Unknown,
    }
}

/// Host states now, with since when (also keeps the clock current).
#[cfg(target_os = "linux")]
fn host_lines(app: &AppHandle, now: i64) -> Vec<HostStatusLine> {
    let state = app.state::<AppState>();
    let hosts = state.store().list_hosts().unwrap_or_default();
    let polls = state.metrics.poll_states();
    let mut guard = CLOCK.lock().expect("poisoned");
    let clock = guard.get_or_insert_with(StateClock::default);
    clock.retain(&hosts.iter().map(|h| h.id).collect::<Vec<_>>());
    hosts
        .into_iter()
        .map(|h| {
            let st = host_state(polls.get(&h.id).map(|p| &p.0), state.metrics.latest(h.id).is_some());
            let since = clock.observe(h.id, st, now);
            HostStatusLine { id: h.id, name: h.name, state: st, since: (st != HostState::Unknown).then_some(since) }
        })
        .collect()
}

/// Each alerts round: notes state changes so `since` is right even when
/// nobody asks for a while. Cheap: no I/O beyond the store's host list.
pub fn tick(app: &AppHandle, now: i64) {
    #[cfg(target_os = "linux")]
    if SERVING.load(std::sync::atomic::Ordering::Relaxed) {
        let _ = host_lines(app, now);
    }
    let _ = (app, now);
}

/// What the running copy knows.
#[cfg(target_os = "linux")]
pub fn live_status(app: &AppHandle) -> StatusReport {
    let now = nightgrid_core::services::check::now_unix();
    let hosts = host_lines(app, now);
    let state = app.state::<AppState>();
    let names: std::collections::HashMap<_, _> = hosts.iter().map(|h| (h.id, h.name.clone())).collect();
    let alerts = desktop::alert_summary(&state.alerts.active(), |id| names.get(&id).cloned());
    let tunnels = crate::tunnels_cmd::tunnels_list(app.state())
        .unwrap_or_default()
        .into_iter()
        .filter(|t| !t.temporary)
        .map(|t| TunnelLine {
            id: t.tunnel.id,
            label: desktop::tunnel_label(&t.tunnel),
            running: matches!(
                t.state,
                crate::tunnels_cmd::TunnelState::Running { .. } | crate::tunnels_cmd::TunnelState::Starting
            ),
        })
        .collect();
    StatusReport { hosts, alerts, tunnels }
}

#[cfg(target_os = "linux")]
fn tunnel(app: &AppHandle, start: bool, id: i32) -> Reply {
    let fail = |m: String| Reply { ok: false, message: Some(m), ..Default::default() };
    let cfg = nightgrid_core::settings::AppSettings::load(&app.state::<AppState>().store()).unwrap_or_default();
    if !cfg.feature("tunnels") {
        return fail("Tunnels are turned off in Nightgrid → Settings → Features.".into());
    }
    let status = live_status(app);
    let Some(t) = status.tunnels.iter().find(|t| t.id == id) else {
        return fail(format!("No saved tunnel has id {id} (see nightgrid status --json)."));
    };
    let res = match (start, t.running) {
        (true, true) => {
            return Reply {
                ok: true,
                message: Some(format!("Tunnel {id} ({}) is already running.", t.label)),
                ..Default::default()
            }
        }
        (false, false) => {
            return Reply {
                ok: true,
                message: Some(format!("Tunnel {id} ({}) isn't running.", t.label)),
                ..Default::default()
            }
        }
        (true, false) => crate::tunnels_cmd::tunnel_start(app.clone(), id),
        (false, true) => crate::tunnels_cmd::tunnel_stop(app.state(), id),
    };
    crate::tray::refresh(app);
    match res {
        Ok(()) => Reply {
            ok: true,
            message: Some(format!("{} tunnel {id} ({}).", if start { "Starting" } else { "Stopped" }, t.label)),
            ..Default::default()
        },
        Err(e) => fail(e.to_string()),
    }
}

#[cfg(target_os = "linux")]
static SERVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts the socket (Linux, when `$XDG_RUNTIME_DIR` is set).
pub fn start(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        let Some(path) = socket_path() else {
            tracing::info!("no XDG_RUNTIME_DIR: nightgrid status reads the store only");
            return;
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = serve(app, path).await {
                tracing::warn!("status socket unavailable: {e}");
            }
        });
    }
    let _ = app;
}

/// Removes the socket file on quit.
pub fn stop() {
    #[cfg(target_os = "linux")]
    if SERVING.swap(false, std::sync::atomic::Ordering::Relaxed) {
        if let Some(p) = socket_path() {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(target_os = "linux")]
async fn serve(app: AppHandle, path: PathBuf) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Arc;
    use tokio::net::UnixListener;

    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            // Left behind by a copy that crashed? One that answers is alive.
            if tokio::net::UnixStream::connect(&path).await.is_ok() {
                return Err(std::io::Error::other("another copy already answers there"));
            }
            std::fs::remove_file(&path)?;
            UnixListener::bind(&path)?
        }
        Err(e) => return Err(e),
    };
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    SERVING.store(true, std::sync::atomic::Ordering::Relaxed);
    tracing::info!(?path, "status socket ready");
    // SAFETY: getuid has no preconditions and can't fail.
    let me = unsafe { libc::getuid() };
    let slots = Arc::new(tokio::sync::Semaphore::new(4));
    loop {
        let Ok((sock, _)) = listener.accept().await else { continue };
        if !sock.peer_cred().is_ok_and(|c| c.uid() == me) {
            continue;
        }
        let Ok(permit) = slots.clone().try_acquire_owned() else { continue };
        let app = app.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), answer(&app, sock)).await;
        });
    }
}

#[cfg(target_os = "linux")]
async fn answer(app: &AppHandle, sock: tokio::net::UnixStream) -> std::io::Result<()> {
    use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _};
    let (r, mut w) = sock.into_split();
    let mut line = String::new();
    tokio::io::BufReader::new(r.take(4096)).read_line(&mut line).await?;
    let reply = match serde_json::from_str::<Request>(line.trim()) {
        Ok(Request::Status) => Reply { ok: true, status: Some(live_status(app)), message: None },
        Ok(Request::Tunnel { start, id }) => tunnel(app, start, id),
        Err(_) => Reply { ok: false, message: Some("unknown request".into()), ..Default::default() },
    };
    let mut out = serde_json::to_vec(&reply).unwrap_or_default();
    out.push(b'\n');
    w.write_all(&out).await?;
    w.shutdown().await
}

/// Why the command line couldn't ask the running copy.
#[derive(Debug)]
pub enum AskError {
    /// No copy is running (or this system has no socket).
    NotRunning,
    Failed(String),
}

/// Sends one request to the running copy (the command line's side).
pub fn ask(req: &Request, timeout: std::time::Duration) -> Result<Reply, AskError> {
    #[cfg(unix)]
    {
        use std::io::{BufRead as _, Write as _};
        use std::os::unix::net::UnixStream;
        let path = socket_path().ok_or(AskError::NotRunning)?;
        let mut s = UnixStream::connect(&path).map_err(|_| AskError::NotRunning)?;
        s.set_read_timeout(Some(timeout)).map_err(|e| AskError::Failed(e.to_string()))?;
        s.set_write_timeout(Some(timeout)).map_err(|e| AskError::Failed(e.to_string()))?;
        let mut line = serde_json::to_vec(req).map_err(|e| AskError::Failed(e.to_string()))?;
        line.push(b'\n');
        s.write_all(&line).map_err(|e| AskError::Failed(e.to_string()))?;
        let mut answer = String::new();
        std::io::BufReader::new(s)
            .read_line(&mut answer)
            .map_err(|e| AskError::Failed(format!("Nightgrid didn't answer in time: {e}")))?;
        serde_json::from_str(answer.trim()).map_err(|e| AskError::Failed(format!("unreadable answer: {e}")))
    }
    #[cfg(not(unix))]
    {
        let _ = (req, timeout);
        Err(AskError::NotRunning)
    }
}
