//! Per-platform webview workarounds. Runs first thing in `run()`, before any
//! threads exist, because it mutates the process environment.
//!
//! Linux/WebKitGTK rendering (D-211). Four modes, chosen in Settings →
//! Appearance and kept in a one-word file (`linux-render`) in the data folder
//! so it can be read before the webview starts:
//!
//! - `gpu`: DMA-BUF renderer on (WebKitGTK's fast path). On NVIDIA under
//!   Wayland also sets `__NV_DISABLE_EXPLICIT_SYNC=1`, the driver-side fix for
//!   the protocol errors / blank windows that made us turn DMA-BUF off.
//! - `compat`: DMA-BUF off. Works everywhere, but recent WebKitGTK copies each
//!   frame through the CPU on this path, so full-window animation is costly.
//! - `software`: accelerated compositing off (`WEBKIT_DISABLE_COMPOSITING_MODE`).
//!   Last resort for drivers where both GPU paths misbehave.
//! - `auto` (default): `gpu`, except `compat` on NVIDIA drivers older than
//!   555 with the closed kernel module (where explicit sync isn't there to
//!   turn off). The open module on a current driver is smooth on `gpu` and
//!   lags badly on `compat` (KDE Plasma 6, Wayland, tested 2026-12-01).
//!
//! Environment always wins over the setting: `WEBKIT_DISABLE_DMABUF_RENDERER`,
//! `WEBKIT_DISABLE_COMPOSITING_MODE` and `__NV_DISABLE_EXPLICIT_SYNC` set by
//! the user are never touched, and the older `NIGHTGRID_FORCE_DMABUF=1` /
//! `NIGHTGRID_DISABLE_DMABUF=1` pick `gpu` / `compat`.

// The planning code only runs on Linux; elsewhere it is exercised by tests.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum RenderMode {
    Auto,
    Gpu,
    Compat,
    Software,
}

impl RenderMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "auto" => Some(Self::Auto),
            "gpu" => Some(Self::Gpu),
            "compat" => Some(Self::Compat),
            "software" => Some(Self::Software),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gpu => "gpu",
            Self::Compat => "compat",
            Self::Software => "software",
        }
    }
}

/// What this process started with, for Settings and the UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RenderInfo {
    /// Whether the choice applies here at all (Linux only).
    pub supported: bool,
    /// The saved choice this process started with.
    pub chosen: RenderMode,
    /// The mode actually in effect (never `auto`).
    pub applied: RenderMode,
    /// The saved choice for the next start, when it differs from `chosen`.
    pub pending: Option<RenderMode>,
    /// An environment variable decided instead of the setting.
    pub env_override: Option<String>,
    pub nvidia: bool,
    pub wayland: bool,
    /// Frames take the slow path (DMA-BUF or compositing off): the UI stops
    /// full-window animation so the whole window isn't redrawn every frame.
    pub slow: bool,
}

/// The facts `plan` decides from. Pure so it can be tested.
#[derive(Debug, Clone, Copy, Default)]
pub struct Facts {
    pub user_dmabuf: bool,
    pub user_compositing: bool,
    pub user_nv_sync: bool,
    pub force_dmabuf: bool,
    pub disable_dmabuf: bool,
    pub nvidia: bool,
    /// NVIDIA's open kernel module, or a closed driver from 555 on.
    pub nvidia_modern: bool,
    pub wayland: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub applied: RenderMode,
    pub dmabuf_off: bool,
    pub compositing_off: bool,
    pub nv_sync_off: bool,
    pub env_override: Option<&'static str>,
}

pub fn plan(chosen: RenderMode, f: Facts) -> Plan {
    let (mode, env_override) = if f.disable_dmabuf {
        (RenderMode::Compat, Some("NIGHTGRID_DISABLE_DMABUF"))
    } else if f.force_dmabuf {
        (RenderMode::Gpu, Some("NIGHTGRID_FORCE_DMABUF"))
    } else {
        (chosen, None)
    };
    let applied = match mode {
        RenderMode::Auto if f.nvidia && !f.nvidia_modern => RenderMode::Compat,
        RenderMode::Auto => RenderMode::Gpu,
        m => m,
    };
    let env_override = env_override.or(match () {
        _ if f.user_compositing => Some("WEBKIT_DISABLE_COMPOSITING_MODE"),
        _ if f.user_dmabuf => Some("WEBKIT_DISABLE_DMABUF_RENDERER"),
        _ => None,
    });
    Plan {
        applied,
        dmabuf_off: applied == RenderMode::Compat && !f.user_dmabuf,
        compositing_off: applied == RenderMode::Software && !f.user_compositing,
        nv_sync_off: applied == RenderMode::Gpu && f.nvidia && f.wayland && !f.user_nv_sync,
        env_override,
    }
}

