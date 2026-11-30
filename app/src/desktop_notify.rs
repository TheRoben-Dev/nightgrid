//! Every desktop notification goes through [`show`] (D-210).
//!
//! On Linux it talks to the notification server directly so it can set the
//! `desktop-entry` hint (`dev.nightgrid.Nightgrid`, so Plasma and GNOME
//! group them under Nightgrid and let the person set sound and popups),
//! the app icon, urgency `critical` for critical alerts, and act on a
//! click: clicking an alert opens that alert in the app. Elsewhere the
//! notification plugin shows it as before.

use tauri::AppHandle;
#[cfg(not(target_os = "linux"))]
use tauri_plugin_notification::NotificationExt;

/// Sent to the window when an alert notification is clicked.
pub const EVENT_OPEN_ALERT: &str = "desktop://open-alert";

/// What a click on the notification opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Nothing,
    /// This alert, in the alerts panel.
    Alert(u32),
    /// The alerts panel (a batch of alerts).
    Alerts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    Critical,
}

pub fn show(app: &AppHandle, title: &str, body: &str, urgency: Urgency, click: Click) {
    #[cfg(target_os = "linux")]
    linux::show(app, title, body, urgency, click);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (urgency, click);
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            tracing::warn!("notification failed: {e}");
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::OnceLock;

    use nightgrid_core::desktop::APP_ID;
    use serde::Serialize;
    use tauri::{AppHandle, Emitter as _, Manager as _};

    use super::{Click, Urgency, EVENT_OPEN_ALERT};

    /// Notifications waiting for a click at once, at most (each waits on a
    /// thread until it's clicked or closed).
    const WAITING_MAX: usize = 16;
    static WAITING: AtomicUsize = AtomicUsize::new(0);

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct OpenAlert {
        alert_id: Option<u32>,
    }

    /// The icon: the installed theme icon named after the app id when a
    /// package put one there, else a copy of the app icon in the data folder
    /// (AppImage, development builds).
    fn icon(app: &AppHandle) -> String {
        static ICON: OnceLock<String> = OnceLock::new();
        ICON.get_or_init(|| {
            let themed = ["/usr/share/icons/hicolor", "/usr/local/share/icons/hicolor"]
                .iter()
                .any(|d| PathBuf::from(d).join("128x128/apps").join(format!("{APP_ID}.png")).is_file());
            if themed {
                return APP_ID.to_owned();
            }
            let Ok(dir) = app.path().app_data_dir() else { return APP_ID.to_owned() };
            let path = dir.join("notify-icon.png");
            if !path.is_file() {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(&path, include_bytes!("../icons/128x128.png"));
            }
            path.display().to_string()
        })
        .clone()
    }

    pub fn show(app: &AppHandle, title: &str, body: &str, urgency: Urgency, click: Click) {
        let mut n = notify_rust::Notification::new();
        n.appname("Nightgrid")
            .summary(title)
            .body(body)
            .icon(&icon(app))
            .hint(notify_rust::Hint::DesktopEntry(APP_ID.into()))
            .urgency(match urgency {
                Urgency::Normal => notify_rust::Urgency::Normal,
                Urgency::Critical => notify_rust::Urgency::Critical,
            });
        let wait = click != Click::Nothing && WAITING.fetch_add(1, Ordering::Relaxed) < WAITING_MAX;
        if click != Click::Nothing && !wait {
            WAITING.fetch_sub(1, Ordering::Relaxed);
        }
        if wait {
            // The spec reports a click on the notification itself as the
            // action "default", only when the notification offers it.
            n.action("default", "Open");
        }
        let app = app.clone();
        // Talking to the notification server blocks: never on the caller's thread.
        let spawned = std::thread::Builder::new().name("notify".into()).spawn(move || {
            match n.show() {
                Ok(handle) if wait => {
                    handle.wait_for_action(|action| {
                        if action == "default" {
                            crate::tray::show_main(&app);
                            let alert_id = match click {
                                Click::Alert(id) => Some(id),
                                _ => None,
                            };
                            let _ = app.emit(EVENT_OPEN_ALERT, OpenAlert { alert_id });
                        }
                    });
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("notification failed: {e}"),
            }
            if wait {
                WAITING.fetch_sub(1, Ordering::Relaxed);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("notification thread: {e}");
            if wait {
                WAITING.fetch_sub(1, Ordering::Relaxed);
            }
        }
    }
}
