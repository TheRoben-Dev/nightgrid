//! Desktop integration (D-210): what a Linux desktop needs to build
//! Nightgrid in as a system package.
//!
//! - **Launch arguments**: `--hidden`, links, and the read-only command-line
//!   answers (`hosts`, `status`, `tunnel`), parsed by [`parse_args`].
//! - **Links**: `nightgrid://host/<name-or-id>[/view]`, `ssh://` and
//!   `sftp://` ([`parse_link`]), matched to a saved host by name, then by
//!   address and port ([`match_host`]). A link only ever *shows* something:
//!   the app asks before it connects.
//! - **Command-line JSON**: the shapes `nightgrid hosts --json` and
//!   `nightgrid status --json` print ([`HostLine`], [`StatusReport`]). No
//!   secrets, key paths or user names.
//! - **Autostart**: the per-user XDG autostart entry and how it overrides a
//!   system-wide one ([`autostart_state`], [`autostart_change`]).
//! - **Packaged installs**: [`packaged`], which turns the self-updater off.
//!
//! Everything here is pure (no I/O) except [`packaged`].

use std::collections::HashMap;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::hosts::{Group, Host, HostId};

/// The app id: desktop file name, notification `desktop-entry` hint and
/// autostart file name.
pub const APP_ID: &str = "dev.nightgrid.Nightgrid";
/// File whose presence marks an install managed by the system's package manager.
pub const PACKAGED_MARKER: &str = "/usr/share/nightgrid/packaged";
/// Environment variable that marks a packaged install (`1`).
pub const PACKAGED_ENV: &str = "NIGHTGRID_PACKAGED";

// ------------------------------------------------------------ arguments

/// What one start of the binary was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// Start (or hand over to) the app. `links` are the raw link arguments.
    Gui { hidden: bool, links: Vec<String> },
    /// `--mcp`: the MCP stdio bridge.
    Mcp,
    /// `hosts [--json]`.
    Hosts { json: bool },
    /// `status [--json]`.
    Status { json: bool },
    /// `tunnel start|stop <id>`.
    Tunnel { start: bool, id: i32 },
    /// `help`, `--help`, `-h`.
    Help,
    /// `--version`, `-V`.
    Version,
    /// A command-line verb with arguments that don't fit; the message says why.
    Usage(String),
}

pub const USAGE: &str = "\
Usage:
  nightgrid [--hidden] [LINK]     start Nightgrid, or hand over to the running copy
  nightgrid hosts [--json]        saved hosts (no secrets, key paths or user names)
  nightgrid status [--json]       host states, alerts and tunnels from the running copy
  nightgrid tunnel start|stop ID  start or stop a saved tunnel in the running copy
  nightgrid --mcp                 MCP stdio bridge (needs the MCP server on)

Links: nightgrid://host/NAME-OR-ID[/terminal|/files|/docker|/services]
       ssh://[user@]host[:port]   sftp://[user@]host[:port][/path]
";

/// Whether `arg` looks like a link Nightgrid opens.
pub fn is_link(arg: &str) -> bool {
    scheme_of(arg).is_some()
}

/// Parses the arguments after the program name.
pub fn parse_args<I, S>(args: I) -> Invocation
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
    if args.iter().any(|a| a == "--mcp") {
        return Invocation::Mcp;
    }
    let first = args.first().map(String::as_str).unwrap_or("");
    let rest = &args[args.len().min(1)..];
    let json_flag = |verb: &str| -> Result<bool, String> {
        let mut json = false;
        for a in rest {
            match a.as_str() {
                "--json" => json = true,
                other => return Err(format!("nightgrid {verb}: unknown argument '{other}'")),
            }
        }
        Ok(json)
    };
    match first {
        "hosts" => json_flag("hosts").map_or_else(Invocation::Usage, |json| Invocation::Hosts { json }),
        "status" => json_flag("status").map_or_else(Invocation::Usage, |json| Invocation::Status { json }),
        "tunnel" => {
            let start = match rest.first().map(String::as_str) {
                Some("start") => true,
                Some("stop") => false,
                _ => return Invocation::Usage("nightgrid tunnel: say start or stop, then the tunnel's id".into()),
            };
            match (rest.get(1).map(|s| s.parse::<i32>()), rest.len()) {
                (Some(Ok(id)), 2) if id > 0 => Invocation::Tunnel { start, id },
                _ => {
                    Invocation::Usage("nightgrid tunnel: give one saved tunnel id (a number, see status --json)".into())
                }
            }
        }
        "help" | "--help" | "-h" => Invocation::Help,
        "--version" | "-V" => Invocation::Version,
        _ => {
            // The app itself: unknown flags are ignored (launchers and
            // development tools pass their own).
            let hidden = args.iter().any(|a| a == "--hidden");
            let links = args.iter().filter(|a| is_link(a)).cloned().collect();
            Invocation::Gui { hidden, links }
        }
    }
}

