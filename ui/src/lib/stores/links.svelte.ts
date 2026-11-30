/**
 * Links handed to the app (D-210): `nightgrid://host/...`, `ssh://` and
 * `sftp://` from a browser, a file manager or the command line. The backend
 * parses and matches them; this store shows one at a time and does nothing
 * until the person says yes in the dialog.
 */
import { listen } from "@tauri-apps/api/event";
import { api, inTauri, type DesktopLinkView, type LinkRequest } from "../api";
import { docker } from "./docker.svelte";
import { files } from "./files.svelte";
import { metrics } from "./metrics.svelte";
import { system } from "./system.svelte";
import { terms } from "./terms.svelte";
import { ui } from "./ui.svelte";

export type LinkPlan =
  | { kind: "open"; hostId: number; hostName: string; target: string; view: DesktopLinkView; path: string | null }
  | { kind: "oneoff"; command: string }
  | { kind: "error"; message: string };

const VIEW_WORDS: Record<DesktopLinkView, string> = {
  overview: "Shows its monitor (nothing new connects).",
  terminal: "Opens a terminal on it (connects over SSH).",
  files: "Browses its files (connects over SFTP).",
  docker: "Shows its Docker containers (connects over SSH).",
  services: "Shows its system services in System (connects over SSH).",
};

/** What a link would do, in a form the dialog can show and run. */
export function plan(r: LinkRequest): LinkPlan {
  if (r.error || !r.link) return { kind: "error", message: r.error ?? "This link can't be read." };
  if (r.hostId != null) {
    return {
      kind: "open",
      hostId: r.hostId,
      hostName: r.hostName ?? `host ${r.hostId}`,
      target: r.hostTarget ?? "",
      view: r.link.view,
      path: r.link.path,
    };
  }
  if (r.oneoff) return { kind: "oneoff", command: r.oneoff };
  return { kind: "error", message: "No saved host matches this link." };
}

/** One line on what saying yes does. */
export function describe(p: LinkPlan): string {
  switch (p.kind) {
    case "open":
      return `${VIEW_WORDS[p.view]}${p.path ? ` Starts in ${p.path}.` : ""}`;
    case "oneoff":
      return "Opens a terminal on this computer with this command typed in. Nothing runs until you press Enter, and nothing is saved.";
    case "error":
      return p.message;
  }
}

class LinksStore {
  queue = $state<LinkRequest[]>([]);
  private started = false;

  get current(): LinkRequest | null {
    return this.queue[0] ?? null;
  }

  start() {
    if (this.started || !inTauri()) return;
    this.started = true;
    void listen("desktop://link", () => void this.pull());
    void this.pull();
  }

  async pull() {
    try {
      const got = await api.desktopLinksTake();
      if (got.length) this.queue = [...this.queue, ...got];
    } catch (e) {
      console.error("desktop links", e);
    }
  }

  dismiss() {
    this.queue = this.queue.slice(1);
  }

  /** The person said yes: do what the dialog showed. */
  accept() {
    const r = this.current;
    this.dismiss();
    if (!r) return;
    run(plan(r));
  }
}

/** Runs a plan (only from the dialog's Open button). */
export function run(p: LinkPlan) {
  if (p.kind === "oneoff") {
    terms.typeInNewLocal(p.command);
    return;
  }
  if (p.kind !== "open") return;
  switch (p.view) {
    case "terminal":
      terms.goToHost(p.hostId);
      break;
    case "files":
      ui.go("files");
      void files.browseHost(p.hostId, p.path ?? "~");
      break;
    case "docker":
      docker.select(p.hostId);
      docker.tab = "containers";
      ui.go("docker");
      break;
    case "services":
      system.select(p.hostId);
      ui.go("system");
      void system.openTab("units");
      break;
    case "overview":
      ui.go("overview");
      metrics.detailId = p.hostId;
      break;
  }
}

export const links = new LinksStore();
