/**
 * Browser-only stand-in for integrations, with canned Plex, AMP and Uptime
 * Kuma statuses, plus a Pi-hole whose blocking, lists and records change in memory, for `pnpm dev`, tests and screenshots.
 */
import type {
  AmpAction,
  AppStatus_Serialize as AppStatus,
  DnsAction_Deserialize as DnsAction,
  DnsStatus_Serialize as DnsStatus,
  IntegrationInput_Deserialize as IntegrationInput,
  IntegrationStatus_Serialize as IntegrationStatus,
  IntegrationView_Serialize as IntegrationView,
} from "./bindings";

let nextId = 1;
const secrets = new Map<number, string>();
/** Synology integrations DSM trusts (2-step device token saved). */
const trusted = new Set<number>();
let list: IntegrationView[] = [];

const add = (input: IntegrationInput, secret?: string) => {
  const id = nextId++;
  if (secret) secrets.set(id, secret);
  const v: IntegrationView = {
    integration: {
      id,
      kind: input.kind ?? "plex",
      name: input.name ?? "",
      baseUrl: (input.baseUrl ?? "").replace(/\/+$/, ""),
      username: input.username ?? "",
      slug: input.slug ?? "",
      endpointId: input.endpointId ?? 0,
      hostId: input.hostId ?? null,
      allowUntrusted: !!input.allowUntrusted,
    },
    hasSecret: secrets.has(id),
    trustedDevice: false,
  };
  list = [...list, v];
  return v;
};

add({ kind: "plex", name: "Plex", baseUrl: "http://server01:32400" }, "token");
add({ kind: "amp", name: "Game servers", baseUrl: "http://server01:8080", username: "admin" }, "pw");
add({ kind: "kuma", name: "Uptime Kuma", baseUrl: "http://server02:3001", slug: "home" });
add({ kind: "pihole", name: "Pi-hole", baseUrl: "http://192.168.1.2" }, "pw");
add({ kind: "jellyfin", name: "Jellyfin", baseUrl: "http://server01:8096" }, "key");
add({ kind: "lightcone", name: "Lightcone", baseUrl: "http://server01:8650" }, "lcm_mock");
add({ kind: "sonarr", name: "Sonarr", baseUrl: "http://server01:8989" }, "key");
add({ kind: "overseerr", name: "Requests", baseUrl: "http://server01:5055" }, "key");
add({ kind: "qbittorrent", name: "qBittorrent", baseUrl: "http://server01:8080", username: "admin" }, "pw");
add({ kind: "syncthing", name: "Syncthing", baseUrl: "http://server01:8384" }, "key");
// 2-step on: asks for a code until "Enter 2-step code" trusts this computer.
add({ kind: "synology", name: "NAS (DSM)", baseUrl: "https://nas.lan:5001", username: "nightgrid" }, "pw");
add({ kind: "snmp", name: "NAS (SNMP)", baseUrl: "snmp://nas.lan", username: "nightgrid", slug: "sha-aes" }, "authpass1\nprivpass1");

const now = () => Date.now() / 1000;
const dns: DnsStatus & { pausedUntil: number | null } = {
  version: "v6.1",
  blocking: true,
  resumesIn: null,
  pausedUntil: null,
  queries: 48213,
  blocked: 6120,
  percentBlocked: 12.69,
  clients: 14,
  onLists: 167820,
  topBlocked: [
    { domain: "ads.example.net", count: 812 },
    { domain: "telemetry.example.org", count: 301 },
    { domain: "metrics.example.com", count: 122 },
  ],
  lists: [
    { url: "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts", name: "Steven Black", enabled: true, allow: false, entries: 160213, updated: now() - 3600 * 20 },
    { url: "https://example.com/extra-block.txt", name: "Extra", enabled: false, allow: false, entries: 7607, updated: now() - 86400 * 3 },
    { url: "https://example.com/allow.txt", name: "Allowed", enabled: true, allow: true, entries: 12, updated: now() - 86400 },
  ],
  records: [
    { domain: "nas.lan", answer: "192.168.1.10" },
    { domain: "server01.lan", answer: "192.168.1.11" },
  ],
};

function dnsStatus(): DnsStatus {
  if (dns.pausedUntil && dns.pausedUntil <= now()) {
    dns.blocking = true;
    dns.pausedUntil = null;
  }
  const { pausedUntil, ...rest } = dns;
  return { ...rest, resumesIn: pausedUntil ? Math.ceil(pausedUntil - now()) : null, lists: dns.lists.map((l) => ({ ...l })), records: dns.records.map((r) => ({ ...r })) };
}

