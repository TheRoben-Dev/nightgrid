import type { ITheme } from "@xterm/xterm";

/** Appends an alpha byte to a #RRGGBB colour; other formats pass through. */
const alpha = (c: string, a: string) => (/^#[0-9a-f]{6}$/i.test(c) ? c + a : c);

/**
 * Builds an xterm theme from the current CSS design tokens. Unless `solid`,
 * the background is the panel colour at zero alpha, so the app's backdrop
 * shows through while reverse video (which xterm draws with the background
 * made opaque) still reads on every scheme.
 */
export function xtermTheme(solid = false, root: Element = document.documentElement): ITheme {
  const css = getComputedStyle(root);
  const v = (name: string, fallback: string) => css.getPropertyValue(name).trim() || fallback;
  const bg = v("--bg-0", "#07080B");
  const fg = v("--text-0", "#E6EDF3");
  const dim = v("--text-1", "#8B98A9");
  const cyan = v("--cyan", "#00E5FF");
  const magenta = v("--magenta", "#FF2A6D");
  const accent = v("--accent", "#F3E600");
  const ok = v("--ok", "#2BFF88");
  const danger = v("--danger", "#FF003C");
  const mint = v("--mint", "#BDF5EC");
  const line = v("--bg-2", "#141821");
  if ((root as HTMLElement).dataset?.theme === "dossier") return dossierTerm(solid ? bg : alpha(bg, "00"), fg, dim, line);
  return {
    background: solid ? bg : alpha(bg, "00"),
    foreground: fg,
    cursor: magenta,
    cursorAccent: bg,
    selectionBackground: alpha(cyan, "55"),
    selectionInactiveBackground: alpha(cyan, "2a"),
    black: line,
    red: danger,
    green: ok,
    yellow: accent,
    blue: cyan,
    magenta,
    cyan: mint,
    white: dim,
    brightBlack: dim,
    brightRed: magenta,
    brightGreen: ok,
    brightYellow: accent,
    brightBlue: cyan,
    brightMagenta: magenta,
    brightCyan: mint,
    brightWhite: fg,
  };
}

/**
 * DOSSIER (D-212): programs still need eight distinct colours, so the ANSI
 * set keeps its hues, muted toward paper. "Cyan never": ANSI cyan is a
 * cool paper grey; red is the theme's signal red.
 */
function dossierTerm(background: string, fg: string, dim: string, line: string): ITheme {
  return {
    background,
    foreground: fg,
    cursor: fg,
    cursorAccent: "#050506",
    selectionBackground: "#ECEAE540",
    selectionInactiveBackground: "#ECEAE520",
    black: line,
    red: "#E3263C",
    green: "#A9B7A1",
    yellow: "#C8A46A",
    blue: "#8F98AA",
    magenta: "#B69AA8",
    cyan: "#B9BAB4",
    white: dim,
    brightBlack: "#5E5C58",
    brightRed: "#F05A6B",
    brightGreen: "#C3CEBC",
    brightYellow: "#DCC08F",
    brightBlue: "#B1B8C6",
    brightMagenta: "#CDB5C1",
    brightCyan: "#D6D6D0",
    brightWhite: fg,
  };
}
