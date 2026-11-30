<script lang="ts">
  /**
   * A link opened Nightgrid (D-210): show what it would do and wait. Nothing
   * connects or runs until the person presses Open.
   */
  import { describe, links, plan } from "../../stores/links.svelte";
  import Modal from "../Modal.svelte";

  const req = $derived(links.current);
  const p = $derived(req ? plan(req) : null);
  const title = $derived(p?.kind === "oneoff" ? "UNKNOWN HOST" : p?.kind === "error" ? "LINK NOT OPENED" : "OPEN LINK");
</script>

<Modal open={!!req} {title} width={500} onclose={() => links.dismiss()}>
  {#if req && p}
    <p class="raw mono" title="The link as it arrived">{req.raw}</p>
    {#if p.kind === "open"}
      <p><b>{p.hostName}</b>{#if p.target} <span class="muted mono">({p.target})</span>{/if}</p>
      <p>{describe(p)}</p>
    {:else if p.kind === "oneoff"}
      <p>No saved host matches this link. Open a one-off terminal instead?</p>
      <p class="cmd mono">{p.command}</p>
      <p class="muted small">{describe(p)} To keep this host, add it under Hosts afterwards.</p>
    {:else}
      <p>{p.message}</p>
    {/if}
    {#if links.queue.length > 1}<p class="muted small">{links.queue.length - 1} more link{links.queue.length > 2 ? "s" : ""} waiting.</p>{/if}
  {/if}
  {#snippet footer()}
    {#if p && p.kind !== "error"}
      <button type="button" class="btn ghost" onclick={() => links.dismiss()}>Cancel</button>
      <button type="button" class="btn" onclick={() => links.accept()}>{p.kind === "oneoff" ? "Open terminal" : "Open"}</button>
    {:else}
      <button type="button" class="btn" onclick={() => links.dismiss()}>Close</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .raw {
    color: var(--text-1);
    font-size: var(--fs-xs);
    word-break: break-all;
    margin-top: 0;
  }
  .cmd {
    color: var(--cyan);
    background: var(--bg-0);
    padding: 6px 10px;
    word-break: break-all;
  }
  .muted {
    color: var(--text-1);
  }
  .small {
    font-size: var(--fs-xs);
  }
</style>
