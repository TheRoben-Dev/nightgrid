# Add app cards: Plex, Jellyfin, the *arr apps and more

Bring other apps' live status into Nightgrid's Services board: what's playing on Plex, Jellyfin, Emby or Lightcone, the Sonarr and Radarr download queues, pending Overseerr requests, torrent and Usenet downloads, Immich, Nextcloud and Syncthing, NAS pools on TrueNAS, Synology and Unraid (or any NAS over read-only SNMP), your router and proxy, Grafana and Prometheus alerts, Frigate cameras, Gotify messages, game servers in AMP, Uptime Kuma monitors and links into Portainer. Keys and passwords stay in the OS keychain.

![Integrations feeding the Services board.](fig:ng-integrations)

## What you end up with

- One card per app on the [Services](view:services) board with its health, a summary line, counts and a list (now playing, queue, pending requests)
- The app's everyday buttons on the card: scan libraries, RSS sync, search missing, approve a request
- Anything that changes or removes something asked first, in a dialog that says what will happen

## Before you start

- The app running and reachable from this computer by its address (a LAN IP, a tailnet name or a reverse-proxy name).
- Its API key or login. Each type's help text in the editor says where the app keeps it.

## Part 1 · Add an integration

- [ ] [Services](view:services) → **Add integration**. The **NEW INTEGRATION** dialog groups types under Media, Media automation, Downloads, Files & photos, Storage, Network, Monitoring, Cameras, Docker and Games; **Find an app…** filters them.
- [ ] Pick the app. Fill in **URL** (the placeholder shows its usual port) and the **API key**, **Password** or token it asks for. **Name** is optional.
- [ ] Self-signed or internal certificate? Tick **Allow untrusted certificate**.
- [ ] **Test** reads the app once without saving; **Add** saves it.

## Part 2 · Media servers

- [ ] **Plex**: the Plex token. Open any item in Plex Web, **…** → **Get Info** → **View XML**, and copy the `X-Plex-Token` value from the address. Shows now playing, transcodes and the server version. Server setup: [Plex Media Server](kb:apps/plex).
- [ ] **Jellyfin** (Dashboard → API Keys → **+**) and **Emby** (Settings → Advanced → API Keys): now playing, transcodes, library counts and **Scan libraries**. See [Jellyfin](kb:apps/jellyfin).
- [ ] **Lightcone Server** (0.1.0-test.5 or newer): a read-only **Monitor key** from Lightcone → Settings → Server → Monitoring → **New monitor key** (`lcm_…`), and the companion's URL on port 8650 (`http://server01:8650`). Who is watching what on which device, direct play or transcode (hardware or CPU, and why), bandwidth, library counts and Lightcone's own warnings. Read-only, no actions. See [Lightcone Server stats](kb:apps/lightcone).
- [ ] **Tautulli** (Settings → Web Interface → API Key): Plex activity with quality, transcode decisions and bandwidth. Read-only.

## Part 3 · Media automation

