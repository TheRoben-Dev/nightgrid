//! NIGHTGRID core: UI-agnostic logic for the homelab command center.
//!
//! Everything that touches SSH, Docker, metrics, storage or secrets lives here
//! so it can be unit-tested without a webview. The Tauri crate (`app/`) is a
//! thin layer of commands and events over this crate.

// The DES (VNC, SNMP) and pixel loops read better with plain chunks.
#![allow(clippy::chunks_exact_to_as_chunks)]

pub mod access;
pub mod alerts;
pub mod automation;
pub mod backup;
pub mod backup_jobs;
pub mod backup_restore;
pub mod blueprint;
pub mod bookmarks;
pub mod broadcast;
pub mod capacity;
pub mod catalog;
pub mod cmdwidget;
pub mod compack;
pub mod components;
pub mod confdiff;
pub mod dashboard;
pub mod depgraph;
pub mod desktop;
pub mod device_labels;
pub mod diagnostics;
pub mod diskforecast;
pub mod docker;
pub mod drills;
pub mod edit_hook;
pub mod envvault;
pub mod error;
pub mod expiry;
pub mod files;
pub mod health_ignore;
pub mod helper;
pub mod holds;
pub mod hosts;
pub mod http;
pub mod integrations;
pub mod journal;
pub mod kbpack;
pub mod localshell;
pub mod logsearch;
pub mod logwatch;
pub mod mcp;
pub mod metrics;
pub mod mountkind;
pub mod netident;
pub mod netinv;
pub mod netlayout;
pub mod netmap;
pub mod netnets;
pub mod netperf;
pub mod netsec;
pub mod nettools;
pub mod node;
pub mod notes;
pub mod notify;
pub mod posture;
pub mod power;
pub mod power_schedule;
pub mod powercost;
pub mod proxmox;
pub mod quest;
pub mod questlog;
pub mod redact;
pub mod replay;
pub mod rotation;
pub mod secrets;
pub mod services;
pub mod settings;
pub mod silence;
pub mod sla;
pub mod snmp;
pub mod ssh;
pub mod stack_dirs;
pub mod starter_presets;
pub mod starters;
pub mod status_page;
pub mod storagelink;
pub mod store;
pub mod sync;
pub mod system;
pub mod tailnet;
pub mod term;
pub mod timeline;
pub mod tunnels;
pub mod uipack;
pub mod ups;
pub mod uptime;
pub mod vnc;
pub mod webui;
pub mod win;
pub mod words;

pub use error::{Error, Result};
