# Lightcone Server stats

Lightcone Server is a self-hosted media server: a Jellyfin engine that stays inside the server, behind a companion app on port **8650** that serves the web app, the TV apps and a small read-only stats API. Nightgrid's **Lightcone** card reads that API for Plex-style server stats: who is watching what, on which device, direct play or transcode, bandwidth, library counts and the server's own health warnings.

## What you end up with

- A Lightcone card on [Services](view:services) with streams, bandwidth and library tiles
- One row per stream: what's playing, who, on which device, progress, and how it plays
- Lightcone's warnings (engine down, disk low, failed tasks, CPU transcoding, files waiting in the Inbox) on the card

## Before you start

- Lightcone Server **0.1.0-test.5 or newer**. Older servers have no stats API and answer 404.
- The companion's address from the computer running Nightgrid, like `http://server01:8650`. Only the companion port is needed; the internal Jellyfin isn't exposed and Nightgrid never talks to it.

## Part 1 · Make a monitor key

- [ ] In the Lightcone web app: **Settings → Server → Monitoring → New monitor key**. Name it after the computer, like "Nightgrid on my laptop".
- [ ] Copy the key. It starts with `lcm_` and is shown once.

A monitor key is read-only: it opens `GET /api/stats` and nothing else, so it can't play, change or delete anything. Revoke it on the same page to cut Nightgrid off.

## Part 2 · Add the card

- [ ] [Services](view:services) → **Add integration** → **Lightcone** (under Media).
- [ ] **URL**: `http://server01:8650` (http or https, the port, no path).
- [ ] **Monitor key**: paste the `lcm_…` key. It's kept in the OS keychain only, never in the database, profile exports or logs.
- [ ] **Test**, then **Add**.

#### Check

- [ ] Start something on a TV or in a browser. Within one poll it shows as a row with progress, and the Streams tile counts it.

## What the card shows

Nightgrid polls `GET /api/stats` (the full snapshot) at its usual interval. Lightcone caches library counts for 2 minutes and activity for 20 seconds, so polling costs the server very little.

- **Summary**: "Idle", "2 streams · all direct" or "2 streams · 1 transcoding (1 HW)".
- **Tiles**: Streams, Bandwidth (Mbps), then Movies, Shows and Episodes, and Albums when there's music. The library tiles are left out while Lightcone can't count the libraries (engine down).
- **Rows** (Now playing), playing first: the title ("Show · S01E01 · Pilot", "A Film (2019)"), then the user, the device and its app, and how it plays:
  - **Direct play** or **Direct stream**, with the resolution and HDR: "Direct play · 1080p".
  - **Transcode (QSV)**, **Transcode (VAAPI)**, **Transcode (NVENC)**, or **Transcode (CPU)** when no GPU does it, with source → target: "4K hevc HDR → 800p h264", and why it transcodes: "(video codec not supported)".
  - Playing rows are active; paused and buffering ones are idle.
- **Version**: the Lightcone Server version and its Jellyfin engine version, plus a note when an update is out.
- **Notes**: each Lightcone warning, word for word. Errors and warnings turn the card yellow; info (an update, a file in the Inbox) is listed but leaves it green.

The card turns yellow when the engine isn't ready (starting, restarting or down) even if the stats answer. A red card with an error means Nightgrid couldn't read the stats at all.

## Limits and gotchas

- **"refused the monitor key … (HTTP 401)"**: the key is wrong or was revoked. Make a new monitor key in Lightcone → Settings → Server → Monitoring and paste it into the integration (Edit).
- **"got no monitor key (HTTP 401)"**: the key field was empty when saved. Edit the integration and paste the key.
- **"answered 404 on /api/stats"**: the server is older than 0.1.0-test.5. Update Lightcone Server to use stats, or check that the URL points at port 8650 and has no path.
- **HTTP 403**: the key was used outside `/api/stats`. Nightgrid only asks for that path, so report it.
- **Timed out / connection refused**: the companion isn't running or the port isn't reachable from this computer. Check the container on [Docker](view:docker) and the firewall.
- **"The media engine isn't running" (`jellyfin-down`)**: the companion answers but its internal Jellyfin doesn't. Streams and library tiles are empty until it's back; restart the Lightcone container and read its log.
- Lightcone sees streams from the web app and the TV apps together, including ones Jellyfin's own session list misses, which is why Nightgrid uses Lightcone's API and not a Jellyfin integration pointed at the engine.

## Related

- [Add app cards](kb:howto/integrations)
- [Jellyfin media server](kb:apps/jellyfin)