- [ ] **Sonarr**, **Radarr** and **Lidarr** (each app's Settings → General → API Key): the download queue with progress, missing items and health warnings. **RSS sync** runs at once; **Search missing** asks first, because it searches every missing episode, movie or album and uses indexer API calls. **Remove** on a queue row stops the app tracking that download (the download client keeps it).
- [ ] **Prowlarr**: indexers, which ones are failing, and **Test indexers**.
- [ ] **Bazarr**: missing subtitles for episodes and movies, throttled providers and health issues.
- [ ] **Overseerr** and **Jellyseerr** (Settings → General → API Key): request counts and pending requests with **Approve** and **Decline** (decline asks first).
- [ ] Setting the stack up: [The *arr stack](kb:apps/arr-stack) and [Jellyseerr](kb:apps/jellyseerr).

## Part 4 · Downloads

- [ ] **qBittorrent**: the Web UI **Login name** and password (Tools → Options → Web UI). Leave both empty if the Web UI skips login for your network. Speeds, active and failed torrents, **Pause** or **Resume** per torrent, and **Pause all** (asks first) / **Resume all**.
- [ ] **Transmission**: a login only when RPC authentication is on. Speeds, torrents with progress and errors, **Start** or **Stop** per torrent, and **Stop all** (asks first) / **Start all**.
- [ ] **SABnzbd** (Config → General → Security → API Key) and **NZBGet** (**Control login** and **Control password** from Settings → Security): speed, the queue with progress and free disk, **Pause** or **Resume** per item or for the whole queue, and **Delete** an item. Pausing the whole queue and deleting ask first. See [SABnzbd Usenet downloader](kb:apps/sabnzbd).

## Part 5 · Files, photos, cameras and notifications

- [ ] **Immich** (Account Settings → API Keys → New API Key): photos, videos, storage used and background jobs (running, waiting, failed). Library size and jobs need an admin's key. See [Immich photo backup](kb:apps/immich).
- [ ] **Nextcloud**: an **Admin login name** and an **App password** (Personal settings → Security → Devices & sessions → Create new app password). Users, files, active users, shares, free space, load and pending app updates. See [Nextcloud](kb:apps/nextcloud).
- [ ] **Syncthing** (Actions → Settings → General → API Key): folders with their sync state, devices online and errors; **Rescan** a folder, **Rescan all**, and **Pause** (asks first) or **Resume** syncing with every device. See [Syncthing](kb:apps/syncthing).
- [ ] **Frigate**: port 5000 needs no login; the authenticated port 8971 needs a Frigate login. Cameras with frame rates (offline ones in red), detector speed, recording storage and the latest detections. See [Frigate NVR](kb:apps/frigate).
- [ ] **Gotify**: a **Client token** (Clients → Create client), not an app token. Health, apps and the latest messages with priority; **Delete** one, or **Delete all** (asks first).

## Part 6 · Storage, network and monitoring

- [ ] **TrueNAS** (top-right user menu → API Keys → Add): pools with health and how full they are, TrueNAS's own alerts, uptime, load and memory. See [Run a TrueNAS box alongside Nightgrid](kb:apps/truenas).
- [ ] **Synology DSM**: a **Login name** and password, on a separate account for Nightgrid. Volumes, disks with SMART problems, CPU, memory and temperature (volumes and disks need an administrator; the card names what DSM keeps from a regular user). With 2-step verification on, enter one current code under **2-step verification**: DSM then trusts Nightgrid and the code isn't asked again. See [A Synology NAS alongside Nightgrid](kb:apps/synology).
- [ ] **SNMP** (read-only, no app account): the NAS's address, an SNMPv3 user with **SHA + AES** and its passwords (or, less safely, a v2c community). On a Synology NAS: system, power and fan status, pools, disks with health, volumes, CPU and memory; other agents show volumes, CPU and memory. SNMP is UDP, which the built-in Tailscale doesn't carry.
- [ ] **Unraid** 7.2 or newer, or the Unraid Connect plugin (Settings → Management Access → API Keys): array state and capacity, each disk with status, temperature and errors, and containers and VMs running. See [An Unraid server alongside Nightgrid](kb:apps/unraid).
- [ ] **Proxmox Backup Server**: an API token (Configuration → Access Control → API Token → Add) with Datastore.Audit and Sys.Audit; enter its **Token id** (like `root@pam!nightgrid`) and **Token secret**. Datastores with usage and when they'll be full, and tasks that failed in the last day. See [Proxmox Backup Server](kb:apps/proxmox-backup-server).
- [ ] **OPNsense**: an **API key** and **API secret** (System → Access → Users → API keys). Gateways with delay and loss, firmware updates, and stopped services with **Start**. See [OPNsense firewall in a VM](kb:apps/opnsense).
- [ ] **UniFi Network** 9.0 or newer, with an API key (Network → Settings → Control Plane → Integrations → Create API Key) and optionally a **Site**. Devices (offline first) and clients, with **Restart** for a device (asks first). See [UniFi Network Application in Docker](kb:apps/unifi-network).
- [ ] **Nginx Proxy Manager**: its **Email** login and password. Proxy hosts with where they point, nginx errors and certificates expiring within two weeks; **Disable** (asks first) or **Enable** a host. See [Nginx Proxy Manager](kb:apps/nginx-proxy-manager).
- [ ] **Grafana**: a **Service account token** (Administration → Service accounts) with the Viewer role. Health, dashboards and alert rules firing or pending.
- [ ] **Prometheus**: scrape targets up and down with their errors, and alerts firing or pending. A login only if it sits behind basic auth; a password with no login is sent as a bearer token. See [Prometheus and Grafana](kb:apps/prometheus-grafana).

## Part 7 · Games, monitoring and Docker

- [ ] **AMP**: the panel address, **Login name** and password of an AMP user allowed to manage instances. The card lists instances with players, and start, stop and restart (stop and restart confirm by name). More in [Game server host](kb:guides/game-server-host).
- [ ] **Uptime Kuma**: no key needed. Make a status page in Kuma and enter its **Status page slug**. The card lists that page's monitors. See [Uptime Kuma](kb:apps/uptime-kuma).
- [ ] **Portainer**: pick the **Docker host** it manages, for "Open in Portainer" links on that host's containers (see [Portainer alongside Nightgrid](kb:apps/portainer)).
- [ ] **Pi-hole** and **AdGuard Home** have their own guide: [Control Pi-hole and AdGuard Home from Nightgrid](kb:howto/dns-dashboard).

#### Check

- [ ] Each card shows live data and a health state, not an error.

## Limits and gotchas

- **401** or **Unauthorized**: the key was copied with a space, or it was regenerated in the app. **…** on the card edits it: paste the key again and **Save**. **↻** reads it again; the app's name opens its web UI in your browser.
- **Certificate** errors with an internal CA: tick **Allow untrusted certificate** in the editor.
- Cards refresh while Services is open; they don't raise alerts. Add a plain service check on the same URL for alerts and uptime history (see [Watch services and expiry dates](kb:howto/service-checks)).
- Keys and passwords are included in profile exports only when you tick **Include saved passwords and tokens**.

## Related

- [Watch services and expiry dates](kb:howto/service-checks)
- [Control Pi-hole and AdGuard Home from Nightgrid](kb:howto/dns-dashboard)
- [Proxmox media server, run from Nightgrid](kb:guides/proxmox-media-server)
