/**
 * AETHER-CAD · TypeScript side of the design tokens.
 * ---------------------------------------------------------------------------
 * `src/styles/tokens.css` is the single source of truth for CSS. This module
 * mirrors the same tokens for the places where CSS custom properties cannot be
 * used:
 *   - three.js materials / canvas clear colour (needs numeric colours),
 *   - imperative layout math (split panes, virtual list, number formatting),
 *   - tests that assert the token contract without a real browser.
 *
 * RULES
 *  - Never hardcode a hex/rgba value in a component. Import from here or use a
 *    Tailwind alias. (three.js is the only consumer that needs raw numbers.)
 *  - `palette` mirrors the CSS variables 1:1 — see the mapping table in
 *    docs/evidence/gui_waves/WP-G0/REPORT.md §2.
 */

import type { ResolvedTheme } from "./contracts";

/**
 * Resolved theme name (the provider turns ThemeMode "system" into one of these).
 * Alias of the frozen `ResolvedTheme` contract — one definition only (P2-1).
 */
export type ThemeName = ResolvedTheme;

/** All semantic colours, both themes. Values are CSS colour strings. */
export interface SemanticPalette {
  /** Window bottom, outside the viewport. */
  canvas: string;
  /** Panels / docks / tables (content layer, opaque). */
  surface1: string;
  /** Cards, inputs, raised content. */
  surface2: string;
  /** Inset areas: table head, code blocks. */
  surface3: string;
  /** Primary label. */
  ink1: string;
  /** Secondary label. */
  ink2: string;
  /** Tertiary label: unit suffixes, placeholders. */
  ink3: string;
  /** Quaternary label: disabled text. */
  ink4: string;
  separator: string;
  borderStrong: string;
  fill: string;
  fillHover: string;
  fillPress: string;
  /** Pre-blended 40 % fill (table zebra rows) — alpha modifiers cannot apply. */
  fillZebra: string;
  selection: string;
  /** Pre-blended 20 % selection (selected rows). */
  selectionTint: string;
  selectionInactive: string;
  focus: string;
  accent: string;
  accentFg: string;
  /** Material backgrounds (functional layer only). */
  matChrome: string;
  matThin: string;
  matRegular: string;
  matThick: string;
  matPopover: string;
  matScrim: string;
  /** Opaque fallbacks used when blur is unavailable (interacting/low tier). */
  matSolidThin: string;
  matSolidRegular: string;
  matSolidThick: string;
  matSolidPopover: string;
}

/** HIG system status colours (one per semantic role). */
export interface StatusPalette {
  red: string;
  orange: string;
  yellow: string;
  green: string;
  mint: string;
  teal: string;
  cyan: string;
  indigo: string;
  purple: string;
  pink: string;
  brown: string;
}

/** Full palette for one theme. */
export interface ThemePalette {
  semantic: SemanticPalette;
  status: StatusPalette;
}

/**
 * Colour palette mirror of tokens.css.
 * Values are plain CSS colours (not triplets) so they can be handed straight to
 * `new THREE.Color(...)`, `<canvas>` gradients or inline styles for the few
 * canvas-adjacent overlays.
 */
