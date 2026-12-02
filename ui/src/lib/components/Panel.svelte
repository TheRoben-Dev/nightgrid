<script lang="ts">
  import type { Snippet } from "svelte";
  import { hexId } from "../hex";
  import { scramble } from "../scramble";

  interface Props {
    title: string;
    /** Prefix glyph for the label: `//` for sections, `>` for lists. */
    prefix?: "//" | ">";
    count?: number;
    /** Decode the title in with the glitch effect (on by default). */
    reveal?: boolean;
    children: Snippet;
    actions?: Snippet;
    /** Stable id the helper's "show me" can point at. */
    guide?: string;
  }

  let { title, prefix = "//", count, reveal = true, children, actions, guide }: Props = $props();
  const id = $derived(hexId(title));
</script>

<section class="panel" data-guide={guide}>
  <span class="bracket tl" aria-hidden="true"></span>
  <span class="bracket br" aria-hidden="true"></span>
  <span class="xh" aria-hidden="true"></span>
  <header>
    <h2 class="label">
      <span class="prefix" aria-hidden="true">{prefix}</span>
      {#if reveal}<span use:scramble={title}></span>{:else}<span>{title}</span>{/if}
      {#if count !== undefined}<span class="count">[{count}]</span>{/if}
    </h2>
    <div class="right">
      {#if actions}{@render actions()}{/if}
      <span class="hex" aria-hidden="true">{id}</span>
    </div>
  </header>
  <div class="body">
    {@render children()}
  </div>
</section>

<style>
  .panel {
    position: relative;
    background: color-mix(in srgb, var(--bg-1) 92%, transparent);
    border: 1px solid var(--line);
    min-width: 0;
    display: flex;
    flex-direction: column;
    transition: border-color var(--dur) var(--ease);
  }

  .panel:focus-within {
    border-color: color-mix(in srgb, var(--mint) 45%, var(--line));
  }

  /* Corner brackets, shown on focus. */
  .bracket {
    position: absolute;
    width: 10px;
    height: 10px;
    border-color: var(--accent);
    border-style: solid;
    opacity: 0;
    transition: opacity var(--dur) var(--ease);
    pointer-events: none;
  }
  .bracket.tl {
    top: -3px;
    left: -3px;
    border-width: 2px 0 0 2px;
  }
  .bracket.br {
    bottom: -3px;
    right: -3px;
    border-width: 0 2px 2px 0;
  }
  .panel:focus-within .bracket {
    opacity: 1;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--gap);
    padding: 8px 12px 7px;
    border-bottom: 1px solid var(--line);
    background-image: linear-gradient(90deg, color-mix(in srgb, var(--mint) 6%, transparent), transparent 60%);
  }

  h2 {
    margin: 0;
    display: flex;
    gap: 6px;
    color: var(--text-0);
  }

  .prefix {
    color: var(--cyan);
  }

  .count {
    color: var(--text-1);
  }

  .right {
    display: flex;
    align-items: center;
    gap: var(--gap);
  }

  .hex {
    font-size: var(--fs-xs);
    color: color-mix(in srgb, var(--text-1) 70%, transparent);
    letter-spacing: 0.08em;
  }

  .body {
    padding: 12px;
    flex: 1;
    min-height: 0;
  }

  /* DOSSIER (D-212): hairline frame, + at each outer corner, indexed head
     ("01  TITLE ———"), no glow or tint. */
  .xh {
    display: none;
  }
  :global(:root[data-theme="dossier"]) .panel {
    background: color-mix(in srgb, var(--bg-1) 94%, transparent);
    counter-increment: ngd-sec;
  }
  :global(:root[data-theme="dossier"]) .panel:focus-within {
    border-color: var(--paper-3);
  }
  :global(:root[data-theme="dossier"]) .bracket {
    display: none;
  }
  :global(:root[data-theme="dossier"]) .xh {
    display: block;
    position: absolute;
    inset: -5px;
    pointer-events: none;
    background: var(--xh);
    background-repeat: no-repeat;
  }
  :global(:root[data-theme="dossier"]) .panel:focus-within > .xh {
    --xh-c: var(--text-0);
  }
  :global(:root[data-theme="dossier"]) header {
    border-bottom: 0;
    background-image: none;
    padding: 10px 12px 4px;
  }
  :global(:root[data-theme="dossier"]) h2 {
    flex: 1;
    align-items: center;
    gap: 10px;
  }
  :global(:root[data-theme="dossier"]) h2::after {
    content: "";
    flex: 1;
    min-width: 16px;
    height: 1px;
    background: var(--line);
  }
  :global(:root[data-theme="dossier"]) .prefix {
    font-size: 0;
  }
  :global(:root[data-theme="dossier"]) .prefix::before {
    content: counter(ngd-sec, decimal-leading-zero);
    font-size: var(--fs-xs);
    color: var(--text-1);
    letter-spacing: 0.2em;
  }
  :global(:root[data-theme="dossier"]) .hex {
    color: var(--paper-3);
    letter-spacing: 0.2em;
  }
</style>
