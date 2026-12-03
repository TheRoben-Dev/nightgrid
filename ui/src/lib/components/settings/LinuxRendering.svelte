<script lang="ts">
  // Settings → Appearance → LINUX RENDERING (D-211): how WebKitGTK draws the
  // window. Read before the webview starts, so a change applies on restart.
  import Panel from "../Panel.svelte";
  import { api, errorText, type RenderInfo, type RenderMode } from "../../api";

  interface Props {
    render: RenderInfo;
  }
  let { render: initial }: Props = $props();
  let render = $state<RenderInfo | null>(null);
  const r = $derived(render ?? initial);
  let error = $state<string | null>(null);

  const MODES: { id: RenderMode; label: string; hint: string }[] = [
    { id: "auto", label: "AUTO", hint: "GPU, except Compatible on NVIDIA drivers older than 555 with the closed kernel module." },
    {
      id: "gpu",
      label: "GPU",
      hint: "WebKitGTK's fast DMA-BUF path. Smoothest when it works; on NVIDIA under Wayland Nightgrid also turns the driver's explicit sync off, which fixes blank windows on most setups.",
    },
    {
      id: "compat",
      label: "COMPATIBLE",
      hint: "DMA-BUF off. Works on every driver, but each frame is copied through the CPU, so Nightgrid stops full-window animation (the scanlines stay, they just don't move).",
    },
    { id: "software", label: "SOFTWARE", hint: "No GPU compositing at all. Last resort if the other two flicker or stay blank." },
  ];

  const selected = $derived(r.pending ?? r.chosen);
  const label = (m: RenderMode) => MODES.find((x) => x.id === m)?.label ?? m;

  async function pick(mode: RenderMode) {
    error = null;
    try {
      render = await api.renderModeSet(mode);
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<Panel title="LINUX RENDERING" guide="settings-linux-rendering">
  <div class="seg tabstrip sm" role="radiogroup" aria-label="Linux rendering">
    {#each MODES as m (m.id)}
      <button type="button" role="radio" aria-checked={selected === m.id} class:on={selected === m.id} onclick={() => void pick(m.id)}>{m.label}</button>
    {/each}
  </div>
  <p class="muted small">{MODES.find((m) => m.id === selected)?.hint}</p>
  <p class="small">
    Running: <b>{label(r.applied)}</b>{r.chosen === "auto" ? " (auto)" : ""} · {r.nvidia ? "NVIDIA driver" : "no NVIDIA driver"} · {r.wayland ? "Wayland" : "X11"}{r.slow ? " · slow path, full-window animation paused" : ""}
  </p>
  {#if r.envOverride}
    <p class="muted small">{r.envOverride} is set in the environment, so it decides instead of this setting.</p>
  {/if}
  {#if r.pending}
    <div class="row">
      <span class="muted small">{label(r.pending)} applies when Nightgrid restarts.</span>
      <button type="button" class="btn ghost tiny" onclick={() => void api.uiPatchRestart()}>Restart now</button>
    </div>
  {/if}
  <p class="muted small">If Nightgrid stays blank after a change, start it once with <code>NIGHTGRID_DISABLE_DMABUF=1</code> and pick another mode here.</p>
  {#if error}<p class="error small" role="alert">{error}</p>{/if}
</Panel>

<style>
  p {
    margin: 8px 0 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }
</style>