export const palette: Record<ThemeName, ThemePalette> = {
  light: {
    semantic: {
      canvas: "#ECECEE",
      surface1: "#F7F7F8",
      surface2: "#FFFFFF",
      surface3: "#E8E8EA",
      ink1: "#1D1D1F",
      ink2: "rgba(0, 0, 0, 0.55)",
      ink3: "rgba(0, 0, 0, 0.35)",
      ink4: "rgba(0, 0, 0, 0.20)",
      separator: "rgba(0, 0, 0, 0.10)",
      borderStrong: "rgba(0, 0, 0, 0.22)",
      fill: "rgba(0, 0, 0, 0.06)",
      fillHover: "rgba(0, 0, 0, 0.09)",
      fillPress: "rgba(0, 0, 0, 0.14)",
      fillZebra: "rgba(0, 0, 0, 0.024)",
      selection: "#0088FF",
      selectionTint: "rgba(0, 136, 255, 0.20)",
      selectionInactive: "#DCDCDC",
      focus: "rgba(0, 136, 255, 0.55)",
      accent: "#0088FF",
      accentFg: "#FFFFFF",
      matChrome: "#F7F7F8",
      matThin: "rgba(252, 252, 253, 0.62)",
      matRegular: "rgba(248, 248, 250, 0.72)",
      matThick: "rgba(245, 245, 247, 0.86)",
      matPopover: "rgba(255, 255, 255, 0.96)",
      matScrim: "rgba(0, 0, 0, 0.35)",
      matSolidThin: "#FCFCFD",
      matSolidRegular: "#F8F8FA",
      matSolidThick: "#F5F5F7",
      matSolidPopover: "#FFFFFF",
    },
    status: {
      red: "#FF383C",
      orange: "#FF8D28",
      yellow: "#FFCC00",
      green: "#34C759",
      mint: "#00C8B3",
      teal: "#00C3D0",
      cyan: "#00C0E8",
      indigo: "#6155F5",
      purple: "#CB30E0",
      pink: "#FF2D55",
      brown: "#AC7F5E",
    },
  },
  dark: {
    semantic: {
      canvas: "#1A1A1C",
      surface1: "#242426",
      surface2: "#2C2C2E",
      surface3: "#3A3A3C",
      ink1: "#F5F5F7",
      ink2: "rgba(235, 235, 245, 0.60)",
      ink3: "rgba(235, 235, 245, 0.38)",
      ink4: "rgba(235, 235, 245, 0.22)",
      separator: "rgba(255, 255, 255, 0.12)",
      borderStrong: "rgba(255, 255, 255, 0.26)",
      fill: "rgba(255, 255, 255, 0.10)",
      fillHover: "rgba(255, 255, 255, 0.14)",
      fillPress: "rgba(255, 255, 255, 0.20)",
      fillZebra: "rgba(255, 255, 255, 0.04)",
      selection: "#0091FF",
      selectionTint: "rgba(0, 145, 255, 0.20)",
      selectionInactive: "#3F3F42",
      focus: "rgba(0, 145, 255, 0.65)",
      accent: "#0091FF",
      accentFg: "#FFFFFF",
      matChrome: "#242426",
      matThin: "rgba(36, 36, 38, 0.58)",
      matRegular: "rgba(28, 28, 30, 0.72)",
      matThick: "rgba(22, 22, 24, 0.86)",
      matPopover: "rgba(44, 44, 46, 0.96)",
      matScrim: "rgba(0, 0, 0, 0.35)",
      matSolidThin: "#242426",
      matSolidRegular: "#1C1C1E",
      matSolidThick: "#161618",
      matSolidPopover: "#2C2C2E",
    },
    status: {
      red: "#FF4245",
      orange: "#FF9230",
      yellow: "#FFD600",
      green: "#30D158",
      mint: "#00DAC3",
      teal: "#00D2E0",
      cyan: "#3CD3FE",
      indigo: "#6D7CFF",
      purple: "#DB34F2",
      pink: "#FF375F",
      brown: "#B78A66",
    },
  },
} as const;

/* ==========================================================================
 * Numeric / structural tokens (mirror of tokens.css non-colour variables)
 * ========================================================================== */

/** 4px-grid spacing scale (§3.3). */
export const space = {
  0: 0,
  1: 2,
  2: 4,
  3: 6,
  4: 8,
  5: 12,
  6: 16,
  7: 20,
  8: 24,
  9: 32,
  10: 40,
  11: 48,
  12: 64,
} as const;

