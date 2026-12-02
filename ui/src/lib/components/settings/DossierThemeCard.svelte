<script lang="ts">
  /**
   * The extra DOSSIER theme (D-212) in Settings → Appearance → Theme. It
   * comes from the `dossier` store component: the card installs it in one
   * click, and turning it off or removing it falls back to NIGHTGRID.
   */
  import { settings } from "../../stores/settings.svelte";
  import { THEMES } from "../../theme/themes";
  import Barcode from "../Barcode.svelte";
  import DotField from "../DotField.svelte";

  const installed = $derived(settings.installed("dossier"));
  const on = $derived(settings.on("dossier"));
  const active = $derived(settings.themeId === "dossier");
  const t = THEMES.dossier.tokens;

  async function use() {
    if (!installed) await settings.setInstalled("dossier", true);
    else if (!on) await settings.setFeature("dossier", true);
    await settings.update({ theme: "dossier" });
  }
</script>

<div class="card" class:active data-guide="settings-theme-dossier">
  <div class="art" aria-hidden="true"><DotField size={236} /></div>
  <div class="text">
    <span class="kicker">EXTRA THEME · STORE COMPONENT</span>
    <span class="name">Dossier</span>
    <span class="tag">Light, on record.</span>
    <ul class="rules">
      <li class="ngd-leader"><span>Palette</span><span>ink + paper</span></li>
      <li class="ngd-leader"><span>Signal red</span><span>1–3 marks per view</span></li>
      <li class="ngd-leader"><span>Type</span><span>Instrument Serif · Inter · JetBrains Mono</span></li>
      <li class="ngd-leader"><span>Frames</span><span>1 px + crosshairs, radius 0</span></li>
      <li class="ngd-leader"><span>Motion</span><span>stops when hidden</span></li>
    </ul>
  </div>
  <div class="side">
    <span class="swatches" aria-hidden="true">
      {#each ["bg-0", "bg-2", "line", "text-1", "text-0", "danger"] as const as k (k)}
        <i style:background={t[k]}></i>
      {/each}
    </span>
    {#if active}
      <span class="state">● IN USE</span>
    {:else}
      <button type="button" class="btn primary" onclick={() => void use()}>
        {installed ? (on ? "USE DOSSIER" : "TURN ON AND USE") : "INSTALL FROM STORE"}
      </button>
    {/if}
    <span class="code"><Barcode seed="NG-D-DOSSIER-{installed ? 'IN' : 'OUT'}" bars={26} tone="muted" /></span>
  </div>
</div>

<style>
  .card {
    position: relative;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 18px;
    align-items: center;
    margin-top: 12px;
    padding: 10px 16px 10px 6px;
    border: 1px solid color-mix(in srgb, var(--mint) 35%, var(--line));
    background: #050506;
    color: #eceae5;
    overflow: hidden;
    /* The preview always shows the theme's own colours. */
    --signal: #e3263c;
    --text-0: #eceae5;
    --text-1: #9a9893;
  }
  .card.active {
    border-color: #eceae5;
  }
  .art {
    width: 188px;
    height: 150px;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .kicker {
    font-family: "NGD Mono", var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.2em;
    color: #9a9893;
  }
  .name {
    font-family: "NGD Serif", "Instrument Serif", Georgia, serif;
    font-size: 40px;
    line-height: 1;
  }
  .tag {
    font-family: "NGD Serif", "Instrument Serif", Georgia, serif;
    font-style: italic;
    font-size: 17px;
    color: #9a9893;
  }
  .rules {
    list-style: none;
    margin: 6px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: 440px;
    font-family: "NGD Sans", system-ui, sans-serif;
    font-size: 12px;
    color: #9a9893;
  }
  .rules li > :last-child {
    font-family: "NGD Mono", var(--font-mono);
    font-size: 11px;
    color: #eceae5;
  }
  .rules li::after {
    border-bottom-color: #3a3a40;
  }
  .side {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 10px;
  }
  .swatches {
    display: flex;
    gap: 3px;
  }
  .swatches i {
    width: 18px;
    height: 10px;
    border: 1px solid #3a3a40;
  }
  .btn.primary {
    background: #eceae5;
    color: #050506;
    font-family: "NGD Mono", var(--font-mono);
    letter-spacing: 0.16em;
    clip-path: polygon(0 0, 100% 0, 100% calc(100% - 6px), calc(100% - 6px) 100%, 0 100%);
  }
  .state {
    font-family: "NGD Mono", var(--font-mono);
    font-size: var(--fs-xs);
    letter-spacing: 0.2em;
  }
  .state {
    color: #eceae5;
  }
  .code {
    color: #9a9893;
  }
  @media (max-width: 1100px) {
    .card {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .art {
      display: none;
    }
  }
</style>