const amp = [
  { name: "Minecraft01", friendlyName: "Survival World", module: "Minecraft", running: true, state: "ready", users: 3, maxUsers: 20, cpuPercent: 12, memoryMb: 3072 },
  { name: "Valheim01", friendlyName: "Valheim", module: "Generic", running: false, state: "stopped", users: null, maxUsers: null, cpuPercent: null, memoryMb: null },
];

const act = (id: string, label: string, confirm: string | null = null) => ({ id, label, confirm });
let pending = [
  { id: "7", title: "A Film (2019)", meta: "Movie · 4K · by alice" },
  { id: "8", title: "Example Show (2021)", meta: "Series · 2 seasons · by bob" },
];
let queue = [
  { id: "101", title: "Example Show · S02E05 · The Fifth One", meta: "downloading · 1.0 GB · 12m 30s left", state: "active" as const, progress: 75 },
  { id: "102", title: "Example Show · S02E06 · Six", meta: "importPending · 1.0 GB · No files found are eligible for import", state: "warn" as const, progress: 100 },
];

function appStatus(kind: string): AppStatus {
  const base = { version: null, health: "ok" as const, tiles: [], rowsTitle: "", rows: [], more: 0, notes: [], actions: [] };
  switch (kind) {
    case "synology":
      return {
        ...base,
        version: "DSM 7.2.2-72806 (DS920+)",
        summary: "1 volume · 4 disks",
        tiles: [
          { label: "Volumes", value: "1" },
          { label: "Disks", value: "4" },
          { label: "Temp", value: "41 °C" },
          { label: "CPU", value: "6 %" },
          { label: "Memory", value: "31 %" },
        ],
        rowsTitle: "Volumes",
        rows: [{ id: "volume_1", title: "volume 1", meta: "normal · 7.2 TB of 10.9 TB used (66 %)", state: "ok", progress: 66, actions: [] }],
      };
    case "snmp":
      return {
        ...base,
        health: "warn",
        version: "DSM 7.2.2-72806 (DS920+)",
        summary: "1 pool · 4 disks (1 with problems)",
        tiles: [
          { label: "Disks", value: "4" },
          { label: "Temp", value: "41 °C" },
          { label: "CPU", value: "6 %" },
          { label: "Memory", value: "31 %" },
          { label: "Up", value: "12d 4h" },
        ],
        rowsTitle: "Storage",
        rows: [
          { id: "raid0", title: "Storage Pool 1", meta: "normal · 7.2 TB of 10.9 TB used (66 %)", state: "ok", progress: 66, actions: [] },
          { id: "hr31", title: "/volume1", meta: "7.1 TB of 10.5 TB used (68 %)", state: "ok", progress: 68, actions: [] },
        ],
        notes: ["Drive 3 (WD40EFRX): health warning"],
      };
    case "jellyfin":
    case "emby":
      return {
        ...base,
        version: "10.10.7",
        summary: "2 streams · 1 transcoding",
        tiles: [
          { label: "Streams", value: "2" },
          { label: "Transcoding", value: "1" },
          { label: "Movies", value: "412" },
          { label: "Series", value: "37" },
        ],
        rowsTitle: "Now playing",
        rows: [
          { id: "s1", title: "Example Show · S2E5 · The Fifth One", meta: "alice · Living Room TV · TRANSCODE", state: "active", progress: 25, actions: [] },
          { id: "s2", title: "A Film (2019)", meta: "bob · Web · DirectPlay", state: "idle", progress: 61, actions: [] },
        ],
        actions: [act("scan", "Scan libraries")],
      };
    case "lightcone":
      return {
        ...base,
        version: "0.1.0-test.5 (Jellyfin 10.11.4)",
        summary: "2 streams · 1 transcoding (1 HW)",
        tiles: [
          { label: "Streams", value: "2" },
          { label: "Bandwidth", value: "28.6 Mbps" },
          { label: "Movies", value: "812" },
          { label: "Shows", value: "64" },
          { label: "Episodes", value: "2931" },
        ],
        rowsTitle: "Now playing",
        rows: [
          { id: "5f1c", title: "Example Show · S01E01 · Pilot", meta: "Alex · Living room Deck · Lightcone · Transcode (QSV) · 4K hevc HDR → 800p h264 (video codec not supported)", state: "active", progress: 16.7, actions: [] },
          { id: "77aa", title: "A Film (2019)", meta: "Sam · Firefox · Lightcone Web · Direct play · 1080p", state: "idle", progress: 37.5, actions: [] },
        ],
        notes: ["1 file waits in the Inbox for a decision."],
      };
    case "overseerr":
    case "jellyseerr":
      return {
        ...base,
        version: "1.33.2",
        summary: `${pending.length} pending · 30 available`,
        tiles: [
          { label: "Pending", value: String(pending.length) },
          { label: "Processing", value: "3" },
          { label: "Available", value: "30" },
          { label: "Total", value: "40" },
        ],
        rowsTitle: "Pending requests",
        rows: pending.map((p) => ({ ...p, state: "idle" as const, progress: null, actions: [act("approve", "Approve"), act("decline", "Decline", `Decline the request for "${p.title}"?`)] })),
      };
    case "qbittorrent":
      return {
        ...base,
        version: "v5.0.2",
        summary: "2 active torrents · ↓ 2.0 MB/s · ↑ 1.0 KB/s",
        tiles: [
          { label: "Down", value: "2.0 MB/s" },
          { label: "Up", value: "1.0 KB/s" },
          { label: "Active", value: "2" },
          { label: "Errored", value: "0" },
        ],
        rowsTitle: "Active",
        rows: [
          { id: "aa11", title: "debian-13.0.0-amd64-netinst.iso", meta: "downloading · ↓ 2.0 MB/s · 5m 00s left", state: "active", progress: 50, actions: [act("stop", "Pause")] },
          { id: "bb22", title: "ubuntu-24.04-desktop-amd64.iso", meta: "uploading · ↑ 1.0 KB/s", state: "ok", progress: 100, actions: [act("stop", "Pause")] },
        ],
        actions: [act("stop-all", "Pause all", "Pause every torrent in qBittorrent?"), act("start-all", "Resume all")],
      };
    case "syncthing":
      return {
        ...base,
        version: "v1.29.2",
        health: "warn",
        summary: "1/3 folders up to date · 1/2 devices",
        tiles: [
          { label: "Folders", value: "3" },
          { label: "Devices online", value: "1/2" },
        ],
        rowsTitle: "Folders",
        rows: [
          { id: "photos", title: "Photos", meta: "up to date · 120 GB", state: "ok", progress: null, actions: [act("rescan", "Rescan")] },
          { id: "docs", title: "Documents", meta: "syncing · 12 to go (256 MB)", state: "active", progress: 75, actions: [act("rescan", "Rescan")] },
          { id: "music", title: "Music", meta: "out of sync · 4 to go", state: "warn", progress: null, actions: [act("rescan", "Rescan")] },
        ],
        actions: [act("rescan-all", "Rescan all"), act("pause-all", "Pause", "Pause syncing with every device?"), act("resume-all", "Resume")],
      };
    default:
      return {
        ...base,
        version: "4.0.15.2941",
        health: "warn",
        summary: `${queue.length} in queue · 12 missing`,
        tiles: [
          { label: "Queue", value: String(queue.length) },
          { label: "Missing", value: "12" },
        ],
        notes: ["Indexers unavailable due to failures for more than 6 hours: Example"],
        rowsTitle: "Queue",
        rows: queue.map((q) => ({ ...q, actions: [act("remove", "Remove", `Remove "${q.title}" from the queue? The download client keeps it; only the app stops tracking it.`)] })),
        actions: [act("rss", "RSS sync"), act("missing", "Search missing", "Search for every missing episode? It runs in the background and uses indexer API calls.")],
      };
  }
}