// ---------------------------------------------------------------- links

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DesktopLinkScheme")]
#[serde(rename_all = "camelCase")]
pub enum LinkScheme {
    Nightgrid,
    Ssh,
    Sftp,
}

/// The view a link opens on its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DesktopLinkView")]
#[serde(rename_all = "camelCase")]
pub enum LinkView {
    /// The host's monitor (nothing connects that isn't already polling).
    Overview,
    Terminal,
    Files,
    Docker,
    /// The host's system services (System → Units).
    Services,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DesktopLinkTarget")]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinkTarget {
    /// `nightgrid://host/<name-or-id>`.
    Saved { name: String },
    /// `ssh://` and `sftp://`.
    Address { user: Option<String>, host: String, port: Option<u16> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename = "DesktopLink")]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub scheme: LinkScheme,
    pub target: LinkTarget,
    pub view: LinkView,
    /// `sftp://` only: the folder or file to show (decoded).
    pub path: Option<String>,
}

fn scheme_of(s: &str) -> Option<(LinkScheme, &str)> {
    let (scheme, rest) = s.split_once("://")?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "nightgrid" => LinkScheme::Nightgrid,
        "ssh" => LinkScheme::Ssh,
        "sftp" => LinkScheme::Sftp,
        _ => return None,
    };
    Some((scheme, rest))
}

/// Percent-decodes `s` into UTF-8 with no control characters.
fn decode(s: &str) -> Result<String, String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s.get(i + 1..i + 3).ok_or("broken %-escape")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "broken %-escape")?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    let text = String::from_utf8(out).map_err(|_| "not UTF-8 after decoding")?;
    if text.chars().any(char::is_control) {
        return Err("control characters aren't allowed".into());
    }
    Ok(text)
}

/// A login name safe to put on a command line.
fn valid_user(u: &str) -> bool {
    !u.is_empty()
        && u.len() <= 64
        && !u.starts_with('-')
        && u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '$'))
}

