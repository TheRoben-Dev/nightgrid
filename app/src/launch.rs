//! Desktop integration in the app (D-210): starting in the tray with
//! `--hidden`, one running copy (a second launch hands its arguments over),
//! links, and starting at login on Linux.
//!
//! A link never connects or runs anything by itself: it is parsed and
//! matched here, then queued for the window, which shows what it would do
//! and waits for the person to say yes.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

use nightgrid_core::desktop::{self, AutostartState, AutostartWrite, Invocation, Link, LinkTarget};
use nightgrid_core::hosts::HostId;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{CmdResult, CommandError};
use crate::state::AppState;

/// Sent to the window when links are waiting ([`desktop_links_take`]).
pub const EVENT_LINK: &str = "desktop://link";
/// Links kept for the window at most (older ones drop off).
const QUEUE_MAX: usize = 8;

/// Whether this run started with `--hidden`.
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Links from the command line, kept until the app is set up.
static START_LINKS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static QUEUE: Mutex<VecDeque<LinkRequest>> = Mutex::new(VecDeque::new());
static NEXT: AtomicU32 = AtomicU32::new(1);

/// A link waiting for the person to decide in the window.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LinkRequest {
    pub id: u32,
    /// The link as given (shown to the person).
    pub raw: String,
    /// `None` when the link couldn't be read (`error` says why).
    pub link: Option<Link>,
    pub error: Option<String>,
    /// The saved host it matched.
    pub host_id: Option<HostId>,
    pub host_name: Option<String>,
    /// `user@address:port` of the matched host, to show where it goes.
    pub host_target: Option<String>,
    /// No saved host matched: the command a one-off terminal would type
    /// (never run without the person pressing Enter).
    pub oneoff: Option<String>,
}

/// Remembers how this run was started (from `main`, before the app exists).
pub fn set_start(hidden: bool, links: Vec<String>) {
    HIDDEN.store(hidden, Ordering::Relaxed);
    *START_LINKS.lock().expect("poisoned") = links;
}

pub fn started_hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

/// From setup: shows the window unless started hidden, and queues the
/// links given on the command line.
pub fn apply_start(app: &AppHandle) {
    let links = std::mem::take(&mut *START_LINKS.lock().expect("poisoned"));
    if !started_hidden() || !links.is_empty() {
        crate::tray::show_main(app);
    } else {
        tracing::info!(tray = crate::tray::exists(app), "started hidden");
    }
    if !links.is_empty() {
        open_links(app, links);
    }
}

/// A second launch handed over its arguments (single-instance plugin).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn second_launch(app: &AppHandle, argv: Vec<String>) {
    // The command-line verbs never take the GUI's lock, so only the app
    // itself arrives here.
    if let Invocation::Gui { hidden, links } = desktop::parse_args(argv.iter().skip(1)) {
        if !links.is_empty() {
            open_links(app, links);
        } else if !hidden || !crate::tray::exists(app) {
            // `--hidden` again with no tray icon: the window is the only
            // way back in, so show it.
            crate::tray::show_main(app);
        }
    }
}

/// macOS hands links over as an "open URLs" event.
#[cfg(target_os = "macos")]
pub fn opened_urls(app: &AppHandle, urls: Vec<String>) {
    let links: Vec<String> = urls.into_iter().filter(|u| desktop::is_link(u)).collect();
    if !links.is_empty() {
        open_links(app, links);
    }
}

fn target_text(h: &nightgrid_core::hosts::Host) -> String {
    let addr = if h.hostname.contains(':') { format!("[{}]", h.hostname) } else { h.hostname.clone() };
    match &h.username {
        Some(u) if !u.is_empty() => format!("{u}@{addr}:{}", h.port),
        _ => format!("{addr}:{}", h.port),
    }
}

fn request(app: &AppHandle, raw: String) -> LinkRequest {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut req = LinkRequest {
        id,
        raw: raw.chars().take(300).collect(),
        link: None,
        error: None,
        host_id: None,
        host_name: None,
        host_target: None,
        oneoff: None,
    };
    let link = match desktop::parse_link(&raw) {
        Ok(l) => l,
        Err(e) => {
            req.error = Some(e);
            return req;
        }
    };
    let hosts = app.state::<AppState>().store().list_hosts().unwrap_or_default();
    match desktop::match_host(&hosts, &link.target) {
        Some(h) => {
            req.host_id = Some(h.id);
            req.host_name = Some(h.name.clone());
            req.host_target = Some(target_text(h));
        }
        None => {
            req.oneoff = desktop::oneoff_command(&link);
            if req.oneoff.is_none() {
                if let LinkTarget::Saved { name } = &link.target {
                    req.error = Some(format!("No saved host is called \"{name}\"."));
                }
            }
        }
    }
    req.link = Some(link);
    req
}