/** The only font sizes allowed in the UI (§3.2.2) — macOS HIG text styles. */
export const fontSize = {
  caption2: { size: 10, lineHeight: 13, letterSpacing: 0.12, weight: 400 },
  caption: { size: 11, lineHeight: 14, letterSpacing: 0.06, weight: 400 },
  footnote: { size: 12, lineHeight: 15, letterSpacing: 0, weight: 400 },
  body: { size: 13, lineHeight: 16, letterSpacing: -0.08, weight: 400 },
  /** Emphasised body: same metrics as `body`, weight 500 (toast/empty titles). */
  bodyEm: { size: 13, lineHeight: 16, letterSpacing: -0.08, weight: 500 },
  /** macOS "Headline Bold": panel / dock titles. */
  headline: { size: 13, lineHeight: 16, letterSpacing: -0.08, weight: 600 },
  subhead: { size: 11, lineHeight: 14, letterSpacing: 0.06, weight: 500 },
  title3: { size: 15, lineHeight: 20, letterSpacing: -0.23, weight: 600 },
  title2: { size: 17, lineHeight: 22, letterSpacing: -0.43, weight: 600 },
  title1: { size: 22, lineHeight: 26, letterSpacing: -0.26, weight: 400 },
  /** Numeric readout step; tabular figures are added by the `text-num` utility. */
  num: { size: 12, lineHeight: 16, letterSpacing: 0, weight: 400 },
} as const;

/** Font size token name. */
export type FontSizeToken = keyof typeof fontSize;

/** Font stacks (§3.2.1) — system only, fully offline. */
export const fontFamily = {
  ui: '-apple-system, BlinkMacSystemFont, "SF Pro Text", "SF Pro Display", "Segoe UI Variable Text", "Segoe UI", system-ui, "Helvetica Neue", Arial, "Noto Sans", "Microsoft YaHei", "PingFang SC", sans-serif',
  mono: 'ui-monospace, "SF Mono", "SFMono-Regular", Menlo, Consolas, "Cascadia Mono", "Liberation Mono", monospace',
} as const;

/** Radii (§3.4). Concentric rule: inner = outer − gap. */
export const radius = {
  controlSm: 5,
  control: 6,
  controlLg: 8,
  chip: 6,
  menu: 10,
  card: 12,
  panel: 12,
  sheet: 16,
  window: 16,
  full: 9999,
  /** Default padding gap for the concentric formula. */
  concentricGap: 8,
} as const;

/** Concentric inner radius: `max(5, outer − gap)` (§3.4). */
export function concentricRadius(outer: number, gap = radius.concentricGap): number {
  return Math.max(radius.controlSm, outer - gap);
}

/** Control / row / bar heights (§3.7). */
export const control = {
  xs: 20,
  sm: 22,
  md: 24,
  lg: 32,
  hitMin: 28,
  rowCompact: 22,
  row: 24,
  rowComfortable: 28,
  barToolbar: 40,
  barToolbarCompact: 36,
  barStatus: 22,
  barPanel: 28,
  tabHeight: 28,
} as const;

/** Icon sizes + the stroke width that makes lucide read like SF Symbols. */
export const icon = {
  sm: 16,
  md: 20,
  lg: 24,
  strokeWidth: 1.5,
} as const;

/** Motion tokens (§6.1). Durations in ms for JS timers. */
export const duration = {
  instant: 0,
  fast: 100,
  base: 150,
  slow: 200,
  exit: 100,
} as const;

/** Easing curves (§6.1). */
export const easing = {
  outApple: "cubic-bezier(0.25, 1, 0.5, 1)",
  inApple: "cubic-bezier(0.4, 0, 1, 1)",
  ioApple: "cubic-bezier(0.32, 0.72, 0, 1)",
  snappy: "cubic-bezier(0.34, 1.28, 0.64, 1)",
} as const;

/** Blur radii + the hard budget from §5.3. */
export const blur = {
  thin: 18,
  regular: 24,
  thick: 32,
  popover: 8,
  budget: {
    /** ≤ 3 simultaneously visible blurred surfaces. */
    maxFaces: 3,
    /** ≤ 24px per surface. */
    maxRadius: 24,
    /** ≤ 25% of the viewport area. */
    maxAreaRatio: 0.25,
  },
} as const;

/** Shadow recipes (§3.5) — full CSS values, theme switched in CSS. */
export const shadow = {
  control: "var(--shadow-control)",
  popover: "var(--shadow-popover)",
  panel: "var(--shadow-panel)",
  highlight: "var(--shadow-inner-highlight)",
} as const;