/// A DNS name, IPv4 address, or (bracket-less) IPv6 address with an
/// optional zone, safe to put on a command line.
fn valid_host(h: &str) -> bool {
    if h.is_empty() || h.len() > 253 || h.starts_with('-') || h.starts_with('.') {
        return false;
    }
    if h.contains(':') {
        let (addr, zone) = h.split_once('%').map_or((h, None), |(a, z)| (a, Some(z)));
        return addr.parse::<std::net::Ipv6Addr>().is_ok()
            && zone.map_or(true, |z| {
                !z.is_empty() && z.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            });
    }
    h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Parses a `nightgrid://`, `ssh://` or `sftp://` link.
pub fn parse_link(raw: &str) -> Result<Link, String> {
    let raw = raw.trim();
    if raw.len() > 2048 {
        return Err("the link is too long".into());
    }
    let (scheme, rest) = scheme_of(raw).ok_or("not a nightgrid://, ssh:// or sftp:// link")?;
    // Query and fragment carry nothing Nightgrid uses.
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    match scheme {
        LinkScheme::Nightgrid => {
            let mut parts = rest.split('/').filter(|p| !p.is_empty());
            if !parts.next().is_some_and(|p| p.eq_ignore_ascii_case("host")) {
                return Err(
                    "nightgrid:// links look like nightgrid://host/NAME[/terminal|/files|/docker|/services]".into()
                );
            }
            let name = decode(parts.next().ok_or("the link names no host")?)?;
            let name = name.trim().to_owned();
            if name.is_empty() || name.len() > 200 {
                return Err("the host name in the link is empty or too long".into());
            }
            let view = match parts.next().map(|v| v.to_ascii_lowercase()) {
                None => LinkView::Overview,
                Some(v) => match v.as_str() {
                    "terminal" | "ssh" | "shell" => LinkView::Terminal,
                    "files" | "sftp" => LinkView::Files,
                    "docker" => LinkView::Docker,
                    "services" => LinkView::Services,
                    "overview" | "monitor" => LinkView::Overview,
                    other => return Err(format!("unknown view '{other}' (terminal, files, docker or services)")),
                },
            };
            if parts.next().is_some() {
                return Err("too many parts after the view".into());
            }
            Ok(Link { scheme, target: LinkTarget::Saved { name }, view, path: None })
        }
        LinkScheme::Ssh | LinkScheme::Sftp => {
            let (authority, path) = match rest.find('/') {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, ""),
            };
            let (userinfo, hostport) = match authority.rfind('@') {
                Some(i) => (Some(&authority[..i]), &authority[i + 1..]),
                None => (None, authority),
            };
            // ssh URIs may carry `;fingerprint=...` parameters and a
            // password: neither is used (a password is never taken from a link).
            let user = match userinfo {
                None => None,
                Some(u) => {
                    let u = u.split(';').next().unwrap_or("");
                    let u = u.split(':').next().unwrap_or("");
                    let u = decode(u)?;
                    if u.is_empty() {
                        None
                    } else if valid_user(&u) {
                        Some(u)
                    } else {
                        return Err(format!("'{u}' isn't a user name Nightgrid accepts"));
                    }
                }
            };
            let (host, port) = if let Some(inner) = hostport.strip_prefix('[') {
                let (h, after) = inner.split_once(']').ok_or("an IPv6 address needs a closing ]")?;
                let port = match after {
                    "" => None,
                    p => Some(p.strip_prefix(':').ok_or("unexpected text after the IPv6 address")?),
                };
                (decode(h)?, port)
            } else {
                match hostport.split_once(':') {
                    Some((h, p)) => (decode(h)?, Some(p)),
                    None => (decode(hostport)?, None),
                }
            };
            let port = match port {
                None | Some("") => None,
                Some(p) => match p.parse::<u16>() {
                    Ok(n) if n > 0 => Some(n),
                    _ => return Err(format!("'{p}' isn't a port")),
                },
            };
            let host = host.trim_end_matches('.').to_owned();
            if !valid_host(&host) {
                return Err(format!("'{host}' isn't a host name or address"));
            }
            let path = if scheme == LinkScheme::Sftp {
                let p = decode(path)?;
                match p.as_str() {
                    "" | "/" => None,
                    // sftp://host/~/dir means the home folder.
                    p if p.starts_with("/~") => Some(p[1..].to_owned()),
                    p => Some(p.to_owned()),
                }
            } else {
                None
            };
            let view = if scheme == LinkScheme::Sftp { LinkView::Files } else { LinkView::Terminal };
            Ok(Link { scheme, target: LinkTarget::Address { user, host, port }, view, path })
        }
    }
}

fn same_address(a: &str, b: &str) -> bool {
    let strip = |s: &str| s.trim().trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_owned();
    let (a, b) = (strip(a), strip(b));
    match (a.parse::<IpAddr>(), b.parse::<IpAddr>()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a.eq_ignore_ascii_case(&b),
    }
}

/// The saved host a link means: by saved name, then (for `nightgrid://`)
/// by id, then by address and port. An `ssh://` name match must also agree
/// on the port when the link gives one; among address matches, one with
/// the link's user name wins.
pub fn match_host<'a>(hosts: &'a [Host], target: &LinkTarget) -> Option<&'a Host> {
    match target {
        LinkTarget::Saved { name } => hosts
            .iter()
            .find(|h| h.name == *name)
            .or_else(|| hosts.iter().find(|h| h.name.eq_ignore_ascii_case(name)))
            .or_else(|| name.parse::<HostId>().ok().and_then(|id| hosts.iter().find(|h| h.id == id)))
            .or_else(|| hosts.iter().find(|h| same_address(&h.hostname, name))),
        LinkTarget::Address { user, host, port } => {
            let port_ok = |h: &Host| port.map_or(true, |p| p == h.port);
            if let Some(h) = hosts.iter().find(|h| h.name.eq_ignore_ascii_case(host) && port_ok(h)) {
                return Some(h);
            }
            let want = port.unwrap_or(22);
            let at = |h: &Host| {
                h.port == want
                    && (same_address(&h.hostname, host)
                        || h.tailnet_address.as_deref().is_some_and(|t| same_address(t, host)))
            };
            let user_ok = |h: &&Host| user.as_deref().is_some_and(|u| h.username.as_deref() == Some(u));
            hosts.iter().filter(|h| at(h)).find(user_ok).or_else(|| hosts.iter().find(|h| at(h)))
        }
    }
}

