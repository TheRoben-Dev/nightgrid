import { describe as group, expect, it } from "vitest";
import type { LinkRequest } from "../api";
import { describe, links, plan } from "./links.svelte";

const base: LinkRequest = {
  id: 1,
  raw: "ssh://admin@server01:2222",
  link: { scheme: "ssh", target: { kind: "address", user: "admin", host: "server01", port: 2222 }, view: "terminal", path: null },
  error: null,
  hostId: null,
  hostName: null,
  hostTarget: null,
  oneoff: null,
};

group("links", () => {
  it("opens a matched host's view", () => {
    const p = plan({ ...base, hostId: 7, hostName: "server01", hostTarget: "admin@10.0.0.2:2222" });
    expect(p).toEqual({ kind: "open", hostId: 7, hostName: "server01", target: "admin@10.0.0.2:2222", view: "terminal", path: null });
    expect(describe(p)).toMatch(/terminal/);
  });

  it("offers a one-off terminal for an unknown host, never running it", () => {
    const p = plan({ ...base, oneoff: "ssh -p 2222 admin@server01" });
    expect(p).toEqual({ kind: "oneoff", command: "ssh -p 2222 admin@server01" });
    expect(describe(p)).toMatch(/Nothing runs until you press Enter/);
  });

  it("shows errors and unmatched links as errors", () => {
    expect(plan({ ...base, link: null, error: "bad link" })).toEqual({ kind: "error", message: "bad link" });
    expect(plan(base).kind).toBe("error");
  });

  it("names the folder for sftp links", () => {
    const p = plan({
      ...base,
      hostId: 3,
      hostName: "nas",
      link: { ...base.link!, scheme: "sftp", view: "files", path: "/srv/media" },
    });
    expect(describe(p)).toMatch(/Starts in \/srv\/media/);
  });

  it("queues and dismisses in order", () => {
    links.queue = [base, { ...base, id: 2 }];
    expect(links.current?.id).toBe(1);
    links.dismiss();
    expect(links.current?.id).toBe(2);
    links.dismiss();
    expect(links.current).toBeNull();
  });
});
