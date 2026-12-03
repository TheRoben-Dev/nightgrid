<script lang="ts">
  /**
   * Line-circle gauge (DOSSIER, D-212): a hairline ring with degree ticks,
   * the ticks up to the value in paper, the rest in the rule colour, the
   * value in mono in the middle. Red only past `crit`.
   */
  interface Props {
    value: number | null;
    max?: number;
    /** Text in the middle; defaults to the rounded value. */
    text?: string;
    warn?: number;
    crit?: number;
    size?: number;
    label?: string;
  }
  let { value, max = 100, text, warn = 75, crit = 90, size = 44, label }: Props = $props();

  const TICKS = 48;
  const pct = $derived(value == null ? 0 : Math.max(0, Math.min(100, (value / max) * 100)));
  const lit = $derived(Math.round((pct / 100) * TICKS));
  const tone = $derived(value == null ? "none" : pct >= crit ? "crit" : pct >= warn ? "warn" : "ok");
  const r = $derived(size / 2);
  // Ticks start at 12 o'clock and run clockwise.
  const ticks = $derived(
    Array.from({ length: TICKS }, (_, i) => {
      const a = (i / TICKS) * Math.PI * 2 - Math.PI / 2;
      const long = i % 6 === 0;
      const r1 = r - 1;
      const r0 = r - (long ? 6 : 4);
      return { x0: r + Math.cos(a) * r0, y0: r + Math.sin(a) * r0, x1: r + Math.cos(a) * r1, y1: r + Math.sin(a) * r1, on: i < lit };
    }),
  );
</script>

<svg
  class="ring {tone}"
  width={size}
  height={size}
  viewBox="0 0 {size} {size}"
  role="meter"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={Math.round(pct)}
>
  <circle class="inner" cx={r} cy={r} r={r - 9} />
  {#each ticks as t, i (i)}
    <line class:on={t.on} x1={t.x0} y1={t.y0} x2={t.x1} y2={t.y1} />
  {/each}
  <text x={r} y={r} dominant-baseline="central" text-anchor="middle">{text ?? (value == null ? "--" : Math.round(value))}</text>
</svg>

<style>
  .ring {
    display: block;
    flex: none;
    overflow: visible;
  }
  line {
    stroke: var(--line);
    stroke-width: 1;
  }
  line.on {
    stroke: var(--text-0);
  }
  .warn line.on {
    stroke: var(--warn);
  }
  .crit line.on {
    stroke: var(--signal, var(--danger));
  }
  .inner {
    fill: none;
    stroke: color-mix(in srgb, var(--line) 70%, transparent);
    stroke-width: 1;
  }
  text {
    fill: var(--text-0);
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.02em;
  }
</style>
