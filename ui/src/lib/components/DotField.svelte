<script lang="ts">
  /**
   * DOSSIER photon field (D-212): a dot-matrix sphere struck by a beam that
   * splits into rays, one of them signal red. Motion budget: the field is
   * drawn once into a still image (no per-frame work); only the red ray
   * drifts, slowly (8 s loop), and only while effects are on and the
   * window is shown. A leader line points at a real reading (`note`).
   */
  import { onMount } from "svelte";

  interface Props {
    /** Size in CSS px (square). */
    size?: number;
    /** A real reading for the leader label, e.g. "05 NODES · 02 ALERTS". */
    note?: string;
    /** Second leader line, smaller. */
    sub?: string;
  }
  let { size = 520, note, sub }: Props = $props();

  let src = $state<string | null>(null);

  // Geometry in a 520-unit box, scaled to `size`.
  const C = { x: 300, y: 250, r: 140 };
  const HIT = { x: C.x - C.r * 0.72, y: C.y - C.r * 0.69 };
  const EXIT = { x: C.x + C.r * 0.74, y: C.y + C.r * 0.66 };
  const RAYS = [26, 34, 41, 49, 57];
  const RED = 38;

  /** A tiny seeded RNG so the scatter is the same on every draw. */
  function rng(seed: number) {
    let s = seed >>> 0;
    return () => {
      s = (s * 1664525 + 1013904223) >>> 0;
      return s / 2 ** 32;
    };
  }

  function draw(px: number): string | null {
    const cv = document.createElement("canvas");
    const k = (size / 520) * px;
    cv.width = Math.round(520 * k);
    cv.height = Math.round(520 * k);
    const g = cv.getContext("2d");
    if (!g) return null;
    g.scale(k, k);
    const paper = "236,234,229";
    const rand = rng(0x6e67);
    const L = (() => {
      const v = [-0.62, -0.6, 0.5];
      const n = Math.hypot(...v);
      return v.map((x) => x / n);
    })();

    // Sphere: a halftone grid, dot size from Lambert shading.
    const step = 6;
    for (let y = C.y - C.r; y <= C.y + C.r; y += step) {
      for (let x = C.x - C.r; x <= C.x + C.r; x += step) {
        const dx = (x - C.x) / C.r;
        const dy = (y - C.y) / C.r;
        const d2 = dx * dx + dy * dy;
        if (d2 > 1) continue;
        const dz = Math.sqrt(1 - d2);
        const lam = Math.max(0, dx * L[0] + dy * L[1] + dz * L[2]);
        const shade = 0.08 + 0.92 * lam ** 1.4;
        const rad = 0.35 + 2.1 * shade;
        g.fillStyle = `rgba(${paper},${(0.25 + 0.75 * shade).toFixed(3)})`;
        g.fillRect(x - rad / 2, y - rad / 2, rad, rad);
      }
    }

    // Scatter where the beam strikes, thinning out.
    for (let i = 0; i < 160; i++) {
      const a = rand() * Math.PI * 2;
      const d = 6 + rand() ** 2 * 70;
      const x = HIT.x + Math.cos(a) * d - 10;
      const y = HIT.y + Math.sin(a) * d - 10;
      if (Math.hypot(x - C.x, y - C.y) < C.r) continue;
      const s = 0.6 + rand() * 1.4;
      g.fillStyle = `rgba(${paper},${(0.15 + 0.5 * (1 - d / 76)).toFixed(3)})`;
      g.fillRect(x, y, s, s);
    }

    // The beam: a dotted line in from the top-left.
    const from = { x: 6, y: 34 };
    const len = Math.hypot(HIT.x - from.x, HIT.y - from.y);
    for (let t = 0; t < len; t += 4) {
      const f = t / len;
      g.fillStyle = `rgba(${paper},${(0.12 + 0.6 * f).toFixed(3)})`;
      const s = 1 + f * 0.8;
      g.fillRect(from.x + ((HIT.x - from.x) * t) / len, from.y + ((HIT.y - from.y) * t) / len, s, s);
    }

    // Rays out of the far side, fading (the red one is drawn live).
    g.lineWidth = 1;
    for (const deg of RAYS) {
      if (deg === RED) continue;
      const a = (deg * Math.PI) / 180;
      const grad = g.createLinearGradient(EXIT.x, EXIT.y, EXIT.x + Math.cos(a) * 220, EXIT.y + Math.sin(a) * 220);
      grad.addColorStop(0, `rgba(${paper},0.55)`);
      grad.addColorStop(1, `rgba(${paper},0)`);
      g.strokeStyle = grad;
      g.beginPath();
      g.moveTo(EXIT.x, EXIT.y);
      g.lineTo(EXIT.x + Math.cos(a) * 220, EXIT.y + Math.sin(a) * 220);
      g.stroke();
    }
    return cv.toDataURL("image/png");
  }

  onMount(() => {
    // Test DOMs have no 2D canvas; the art is decoration.
    if (navigator.userAgent.includes("jsdom")) return;
    src = draw(Math.min(2, window.devicePixelRatio || 1));
  });

  const redEnd = { x: EXIT.x + Math.cos((RED * Math.PI) / 180) * 230, y: EXIT.y + Math.sin((RED * Math.PI) / 180) * 230 };
  // Leader: from a point on the lit limb, elbow, then straight to a ring node.
  const lead = { x0: C.x + C.r * 0.5, y0: C.y - C.r * 0.87 };
  const lead1 = { x: lead.x0 + 30, y: lead.y0 };
  const lead2 = { x: lead.x0 + 70, y: lead.y0 - 48 };