fn shell_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | ':' | '@' | '%')) {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// The command a one-off terminal types (never runs) for a link that
/// matches no saved host: `ssh -p 2222 user@host` or `sftp -P 2222 user@[::1]:/path`.
/// `None` for `nightgrid://` links.
pub fn oneoff_command(link: &Link) -> Option<String> {
    let LinkTarget::Address { user, host, port } = &link.target else { return None };
    // parse_link validated both; check again in case a Link came from elsewhere.
    if !valid_host(host) || user.as_deref().is_some_and(|u| !valid_user(u)) {
        return None;
    }
    let at = user.as_deref().map(|u| format!("{u}@")).unwrap_or_default();
    Some(match link.scheme {
        LinkScheme::Ssh => match port {
            Some(p) if *p != 22 => format!("ssh -p {p} {at}{host}"),
            _ => format!("ssh {at}{host}"),
        },
        LinkScheme::Sftp => {
            let h = if host.contains(':') { format!("[{host}]") } else { host.clone() };
            let dest = match &link.path {
                Some(p) => shell_quote(&format!("{at}{h}:{p}")),
                None => format!("{at}{h}"),
            };
            match port {
                Some(p) if *p != 22 => format!("sftp -P {p} {dest}"),
                _ => format!("sftp {dest}"),
            }
        }
        LinkScheme::Nightgrid => return None,
    })
}

// ------------------------------------------------------- command-line JSON

/// One saved host as `nightgrid hosts --json` prints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostLine {
    pub id: HostId,
    pub name: String,
    /// Host name or IP address (no user name, no port).
    pub address: String,
    pub group: Option<String>,
    pub tags: Vec<String>,
    /// `server` or `client` (a laptop, handheld or desktop).
    pub kind: String,
}