/// Parses and matches links, queues them for the window and shows it.
pub fn open_links(app: &AppHandle, links: Vec<String>) {
    if app.try_state::<AppState>().is_none() {
        // Not set up yet: setup picks them up.
        START_LINKS.lock().expect("poisoned").extend(links);
        return;
    }
    {
        let mut q = QUEUE.lock().expect("poisoned");
        for raw in links {
            let r = request(app, raw);
            tracing::info!(link = %r.raw, matched = ?r.host_id, error = ?r.error, "link received");
            q.push_back(r);
            while q.len() > QUEUE_MAX {
                q.pop_front();
            }
        }
    }
    crate::tray::show_main(app);
    let _ = app.emit(EVENT_LINK, ());
}

/// The links waiting for a decision (each is handed out once).
#[tauri::command]
#[specta::specta]
pub fn desktop_links_take() -> Vec<LinkRequest> {
    QUEUE.lock().expect("poisoned").drain(..).collect()
}

// ------------------------------------------------------------- autostart

/// Start at login, as the Settings switch shows it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutostartInfo {
    /// Linux only (XDG autostart).
    pub supported: bool,
    /// Nightgrid starts at login for this user.
    pub enabled: bool,
    /// A system-wide entry exists (the switch then overrides it per user).
    pub system: bool,
    /// The per-user file the switch writes.
    pub path: Option<String>,
}

fn user_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart").join(desktop::autostart_file_name()))
}

/// The system-wide entry, from `$XDG_CONFIG_DIRS` (default `/etc/xdg`).
fn system_file() -> Option<PathBuf> {
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|v| !v.trim().is_empty());
    let dirs = dirs.as_deref().unwrap_or("/etc/xdg");
    dirs.split(':')
        .filter(|d| d.starts_with('/'))
        .map(|d| PathBuf::from(d).join("autostart").join(desktop::autostart_file_name()))
        .find(|p| p.is_file())
}

/// What the entry starts: `nightgrid`, or the AppImage it runs from.
fn exec() -> String {
    std::env::var("APPIMAGE").ok().filter(|p| p.starts_with('/')).unwrap_or_else(|| "nightgrid".into())
}

fn read(p: &Option<PathBuf>) -> Option<String> {
    p.as_ref().and_then(|p| std::fs::read_to_string(p).ok())
}

fn autostart_info() -> AutostartInfo {
    if !cfg!(target_os = "linux") {
        return AutostartInfo { supported: false, enabled: false, system: false, path: None };
    }
    let user = user_file();
    let AutostartState { enabled, system } =
        desktop::autostart_state(read(&user).as_deref(), read(&system_file()).as_deref());
    AutostartInfo { supported: true, enabled, system, path: user.map(|p| p.display().to_string()) }
}

#[tauri::command]
#[specta::specta]
pub fn autostart_get() -> AutostartInfo {
    autostart_info()
}

/// Turns "Start Nightgrid at login (in the tray)" on or off for this user.
#[tauri::command]
#[specta::specta]
pub fn autostart_set(on: bool) -> CmdResult<AutostartInfo> {
    if !cfg!(target_os = "linux") {
        return Err(CommandError::msg("Starting at login from here is only available on Linux."));
    }
    let path = user_file().ok_or_else(|| CommandError::msg("No configuration folder for this user."))?;
    let fail = |e: std::io::Error| CommandError::msg(format!("Couldn't change {}: {e}", path.display()));
    match desktop::autostart_change(on, read(&system_file()).as_deref(), &exec()) {
        AutostartWrite::Write(text) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(fail)?;
            }
            std::fs::write(&path, text).map_err(fail)?;
        }
        AutostartWrite::Remove => match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(fail(e)),
        },
    }
    tracing::info!(on, "start at login changed");
    Ok(autostart_info())
}