/** Stacking order. */
export const zIndex = {
  base: 0,
  chrome: 10,
  popover: 40,
  modal: 50,
  toast: 60,
  tooltip: 70,
} as const;

/** CSS custom-property names, so code never types a raw `--foo` string twice. */
export const cssVars = {
  surfaceCanvas: "--surface-canvas",
  surface1: "--surface-1",
  surface2: "--surface-2",
  surface3: "--surface-3",
  accent: "--accent",
  accentFg: "--accent-fg",
  textPrimary: "--text-primary",
  textSecondary: "--text-secondary",
  textTertiary: "--text-tertiary",
  textQuaternary: "--text-quaternary",
  fillPrimary: "--fill-primary",
  fillHover: "--fill-hover",
  fillPress: "--fill-press",
  fillZebra: "--fill-zebra",
  separator: "--separator",
  borderStrong: "--border-strong",
  selectionBg: "--selection-bg",
  selectionTint: "--selection-tint",
  selectionBgInactive: "--selection-bg-inactive",
  matSolidThin: "--mat-solid-thin",
  matSolidRegular: "--mat-solid-regular",
  matSolidThick: "--mat-solid-thick",
  matSolidPopover: "--mat-solid-popover",
  focusRing: "--focus-ring",
  sysRed: "--sys-red",
  sysOrange: "--sys-orange",
  sysYellow: "--sys-yellow",
  sysGreen: "--sys-green",
  sysMint: "--sys-mint",
  sysTeal: "--sys-teal",
  sysCyan: "--sys-cyan",
  sysIndigo: "--sys-indigo",
  sysPurple: "--sys-purple",
  sysPink: "--sys-pink",
  sysBrown: "--sys-brown",
  fontUi: "--font-ui",
  fontMono: "--font-mono",
  durationFast: "--dur-fast",
  durationBase: "--dur-base",
  durationSlow: "--dur-slow",
  easeOutApple: "--ease-out-apple",
  easeIoApple: "--ease-io-apple",
  radiusControl: "--radius-control",
  radiusMenu: "--radius-menu",
  radiusPanel: "--radius-panel",
  radiusSheet: "--radius-sheet",
  radiusWindow: "--radius-window",
  controlMd: "--control-md",
  icon16: "--icon-16",
  blurThin: "--blur-thin",
  blurRegular: "--blur-regular",
  blurThick: "--blur-thick",
  blurPopover: "--blur-popover",
  blurBudgetMaxFaces: "--blur-budget-max-faces",
  blurBudgetMaxRadius: "--blur-budget-max-radius",
  blurBudgetMaxAreaRatio: "--blur-budget-max-area-ratio",
} as const;

/** CSS custom-property name. */
export type CssVarName = (typeof cssVars)[keyof typeof cssVars];

/**
 * Build a `var(--token)` reference.
 * Used where Tailwind cannot express a dynamic value (canvas overlays, panes).
 */
export function cssVar(name: CssVarName): string {
  return `var(${name})`;
}

/**
 * Convert a CSS hex colour to the 0xRRGGBB integer three.js expects.
 * Throws for non-hex input — silently returning 0 would paint black.
 */
export function hexToThreeColor(hex: string): number {
  const value = hex.trim();
  if (!/^#([0-9a-fA-F]{6})$/.test(value)) {
    throw new Error(`hexToThreeColor expects #RRGGBB, received: ${hex}`);
  }
  return Number.parseInt(value.slice(1), 16);
}

/**
 * three.js viewport palette for a theme (numeric values).
 * Grid/axis colours are derived from the semantic palette, not invented.
 */
export function viewportColors(theme: ThemeName): {
  background: number;
  grid: number;
  gridMajor: number;
  selection: number;
  hover: number;
  wireframe: number;
} {
  const p = palette[theme];
  return {
    background: hexToThreeColor(p.semantic.canvas),
    grid: hexToThreeColor(p.semantic.surface3),
    gridMajor: hexToThreeColor(p.semantic.ink1),
    selection: hexToThreeColor(p.semantic.selection),
    hover: hexToThreeColor(p.semantic.accent),
    wireframe: hexToThreeColor(p.semantic.ink1),
  };
}
