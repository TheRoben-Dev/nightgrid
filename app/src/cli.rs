//! The command-line verbs (D-210): `hosts`, `status` and `tunnel`.
//!
//! They never open a window, start the app, take its single-instance lock
//! or touch the network. `hosts` reads the store read-only; `status` asks
//! the running copy over its user-only socket ([`crate::control`]) and
//! falls back to the store with every state unknown; `tunnel` needs the
//! running copy.

use std::time::Duration;

use nightgrid_core::desktop::{self, Invocation};
use nightgrid_core::store::Store;

use crate::control::{self, AskError, Request};

fn store() -> Result<Option<Store>, String> {
    let Some(dir) = crate::mcp_cmd::data_dir_guess() else { return Ok(None) };
    let path = dir.join("nightgrid.db");
    if !path.is_file() {
        return Ok(None);
    }
    Store::open_read_only(&path).map(Some).map_err(|e| format!("can't read {}: {e}", path.display()))
}

fn print_json<T: serde::Serialize>(v: &T) -> i32 {
    match serde_json::to_string(v) {
        Ok(s) => {
            println!("{s}");
            0
        }
        Err(e) => {
            eprintln!("nightgrid: {e}");
            1
        }
    }
}

fn hosts(json: bool) -> i32 {
    let (hosts, groups) = match store() {
        Ok(Some(s)) => match (s.list_hosts(), s.list_groups()) {
            (Ok(h), Ok(g)) => (h, g),
            (Err(e), _) | (_, Err(e)) => {
                eprintln!("nightgrid hosts: {e}");
                return 1;
            }
        },
        Ok(None) => (Vec::new(), Vec::new()),
        Err(e) => {
            eprintln!("nightgrid hosts: {e}");
            return 1;
        }
    };
    let lines = desktop::host_lines(&hosts, &groups);
    if json {
        return print_json(&lines);
    }
    for h in lines {
        println!("{}\t{}\t{}\t{}", h.id, h.name, h.address, h.group.unwrap_or_default());
    }
    0
}

fn offline_report() -> Result<desktop::StatusReport, String> {
    match store()? {
        None => Ok(desktop::offline_status(&[], &[])),
        Some(s) => {
            let hosts = s.list_hosts().map_err(|e| e.to_string())?;
            let tunnels = s.list_tunnels().map_err(|e| e.to_string())?;
            Ok(desktop::offline_status(&hosts, &tunnels))
        }
    }
}

fn status(json: bool) -> i32 {
    let report = match control::ask(&Request::Status, Duration::from_millis(800)) {
        Ok(r) if r.ok => r.status,
        Ok(r) => {
            eprintln!("nightgrid status: {}", r.message.unwrap_or_else(|| "refused".into()));
            None
        }
        Err(AskError::Failed(e)) => {
            eprintln!("nightgrid status: {e}; showing saved data only");
            None
        }
        Err(AskError::NotRunning) => None,
    };
    let report = match report.map(Ok).unwrap_or_else(offline_report) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("nightgrid status: {e}");
            return 1;
        }
    };
    if json {
        return print_json(&report);
    }
    for h in &report.hosts {
        let st = match h.state {
            desktop::HostState::Up => "up",
            desktop::HostState::Down => "down",
            desktop::HostState::Unknown => "unknown",
        };
        println!("{}\t{}\t{st}", h.id, h.name);
    }
    println!("alerts: {} active, {} critical", report.alerts.active, report.alerts.critical);
    for t in &report.tunnels {
        println!("tunnel {}\t{}\t{}", t.id, t.label, if t.running { "running" } else { "stopped" });
    }
    0
}

fn tunnel(start: bool, id: i32) -> i32 {
    match control::ask(&Request::Tunnel { start, id }, Duration::from_secs(3)) {
        Ok(r) => {
            let msg = r.message.unwrap_or_default();
            if r.ok {
                println!("{msg}");
                0
            } else {
                eprintln!("nightgrid tunnel: {msg}");
                1
            }
        }
        Err(AskError::NotRunning) => {
            eprintln!(
                "nightgrid tunnel: Nightgrid isn't running. Start it first (nightgrid --hidden starts it in the tray)."
            );
            3
        }
        Err(AskError::Failed(e)) => {
            eprintln!("nightgrid tunnel: {e}");
            1
        }
    }
}

/// Runs a command-line verb; returns the exit code. `None` for the app
/// itself (and `--mcp`, which `main` handles).
pub fn run(inv: &Invocation) -> Option<i32> {
    Some(match inv {
        Invocation::Hosts { json } => hosts(*json),
        Invocation::Status { json } => status(*json),
        Invocation::Tunnel { start, id } => tunnel(*start, *id),
        Invocation::Help => {
            print!("{}", desktop::USAGE);
            0
        }
        Invocation::Version => {
            println!("nightgrid {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Invocation::Usage(msg) => {
            eprintln!("{msg}\n\n{}", desktop::USAGE);
            2
        }
        Invocation::Gui { .. } | Invocation::Mcp => return None,
    })
}
