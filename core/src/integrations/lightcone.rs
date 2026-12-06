//! Lightcone Server: a self-hosted media server (a headless Jellyfin behind an
//! ASP.NET companion on port 8650). Plex-style server stats from the
//! companion's own read-only stats API (D-213): who is watching what, on which
//! device, direct play or transcode, bandwidth, library counts and the
//! server's health warnings.
//!
//! Auth is a "monitor key" (`lcm_…`) made in Lightcone → Settings → Server →
//! Monitoring, sent as a bearer token. It only opens `GET /api/stats*`, so the
//! card has no actions. The internal Jellyfin isn't exposed and isn't used:
//! the companion merges browser and TV-app streams Jellyfin can't see.
//!
//! `/api/stats` answers 200 even when the internal Jellyfin is down; sections
//! are then null or empty and `warnings` says why. Every section is read
//! leniently: a field Nightgrid can't read becomes its default rather than
//! failing the whole card.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::app::{cap_rows, plural, AppHealth, AppRow, AppRowState, AppStatus, Client};
use super::{http_error, Integration};
use crate::http::Method;

/// Where to make a key, in every auth error.
pub const KEY_HINT: &str = "Make a new monitor key in Lightcone → Settings → Server → Monitoring";

/// Any JSON value into `T`, or `T::default()` when it doesn't fit (null, a
/// changed type). Keeps one odd field from failing the whole card.
fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// Items of a list that fit `T`; the rest are skipped.
fn lenient_list<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Array(a) => a.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
        _ => Vec::new(),
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    #[serde(deserialize_with = "lenient")]
    pub server: Server,
    #[serde(deserialize_with = "lenient")]
    pub streams: Streams,
    #[serde(deserialize_with = "lenient_list")]
    pub sessions: Vec<Session>,
    #[serde(deserialize_with = "lenient")]
    pub libraries: Option<Libraries>,
    #[serde(deserialize_with = "lenient_list")]
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub name: Option<String>,
    pub version: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub update: Update,
    #[serde(deserialize_with = "lenient")]
    pub jellyfin: Engine,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Update {
    pub available: bool,
    pub latest: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Engine {
    pub state: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Streams {
    #[serde(deserialize_with = "lenient")]
    pub active: u64,
    #[serde(deserialize_with = "lenient")]
    pub transcode: u64,
    #[serde(deserialize_with = "lenient")]
    pub hw_transcode: u64,
    #[serde(deserialize_with = "lenient")]
    pub bandwidth_kbps: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub id: Option<String>,
    pub state: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub user: User,
    #[serde(deserialize_with = "lenient")]
    pub device: Device,
    #[serde(deserialize_with = "lenient")]
    pub item: Item,
    #[serde(deserialize_with = "lenient")]
    pub progress: Option<f64>,
    pub play_method: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub transcode: Option<Transcode>,
    #[serde(deserialize_with = "lenient")]
    pub media: Option<Media>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct User {
    pub name: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    pub name: Option<String>,
    pub client: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub title: Option<String>,
    pub display: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transcode {
    pub hardware: Option<String>,
    pub video_codec: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub height: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    pub reasons: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Media {
    pub video_codec: Option<String>,
    pub resolution: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub hdr: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Libraries {
    #[serde(deserialize_with = "lenient")]
    pub totals: Totals,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Totals {
    #[serde(deserialize_with = "lenient")]
    pub movies: u64,
    #[serde(deserialize_with = "lenient")]
    pub shows: u64,
    #[serde(deserialize_with = "lenient")]
    pub episodes: u64,
    #[serde(deserialize_with = "lenient")]
    pub albums: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Warning {
    pub level: String,
    pub code: String,
    pub message: String,
}

fn some(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// "Direct play · 1080p", "Transcode (QSV) · 4K hevc HDR → 800p h264".
fn method(x: &Session) -> String {
    let media = x.media.as_ref();
    let res = media.and_then(|m| some(&m.resolution));
    let hdr = media.and_then(|m| m.hdr) == Some(true);
    match x.play_method.as_deref().unwrap_or("") {
        "transcode" => {
            let t = x.transcode.as_ref();
            let hw = t.and_then(|t| some(&t.hardware)).map(str::to_ascii_uppercase);
            let mut out = format!("Transcode ({})", hw.as_deref().unwrap_or("CPU"));
            let from: Vec<&str> =
                [res, media.and_then(|m| some(&m.video_codec)), hdr.then_some("HDR")].into_iter().flatten().collect();
            let to: Vec<String> = [
                t.and_then(|t| t.height).filter(|h| *h > 0).map(|h| format!("{h}p")),
                t.and_then(|t| some(&t.video_codec)).map(str::to_owned),
            ]
            .into_iter()
            .flatten()
            .collect();
            match (from.is_empty(), to.is_empty()) {
                (_, true) if !from.is_empty() => out.push_str(&format!(" · {}", from.join(" "))),
                (false, false) => out.push_str(&format!(" · {} → {}", from.join(" "), to.join(" "))),
                (true, false) => out.push_str(&format!(" · → {}", to.join(" "))),
                _ => {}
            }
            if let Some(why) = t.map(|t| reasons(&t.reasons)).filter(|r| !r.is_empty()) {
                out.push_str(&format!(" ({why})"));
            }
            out
        }
        m => {
            let mut out = match m {
                "directstream" => "Direct stream",
                _ => "Direct play",
            }
            .to_owned();
            let extra: Vec<&str> = [res, hdr.then_some("HDR")].into_iter().flatten().collect();
            if !extra.is_empty() {
                out.push_str(&format!(" · {}", extra.join(" ")));
            }
            out
        }
    }
}

/// `VideoCodecNotSupported` → "video codec not supported", joined.
fn reasons(r: &[String]) -> String {
    r.iter()
        .take(3)
        .map(|x| {
            let mut s = String::new();
            for (i, c) in x.chars().enumerate() {
                if c.is_ascii_uppercase() && i > 0 {
                    s.push(' ');
                }
                s.push(c.to_ascii_lowercase());
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn row(x: &Session) -> AppRow {
    let user = some(&x.user.name).or(some(&x.user.username)).unwrap_or("Someone");
    let device = some(&x.device.name);
    let mut meta = vec![user.to_owned()];
    if let Some(d) = device {
        meta.push(d.to_owned());
    }
    if let Some(c) = some(&x.device.client).filter(|c| Some(*c) != device) {
        meta.push(c.to_owned());
    }
    let state = x.state.as_deref().unwrap_or("playing");
    if state == "buffering" {
        meta.push("buffering".into());
    }
    meta.push(method(x));
    let title = some(&x.item.display).or(some(&x.item.title)).unwrap_or("Something");
    AppRow::new(
        x.id.clone().unwrap_or_default(),
        title,
        meta.join(" · "),
        if state == "playing" { AppRowState::Active } else { AppRowState::Idle },
    )
    .progress(x.progress)
}

pub fn build(s: &Stats) -> AppStatus {
    let st = &s.streams;
    let summary = if st.active == 0 {
        "Idle".to_owned()
    } else if st.transcode > 0 {
        format!("{} · {} transcoding ({} HW)", plural(st.active, "stream"), st.transcode, st.hw_transcode)
    } else {
        format!("{} · all direct", plural(st.active, "stream"))
    };
    let mut out = AppStatus::new(summary)
        .tile("Streams", st.active)
        .tile("Bandwidth", format!("{:.1} Mbps", st.bandwidth_kbps.unwrap_or(0.0).max(0.0) / 1000.0));
    if let Some(l) = &s.libraries {
        let t = &l.totals;
        out = out.tile("Movies", t.movies).tile("Shows", t.shows).tile("Episodes", t.episodes);
        if t.albums > 0 {
            out = out.tile("Albums", t.albums);
        }
    }
    let mut rows: Vec<AppRow> = s.sessions.iter().map(row).collect();
    out.more = cap_rows(&mut rows);
    out.rows_title = "Now playing".into();
    out.rows = rows;

    out.version = some(&s.server.version).map(|v| match some(&s.server.jellyfin.version) {
        Some(j) => format!("{v} (Jellyfin {j})"),
        None => v.to_owned(),
    });
    let ready = s.server.jellyfin.state.as_deref() == Some("ready");
    for w in &s.warnings {
        let msg = w.message.trim();
        if msg.is_empty() {
            continue;
        }
        match w.level.as_str() {
            "error" | "warn" => out = out.warn(msg),
            // Info is shown but doesn't turn the card yellow.
            _ => out.notes.push(msg.to_owned()),
        }
    }
    if !ready && !s.warnings.iter().any(|w| w.code == "jellyfin-down") {
        let state = some(&s.server.jellyfin.state).unwrap_or("unknown");
        out = out.warn(format!("The media engine isn't ready ({state})"));
    }
    if !ready {
        out.health = out.health.max(AppHealth::Warn);
    }
    if s.server.update.available && !s.warnings.iter().any(|w| w.code == "update-available") {
        out.notes.push(match some(&s.server.update.latest) {
            Some(v) => format!("Lightcone Server {v} is available"),
            None => "A Lightcone Server update is available".into(),
        });
    }
    out
}

/// The user-facing error for a non-2xx answer from `/api/stats`. Only our own
/// words and the known error codes go in: never the body or the key.
pub fn error(status: u16, body: &[u8]) -> String {
    let code = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    match (status, code.as_str()) {
        (401, "not-paired") => format!("Lightcone got no monitor key (HTTP 401). {KEY_HINT}"),
        (401, _) => format!("Lightcone refused the monitor key: it's wrong or was revoked (HTTP 401). {KEY_HINT}"),
        (403, _) => "Lightcone refused this request for a monitor key (HTTP 403): Nightgrid asked for a path \
                     outside /api/stats, please report it"
            .into(),
        (404, _) => "Lightcone answered 404 on /api/stats: Update Lightcone Server to use stats \
                     (0.1.0-test.5 or later), or check the URL"
            .into(),
        (s, _) => http_error("Lightcone", s),
    }
}

/// Removes the key from text that might echo it (a proxy's error page in a
/// transport error), in case one ever does.
fn redact(text: String, key: &str) -> String {
    if key.len() >= 8 && text.contains(key) {
        text.replace(key, "lcm_…")
    } else {
        text
    }
}

pub async fn status(i: &Integration, key: &str) -> Result<AppStatus, String> {
    let c = Client::new(i, "Lightcone").header("Authorization", format!("Bearer {key}"));
    let r = c.send(Method::Get, "/api/stats", None).await.map_err(|e| redact(e, key))?;
    if !r.ok() {
        return Err(error(r.status, &r.body));
    }
    let stats: Stats = serde_json::from_slice(&r.body)
        .map_err(|_| "Lightcone sent something that isn't its stats JSON: check the URL (port 8650)".to_owned())?;
    Ok(build(&stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::app::testing::{integration, serve};
    use crate::integrations::IntegrationKind;

    fn fixture(s: &str) -> Stats {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn busy() {
        let st = build(&fixture(include_str!("fixtures/lightcone_stats_busy.json")));
        assert_eq!(st.summary, "2 streams · 1 transcoding (1 HW)");
        assert_eq!(st.version.as_deref(), Some("0.1.0-test.5 (Jellyfin 10.11.4)"));
        let tiles: Vec<_> = st.tiles.iter().map(|t| (t.label.as_str(), t.value.as_str())).collect();
        assert_eq!(
            tiles,
            [("Streams", "2"), ("Bandwidth", "28.6 Mbps"), ("Movies", "812"), ("Shows", "64"), ("Episodes", "2931")]
        );
        assert_eq!(st.rows_title, "Now playing");
        assert_eq!(st.rows.len(), 2);
        let (a, b) = (&st.rows[0], &st.rows[1]);
        assert_eq!(a.id, "5f1c");
        assert_eq!(a.title, "Example Show · S01E01 · Pilot");
        assert_eq!(
            a.meta,
            "Alex · Living room Deck · Lightcone · Transcode (QSV) · 4K hevc HDR → 800p h264 (video codec not supported)"
        );
        assert_eq!(a.state, AppRowState::Active);
        assert!((a.progress.unwrap() - 16.7).abs() < 0.01);
        assert_eq!(b.title, "A Film (2019)");
        assert_eq!(b.meta, "Sam · Firefox · Lightcone Web · Direct play · 1080p");
        assert_eq!(b.state, AppRowState::Idle);
        assert!((b.progress.unwrap() - 37.5).abs() < 0.01);
        // Info is listed but leaves the card green; no actions on a read-only key.
        assert_eq!(st.notes, ["1 file waits in the Inbox for a decision."]);
        assert_eq!(st.health, AppHealth::Ok);
        assert!(st.actions.is_empty());
    }

    #[test]
    fn idle_with_engine_down() {
        let st = build(&fixture(include_str!("fixtures/lightcone_stats_idle.json")));
        assert_eq!(st.summary, "Idle");
        let labels: Vec<_> = st.tiles.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["Streams", "Bandwidth"], "no library tiles while libraries is null");
        assert_eq!(st.tiles[1].value, "0.0 Mbps");
        assert!(st.rows.is_empty());
        assert_eq!(st.health, AppHealth::Warn);
        assert_eq!(
            st.notes,
            [
                "The media engine isn't running: Jellyfin did not answer on its internal port.",
                "Lightcone Server 0.1.0-test.6 is available"
            ]
        );
        assert_eq!(st.version.as_deref(), Some("0.1.0-test.5"));
    }

    #[test]
    fn lenient_parsing() {
        // Odd types, unknown fields and missing sections don't fail the card.
        let s = fixture(
            r#"{"server":{"version":"0.2.0","jellyfin":{"state":"ready"}},"streams":{"active":1,"transcode":1,"bandwidthKbps":"x"},
                "sessions":[{"id":"a","state":"buffering","user":{"name":"Alex"},"device":{"name":"TV","client":"TV"},
                  "item":{"display":"Song"},"progress":null,"playMethod":"transcode","transcode":{"hardware":null},"media":null,"new":1},
                  "not a session"],
                "libraries":{"totals":{"movies":1,"shows":0,"episodes":0,"albums":3}},
                "warnings":[{"level":"warn","code":"cpu-transcode","message":"Transcoding on the CPU"},7]}"#,
        );
        let st = build(&s);
        assert_eq!(st.rows.len(), 1);
        assert_eq!(st.rows[0].meta, "Alex · TV · buffering · Transcode (CPU)");
        assert_eq!(st.rows[0].state, AppRowState::Idle);
        assert_eq!(st.rows[0].progress, None);
        assert_eq!(st.tiles.last().map(|t| (t.label.as_str(), t.value.as_str())), Some(("Albums", "3")));
        assert_eq!(st.health, AppHealth::Warn);
        assert_eq!(st.summary, "1 stream · 1 transcoding (0 HW)");
        let empty = build(&fixture("{}"));
        assert_eq!(empty.summary, "Idle");
        assert_eq!(empty.health, AppHealth::Warn, "an engine state we can't read isn't healthy");
    }

    #[test]
    fn errors() {
        assert!(error(401, br#"{"error":"bad-token"}"#).contains(KEY_HINT));
        assert!(error(401, br#"{"error":"not-paired"}"#).contains("no monitor key"));
        assert!(error(401, b"").contains(KEY_HINT));
        assert!(error(403, b"{}").contains("HTTP 403"));
        assert!(error(404, b"").contains("Update Lightcone Server to use stats"));
        assert_eq!(error(502, b"lcm_secret"), "Lightcone answered HTTP 502");
        assert_eq!(redact("refused lcm_abcdefghijk".into(), "lcm_abcdefghijk"), "refused lcm_…");
    }

    const KEY: &str = "lcm_TESTKEYxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

    #[tokio::test]
    async fn polls_stats_with_bearer_key() {
        let body = include_str!("fixtures/lightcone_stats_busy.json");
        let (url, seen) = serve(1, move |_, path, _, _| match path {
            "/api/stats" => (200, vec![], body.into()),
            _ => (404, vec![], String::new()),
        })
        .await;
        let st = status(&integration(IntegrationKind::Lightcone, &url), KEY).await.unwrap();
        assert_eq!(st.rows.len(), 2);
        let seen = seen.await.unwrap();
        assert_eq!(seen[0].path, "/api/stats");
        assert!(seen[0]
            .head
            .to_ascii_lowercase()
            .contains(&format!("authorization: bearer {}", KEY.to_ascii_lowercase())));
    }

    #[tokio::test]
    async fn bad_token_never_shows_the_key() {
        // The server echoing the key back must not put it in the error.
        let (url, _) = serve(1, |_, _, _, _| (401, vec![], format!(r#"{{"error":"bad-token","key":"{KEY}"}}"#))).await;
        let e = status(&integration(IntegrationKind::Lightcone, &url), KEY).await.unwrap_err();
        assert!(e.contains(KEY_HINT), "{e}");
        assert!(!e.contains(KEY) && !e.contains("lcm_TEST"), "{e}");
    }

    #[tokio::test]
    async fn old_server_and_down_server() {
        let (url, _) = serve(1, |_, _, _, _| (404, vec![], String::new())).await;
        let e = status(&integration(IntegrationKind::Lightcone, &url), KEY).await.unwrap_err();
        assert!(e.contains("Update Lightcone Server to use stats"), "{e}");
        // Nothing listening: a transport error, still without the key.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let e = status(&integration(IntegrationKind::Lightcone, &format!("http://127.0.0.1:{port}")), KEY)
            .await
            .unwrap_err();
        assert!(!e.is_empty() && !e.contains(KEY), "{e}");
    }
}