const FILE: &str = "linux-render";

/// From `/proc/driver/nvidia/version`: the open kernel module, or a driver
/// new enough (555+) for `__NV_DISABLE_EXPLICIT_SYNC`.
pub fn nvidia_modern(version_file: &str) -> bool {
    let line = version_file.lines().next().unwrap_or("");
    if line.contains("Open Kernel Module") {
        return true;
    }
    line.split_whitespace()
        .find_map(|w| w.split('.').next().filter(|_| w.contains('.')).and_then(|m| m.parse::<u32>().ok()))
        .is_some_and(|major| major >= 555)
}

fn data_dir() -> Option<std::path::PathBuf> {
    crate::mcp_cmd::data_dir_guess()
}

pub fn read_choice(dir: &Path) -> RenderMode {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|s| RenderMode::parse(&s)).unwrap_or(RenderMode::Auto)
}

pub fn write_choice(dir: &Path, mode: RenderMode) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FILE), mode.as_str())
}

/// WebKit treats a variable set to "0" as unset.
fn env_on(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v != "0")
}

static STARTED: OnceLock<RenderInfo> = OnceLock::new();

#[cfg(target_os = "linux")]
pub fn apply_webview_workarounds() {
    use std::env;
    let chosen = data_dir().map(|d| read_choice(&d)).unwrap_or(RenderMode::Auto);
    let nv = std::fs::read_to_string("/proc/driver/nvidia/version").ok();
    let facts = Facts {
        user_dmabuf: env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some(),
        user_compositing: env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_some(),
        user_nv_sync: env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_some(),
        force_dmabuf: env::var_os("NIGHTGRID_FORCE_DMABUF").is_some(),
        disable_dmabuf: env::var_os("NIGHTGRID_DISABLE_DMABUF").is_some(),
        // The proprietary and the open kernel modules both create this.
        nvidia: nv.is_some(),
        nvidia_modern: nv.as_deref().is_some_and(nvidia_modern),
        wayland: env::var_os("WAYLAND_DISPLAY").is_some() || env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland"),
    };
    let p = plan(chosen, facts);
    // SAFETY: called at startup before any other thread is spawned.
    unsafe {
        if p.dmabuf_off {
            env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        if p.compositing_off {
            env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
        if p.nv_sync_off {
            env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
        }
    }
    let slow = env_on("WEBKIT_DISABLE_DMABUF_RENDERER") || env_on("WEBKIT_DISABLE_COMPOSITING_MODE");
    let _ = STARTED.set(RenderInfo {
        supported: true,
        chosen,
        applied: p.applied,
        pending: None,
        env_override: p.env_override.map(String::from),
        nvidia: facts.nvidia,
        wayland: facts.wayland,
        slow,
    });
}

#[cfg(not(target_os = "linux"))]
pub fn apply_webview_workarounds() {}

/// The rendering this process started with, plus a choice saved since.
pub fn render_info() -> RenderInfo {
    let mut info = STARTED.get().cloned().unwrap_or(RenderInfo {
        supported: false,
        chosen: RenderMode::Auto,
        applied: RenderMode::Gpu,
        pending: None,
        env_override: None,
        nvidia: false,
        wayland: false,
        slow: false,
    });
    if info.supported {
        let saved = data_dir().map(|d| read_choice(&d)).unwrap_or(RenderMode::Auto);
        info.pending = (saved != info.chosen).then_some(saved);
    }
    info
}

/// Settings → Appearance → Linux rendering: saved for the next start.
#[tauri::command]
#[specta::specta]
pub fn render_mode_set(mode: RenderMode) -> crate::commands::CmdResult<RenderInfo> {
    let dir = data_dir().ok_or_else(|| crate::commands::CommandError::msg("no data folder"))?;
    write_choice(&dir, mode)
        .map_err(|e| crate::commands::CommandError::msg(format!("couldn't save the rendering choice: {e}")))?;
    Ok(render_info())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NV_WAYLAND: Facts = Facts {
        user_dmabuf: false,
        user_compositing: false,
        user_nv_sync: false,
        force_dmabuf: false,
        disable_dmabuf: false,
        nvidia: true,
        nvidia_modern: true,
        wayland: true,
    };

    #[test]
    fn auto_uses_gpu_except_on_old_closed_nvidia() {
        let p = plan(RenderMode::Auto, NV_WAYLAND);
        assert_eq!((p.applied, p.dmabuf_off, p.nv_sync_off), (RenderMode::Gpu, false, true));
        let p = plan(RenderMode::Auto, Facts { nvidia_modern: false, ..NV_WAYLAND });
        assert_eq!((p.applied, p.dmabuf_off), (RenderMode::Compat, true));
        let p = plan(RenderMode::Auto, Facts { nvidia: false, nvidia_modern: false, ..NV_WAYLAND });
        assert_eq!((p.applied, p.dmabuf_off, p.compositing_off, p.nv_sync_off), (RenderMode::Gpu, false, false, false));
    }

    #[test]
    fn reads_the_nvidia_version_file() {
        assert!(nvidia_modern("NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  570.86.16  Release Build  (dvs-builder@U16-I3-B03-4-3)  Thu Jan 23 22:48:53 UTC 2025\nGCC version: gcc 14.2.1"));
        assert!(nvidia_modern(
            "NVRM version: NVIDIA UNIX x86_64 Kernel Module  560.35.03  Fri Aug 16 21:39:15 UTC 2024"
        ));
        assert!(!nvidia_modern(
            "NVRM version: NVIDIA UNIX x86_64 Kernel Module  535.183.01  Sun May 12 19:39:15 UTC 2024"
        ));
        assert!(!nvidia_modern(""));
    }

    #[test]
    fn gpu_on_nvidia_wayland_disables_explicit_sync_only_there() {
        assert!(plan(RenderMode::Gpu, NV_WAYLAND).nv_sync_off);
        assert!(!plan(RenderMode::Gpu, Facts { wayland: false, ..NV_WAYLAND }).nv_sync_off);
        assert!(!plan(RenderMode::Gpu, Facts { user_nv_sync: true, ..NV_WAYLAND }).nv_sync_off);
        assert!(!plan(RenderMode::Gpu, NV_WAYLAND).dmabuf_off);
    }

    #[test]
    fn software_turns_compositing_off() {
        let p = plan(RenderMode::Software, Facts::default());
        assert_eq!((p.applied, p.compositing_off, p.dmabuf_off), (RenderMode::Software, true, false));
    }

    #[test]
    fn environment_wins() {
        let p = plan(RenderMode::Compat, Facts { user_dmabuf: true, ..NV_WAYLAND });
        assert!(!p.dmabuf_off);
        assert_eq!(p.env_override, Some("WEBKIT_DISABLE_DMABUF_RENDERER"));
        let p = plan(RenderMode::Compat, Facts { force_dmabuf: true, ..NV_WAYLAND });
        assert_eq!(p.applied, RenderMode::Gpu);
        assert_eq!(p.env_override, Some("NIGHTGRID_FORCE_DMABUF"));
        let p = plan(RenderMode::Gpu, Facts { disable_dmabuf: true, ..Facts::default() });
        assert!(p.dmabuf_off);
    }

    #[test]
    fn choice_round_trips_and_defaults_to_auto() {
        let dir = std::env::temp_dir().join(format!("ng-render-{}", std::process::id()));
        assert_eq!(read_choice(&dir), RenderMode::Auto);
        for m in [RenderMode::Gpu, RenderMode::Compat, RenderMode::Software, RenderMode::Auto] {
            write_choice(&dir, m).unwrap();
            assert_eq!(read_choice(&dir), m);
        }
        std::fs::write(dir.join(FILE), "nonsense").unwrap();
        assert_eq!(read_choice(&dir), RenderMode::Auto);
        let _ = std::fs::remove_dir_all(dir);
    }
}