function statusFor(kind: string): IntegrationStatus {
  switch (kind) {
    case "plex":
      return {
        kind: "plex",
        server: "media01",
        version: "1.41.2",
        transcodes: 1,
        streams: [
          { user: "alice", title: "Example Show · S2E5 · The Fifth One", media: "episode", player: "Living Room TV", state: "playing", progress: 25, transcode: true, quality: "1080p" },
          { user: "bob", title: "A Film (2019)", media: "movie", player: "Plex Web", state: "paused", progress: 61, transcode: false, quality: "4K" },
        ],
      };
    case "amp":
      return { kind: "amp", instances: amp.map((i) => ({ ...i })) };
    case "kuma":
      return {
        kind: "kuma",
        title: "Home Lab",
        up: 3,
        down: 1,
        monitors: [
          { id: 1, name: "Plex", group: "Media", state: "up", pingMs: 25, message: "200 - OK", uptime24h: 99.6 },
          { id: 2, name: "Jellyfin", group: "Media", state: "down", pingMs: null, message: "connect ECONNREFUSED", uptime24h: 50 },
          { id: 5, name: "Router", group: "Infra", state: "up", pingMs: 2, message: "", uptime24h: 100 },
          { id: 6, name: "NAS", group: "Infra", state: "up", pingMs: 4, message: "", uptime24h: 100 },
        ],
      };
    case "pihole":
      return { kind: "pihole", ...dnsStatus() };
    case "adguard":
      return { kind: "adguard", ...dnsStatus(), version: "0.107.57" };
    case "portainer":
      return { kind: "portainer", version: "2.21.0" };
    default:
      return { kind: "app", ...appStatus(kind) };
  }
}