pub fn host_lines(hosts: &[Host], groups: &[Group]) -> Vec<HostLine> {
    let names: HashMap<_, _> = groups.iter().map(|g| (g.id, g.name.as_str())).collect();
    hosts
        .iter()
        .map(|h| HostLine {
            id: h.id,
            name: h.name.clone(),
            address: h.hostname.clone(),
            group: h.group_id.and_then(|g| names.get(&g)).map(|s| (*s).to_owned()),
            tags: h.tags.clone(),
            kind: if h.role == "client" { "client".into() } else { "server".into() },
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostState {
    Up,
    Down,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostStatusLine {
    pub id: HostId,
    pub name: String,
    pub state: HostState,
    /// Unix seconds the host has been in this state since (as far as this
    /// run of the app saw); `null` when unknown.
    pub since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertLine {
    pub id: u32,
    /// The host's name; `null` for alerts about no single host.
    pub host: Option<String>,
    pub title: String,
    /// `warning` or `critical`.
    pub severity: String,
    /// Unix seconds the condition was first seen.
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertSummary {
    pub active: usize,
    pub critical: usize,
    /// Newest first, at most [`LATEST_ALERTS`].
    pub latest: Vec<AlertLine>,
}

pub const LATEST_ALERTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelLine {
    pub id: i32,
    pub label: String,
    pub running: bool,
}

/// What `nightgrid status --json` prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusReport {
    pub hosts: Vec<HostStatusLine>,
    pub alerts: AlertSummary,
    pub tunnels: Vec<TunnelLine>,
}

pub fn tunnel_label(t: &crate::tunnels::Tunnel) -> String {
    if t.name.trim().is_empty() {
        t.spec()
    } else {
        t.name.clone()
    }
}

/// The report when no copy of the app is running: what the store has,
/// every state unknown, no alerts, no tunnel running.
pub fn offline_status(hosts: &[Host], tunnels: &[crate::tunnels::Tunnel]) -> StatusReport {
    StatusReport {
        hosts: hosts
            .iter()
            .map(|h| HostStatusLine { id: h.id, name: h.name.clone(), state: HostState::Unknown, since: None })
            .collect(),
        alerts: AlertSummary::default(),
        tunnels: tunnels.iter().map(|t| TunnelLine { id: t.id, label: tunnel_label(t), running: false }).collect(),
    }
}

/// Summarizes active alerts (any order in, newest first out).
pub fn alert_summary(active: &[crate::alerts::Alert], host_name: impl Fn(HostId) -> Option<String>) -> AlertSummary {
    let mut sorted: Vec<&crate::alerts::Alert> = active.iter().collect();
    sorted.sort_by(|a, b| b.since.cmp(&a.since).then(b.id.cmp(&a.id)));
    AlertSummary {
        active: active.len(),
        critical: active.iter().filter(|a| a.severity == crate::alerts::Severity::Critical).count(),
        latest: sorted
            .into_iter()
            .take(LATEST_ALERTS)
            .map(|a| AlertLine {
                id: a.id,
                host: a.host_id.and_then(&host_name),
                title: a.title.clone(),
                severity: if a.severity == crate::alerts::Severity::Critical { "critical" } else { "warning" }.into(),
                at: a.since,
            })
            .collect(),
    }
}

/// Remembers when each host entered its current state.
#[derive(Debug, Default)]
pub struct StateClock {
    seen: HashMap<HostId, (HostState, i64)>,
}

impl StateClock {
    /// Records `state` for `id` at `now`; returns since when it has held.
    pub fn observe(&mut self, id: HostId, state: HostState, now: i64) -> i64 {
        match self.seen.get(&id) {
            Some((s, since)) if *s == state => *since,
            _ => {
                self.seen.insert(id, (state, now));
                now
            }
        }
    }

    pub fn since(&self, id: HostId, state: HostState) -> Option<i64> {
        self.seen.get(&id).filter(|(s, _)| *s == state).map(|(_, t)| *t)
    }

    /// Drops hosts that are gone.
    pub fn retain(&mut self, ids: &[HostId]) {
        self.seen.retain(|id, _| ids.contains(id));
    }
}

// ------------------------------------------------------------ autostart

/// The autostart file's name, in `~/.config/autostart` and `/etc/xdg/autostart`.
pub fn autostart_file_name() -> String {
    format!("{APP_ID}.desktop")
}

/// The per-user autostart entry. `exec` is the program to run (normally
/// `nightgrid`; an AppImage's own path when run from one).
pub fn autostart_entry(exec: &str) -> String {
    let exec = if exec.contains([' ', '"', '\\', '$', '`']) {
        format!("\"{}\"", exec.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`"))
    } else {
        exec.to_owned()
    };
    format!(
        "[Desktop Entry]\nType=Application\nName=Nightgrid\nComment=Start Nightgrid in the tray\nExec={exec} --hidden\nIcon={APP_ID}\nTerminal=false\nX-GNOME-Autostart-enabled=true\nX-KDE-autostart-after=panel\n"
    )
}

/// The per-user copy that turns a system-wide entry off (the freedesktop way).
pub fn autostart_override() -> String {
    "[Desktop Entry]\nType=Application\nName=Nightgrid\nHidden=true\n".into()
}

/// Whether a desktop entry is switched off (`Hidden=true`, or GNOME's
/// `X-GNOME-Autostart-enabled=false`).
pub fn entry_off(text: &str) -> bool {
    let mut in_main = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let (k, v) = (k.trim(), v.trim());
            if (k == "Hidden" && v.eq_ignore_ascii_case("true"))
                || (k == "X-GNOME-Autostart-enabled" && v.eq_ignore_ascii_case("false"))
            {
                return true;
            }
        }
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AutostartState {
    /// Nightgrid starts at login for this user.
    pub enabled: bool,
    /// A system-wide entry exists in `/etc/xdg/autostart`.
    pub system: bool,
}

/// The switch's state from the user's file and the system-wide one.
pub fn autostart_state(user: Option<&str>, system: Option<&str>) -> AutostartState {
    let enabled = match user {
        Some(u) => !entry_off(u),
        None => system.is_some_and(|s| !entry_off(s)),
    };
    AutostartState { enabled, system: system.is_some() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutostartWrite {
    /// Write the user's file with this text.
    Write(String),
    /// Remove the user's file.
    Remove,
}

/// What to do with the user's file to switch autostart `on` or off.
pub fn autostart_change(on: bool, system: Option<&str>, exec: &str) -> AutostartWrite {
    let system_on = system.is_some_and(|s| !entry_off(s));
    match (on, system.is_some()) {
        // The system entry starts it: drop any per-user override.
        (true, true) if system_on => AutostartWrite::Remove,
        (true, _) => AutostartWrite::Write(autostart_entry(exec)),
        (false, true) if system_on => AutostartWrite::Write(autostart_override()),
        (false, _) => AutostartWrite::Remove,
    }
}

// ------------------------------------------------------ packaged installs

/// Whether the system's package manager owns this install, from the
/// marker file and the environment variable.
pub fn packaged_from(env: Option<&str>, marker_exists: bool) -> bool {
    marker_exists || env.is_some_and(|v| v.trim() == "1")
}

/// Whether this install is managed by the system: the self-updater stays off.
pub fn packaged() -> bool {
    packaged_from(std::env::var(PACKAGED_ENV).ok().as_deref(), std::path::Path::new(PACKAGED_MARKER).exists())
}

#[cfg(test)]
mod tests;