</script>

<div class="field" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if src}<img {src} alt="" width={size} height={size} />{/if}
  <svg viewBox="0 0 520 520" width={size} height={size}>
    <defs>
      <linearGradient id="ngd-red" gradientUnits="userSpaceOnUse" x1={EXIT.x} y1={EXIT.y} x2={redEnd.x} y2={redEnd.y}>
        <stop class="s0" offset="0" />
        <stop class="s1" offset="1" />
      </linearGradient>
    </defs>
    <g class="ray" style:transform-origin="{EXIT.x}px {EXIT.y}px">
      <line x1={EXIT.x} y1={EXIT.y} x2={redEnd.x} y2={redEnd.y} stroke="url(#ngd-red)" stroke-width="1.4" />
    </g>
    {#if note}
      <g class="lead">
        <rect x={lead.x0 - 2} y={lead.y0 - 2} width="4" height="4" />
        <polyline points="{lead.x0},{lead.y0} {lead1.x},{lead1.y} {lead2.x},{lead2.y}" />
        <circle cx={lead2.x} cy={lead2.y} r="3.5" />
        <text x={lead2.x + 4} y={lead2.y - 12} text-anchor="end">{note}</text>
        {#if sub}<text class="sub" x={lead2.x + 4} y={lead2.y - 26} text-anchor="end">{sub}</text>{/if}
      </g>
    {/if}
  </svg>
</div>

<style>
  .field {
    position: relative;
    pointer-events: none;
  }
  img,
  svg {
    position: absolute;
    inset: 0;
    display: block;
  }
  .s0 {
    stop-color: var(--signal);
    stop-opacity: 0.95;
  }
  .s1 {
    stop-color: var(--signal);
    stop-opacity: 0;
  }
  .ray {
    animation: ngd-ray 8s ease-in-out infinite alternate;
  }
  @keyframes ngd-ray {
    from {
      transform: rotate(-2.5deg);
    }
    to {
      transform: rotate(2.5deg);
    }
  }
  :global(:root[data-effects="off"]) .ray {
    animation: none;
  }
  .lead polyline,
  .lead circle {
    fill: none;
    stroke: var(--text-1);
    stroke-width: 1;
  }
  .lead rect {
    fill: var(--text-0);
  }
  .lead text {
    fill: var(--text-0);
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.2em;
  }
  .lead text.sub {
    fill: var(--text-1);
    font-size: 9px;
  }
</style>