export const mockIntegrations = {
  async list(): Promise<IntegrationView[]> {
    return list.map((v) => ({ ...v, hasSecret: secrets.has(v.integration.id), trustedDevice: trusted.has(v.integration.id) }));
  },
  async create(input: IntegrationInput, secret: string | null): Promise<IntegrationView> {
    if (input.kind === "snmp") input = { ...input, baseUrl: `snmp://${(input.baseUrl ?? "").replace(/^snmp:\/\//i, "")}` };
    else if (!/^https?:\/\/[^/\s@]+/i.test(input.baseUrl ?? "")) throw { message: "baseUrl: must start with http:// or https://" };
    return add(input, secret ?? undefined);
  },
  async update(id: number, input: IntegrationInput, secret: string | null): Promise<IntegrationView> {
    if (secret === "") secrets.delete(id);
    else if (secret) secrets.set(id, secret);
    list = list.map((v) =>
      v.integration.id === id
        ? { ...v, integration: { ...v.integration, ...input, kind: v.integration.kind, baseUrl: (input.baseUrl ?? "").replace(/\/+$/, "") } as IntegrationView["integration"] }
        : v,
    );
    return { ...list.find((v) => v.integration.id === id)!, hasSecret: secrets.has(id), trustedDevice: trusted.has(id) };
  },
  async remove(id: number): Promise<null> {
    list = list.filter((v) => v.integration.id !== id);
    secrets.delete(id);
    trusted.delete(id);
    return null;
  },
  async trustDevice(id: number, code: string): Promise<boolean> {
    await new Promise((r) => setTimeout(r, 300));
    if (!/^\d{6}$/.test(code)) throw { message: "DSM didn't accept that 2-step code. Codes change every 30 seconds; also check the clocks on this computer and the NAS" };
    trusted.add(id);
    return true;
  },
  async forgetDevice(id: number): Promise<null> {
    trusted.delete(id);
    return null;
  },
  async reveal(id: number): Promise<string | null> {
    return secrets.get(id) ?? null;
  },
  async status(id: number): Promise<IntegrationStatus> {
    const v = list.find((x) => x.integration.id === id);
    if (!v) throw { message: "integration not found" };
    if (v.integration.kind === "synology" && !trusted.has(id)) {
      throw { message: "DSM asks for a 2-step code: enter one from your authenticator in the integration's settings, once. DSM then trusts Nightgrid and doesn't ask again" };
    }
    return statusFor(v.integration.kind);
  },
  async test(input: IntegrationInput): Promise<IntegrationStatus> {
    return statusFor(input.kind ?? "portainer");
  },
  async ampAction(_id: number, instance: string, action: AmpAction): Promise<null> {
    const i = amp.find((x) => x.name === instance);
    if (i) {
      i.running = action !== "stop";
      i.state = i.running ? "ready" : "stopped";
    }
    return null;
  },
  async action(_id: number, target: string, action: string): Promise<null> {
    await new Promise((r) => setTimeout(r, 200));
    if (action === "approve" || action === "decline") pending = pending.filter((p) => p.id !== target);
    if (action === "remove") queue = queue.filter((q) => q.id !== target);
    return null;
  },
  async dnsAction(_id: number, a: DnsAction): Promise<null> {
    await new Promise((r) => setTimeout(r, 250));
    switch (a.op) {
      case "setBlocking":
        dns.blocking = a.enabled;
        dns.pausedUntil = !a.enabled && a.seconds ? now() + a.seconds : null;
        break;
      case "addList":
        if (!/^https?:\/\//.test(a.url)) throw { message: `"${a.url}" isn't a list URL (http or https)` };
        dns.lists = [...dns.lists, { url: a.url, name: a.name, enabled: true, allow: a.allow, entries: null, updated: null }];
        break;
      case "removeList":
        dns.lists = dns.lists.filter((l) => !(l.url === a.url && l.allow === a.allow));
        break;
      case "setListEnabled":
        dns.lists = dns.lists.map((l) => (l.url === a.url && l.allow === a.allow ? { ...l, enabled: a.enabled } : l));
        break;
      case "updateLists":
        dns.lists = dns.lists.map((l) => ({ ...l, updated: now(), entries: l.entries ?? 1000 }));
        break;
      case "addRecord":
        if (!/^[\d.:a-f]+$/i.test(a.answer)) throw { message: `"${a.answer}" isn't an IP address` };
        dns.records = [...dns.records, { domain: a.domain, answer: a.answer }];
        break;
      case "removeRecord":
        dns.records = dns.records.filter((r) => !(r.domain === a.domain && r.answer === a.answer));
        break;
    }
    return null;
  },
};
