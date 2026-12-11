/**
 * AETHER-CAD · Tailwind theme aliases
 * ---------------------------------------------------------------------------
 * Design tokens live in `src/styles/tokens.css` (single source of truth).
 * This file ONLY aliases them into Tailwind utilities.
 *
 * Hard rules honoured here:
 *  - `theme.extend` only: the default palette (slate/emerald/rose/amber/cyan/…)
 *    is preserved because the legacy `App.tsx` shell still uses it. Removing it
 *    would break the old shell before WP-G1 rewrites it.
 *  - `darkMode: "class"`: ThemeProvider toggles `class="dark"` on <html> in
 *    addition to `data-theme`, so `dark:` utilities keep working for later WPs.
 *  - No external fonts: `fontFamily` is a system stack only.
 *
 * @type {import('tailwindcss').Config}
 */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  darkMode: "class",
  future: {
    // Only apply `hover:` when the device can actually hover (§4.1 state matrix).
    hoverOnlyWhenSupported: true,
  },
  theme: {
    extend: {
      colors: {
        // ── Semantic layer (values from tokens.css) ─────────────────────────
        accent: {
          DEFAULT: "rgb(var(--accent) / <alpha-value>)",
          fg: "rgb(var(--accent-fg) / <alpha-value>)",
        },
        canvas: "rgb(var(--surface-canvas) / <alpha-value>)",
        surface: {
          1: "rgb(var(--surface-1) / <alpha-value>)",
          2: "rgb(var(--surface-2) / <alpha-value>)",
          3: "rgb(var(--surface-3) / <alpha-value>)",
        },
        fill: {
          DEFAULT: "var(--fill-primary)",
          hover: "var(--fill-hover)",
          press: "var(--fill-press)",
          // Pre-blended 40 % alias: `fill` already carries its own alpha, so an
          // alpha modifier (`bg-fill/40`) cannot be applied to it (P1-2).
          zebra: "var(--fill-zebra)",
        },
        ink: {
          DEFAULT: "var(--text-primary)",
          2: "var(--text-secondary)",
          3: "var(--text-tertiary)",
          4: "var(--text-quaternary)",
        },
        separator: "var(--separator)",
        border: {
          DEFAULT: "var(--separator)",
          strong: "var(--border-strong)",
        },
        selection: {
          DEFAULT: "var(--selection-bg)",
          inactive: "var(--selection-bg-inactive)",
          // Pre-blended 20 % alias for selected-row tints (P1-2). `selection`
          // is a complete colour, so `bg-selection/20` would be dropped by
          // Tailwind; use `bg-selection-tint` instead.
          tint: "var(--selection-tint)",
        },
        focus: "var(--focus-ring)",
        // ── HIG status colours (theme-switched through CSS vars) ───────────
        status: {
          red: "rgb(var(--sys-red) / <alpha-value>)",
          orange: "rgb(var(--sys-orange) / <alpha-value>)",
          yellow: "rgb(var(--sys-yellow) / <alpha-value>)",
          green: "rgb(var(--sys-green) / <alpha-value>)",
          mint: "rgb(var(--sys-mint) / <alpha-value>)",
          teal: "rgb(var(--sys-teal) / <alpha-value>)",
          cyan: "rgb(var(--sys-cyan) / <alpha-value>)",
          indigo: "rgb(var(--sys-indigo) / <alpha-value>)",
          purple: "rgb(var(--sys-purple) / <alpha-value>)",
          pink: "rgb(var(--sys-pink) / <alpha-value>)",
          brown: "rgb(var(--sys-brown) / <alpha-value>)",
        },
      },

      fontFamily: {
        ui: [
          "-apple-system",
          "BlinkMacSystemFont",
          "SF Pro Text",
          "SF Pro Display",
          "Segoe UI Variable Text",
          "Segoe UI",
          "system-ui",
          "Helvetica Neue",
          "Arial",
          "Noto Sans",
          "Microsoft YaHei",
          "PingFang SC",
          "sans-serif",
        ],
        mono: [
          "ui-monospace",
          "SF Mono",
          "SFMono-Regular",
          "Menlo",
          "Consolas",
          "Cascadia Mono",
          "Liberation Mono",
          "monospace",
        ],
      },

      fontSize: {
        caption2: [
          "var(--text-caption2-size)",
          {
            lineHeight: "var(--text-caption2-line)",
            letterSpacing: "var(--text-caption2-tracking)",
            fontWeight: "400",
          },
        ],
        caption: [
          "var(--text-caption-size)",
          {
            lineHeight: "var(--text-caption-line)",
            letterSpacing: "var(--text-caption-tracking)",
            fontWeight: "400",
          },
        ],
        footnote: [
          "var(--text-footnote-size)",
          {
            lineHeight: "var(--text-footnote-line)",
            letterSpacing: "var(--text-footnote-tracking)",
            fontWeight: "400",
          },
        ],
        body: [
          "var(--text-body-size)",
          {
            lineHeight: "var(--text-body-line)",
            letterSpacing: "var(--text-body-tracking)",
            fontWeight: "400",
          },
        ],
        // 02 §3.2.2 emphasised body: same metrics as `body`, weight 500.
        "body-em": [
          "var(--text-body-em-size)",
          {
            lineHeight: "var(--text-body-em-line)",
            letterSpacing: "var(--text-body-em-tracking)",
            fontWeight: "500",
          },
        ],
        // macOS "Headline Bold": panel / dock titles (13/16 semibold).
        headline: [
          "var(--text-headline-size)",
          {
            lineHeight: "var(--text-headline-line)",
            letterSpacing: "var(--text-headline-tracking)",
            fontWeight: "600",
          },
        ],
        subhead: [
          "var(--text-subhead-size)",
          {
            lineHeight: "var(--text-subhead-line)",
            letterSpacing: "var(--text-subhead-tracking)",
            fontWeight: "500",
          },
        ],
        title3: [
          "var(--text-title3-size)",
          {
            lineHeight: "var(--text-title3-line)",
            letterSpacing: "var(--text-title3-tracking)",
            fontWeight: "600",
          },
        ],
        title2: [
          "var(--text-title2-size)",
          {
            lineHeight: "var(--text-title2-line)",
            letterSpacing: "var(--text-title2-tracking)",
            fontWeight: "600",
          },
        ],
        title1: [
          "var(--text-title1-size)",
          {
            lineHeight: "var(--text-title1-line)",
            letterSpacing: "var(--text-title1-tracking)",
            fontWeight: "400",
          },
        ],
        // 02 §3.2.2 numeric readout step: 12/16, tabular figures. Tailwind's
        // fontSize plugin cannot emit `font-variant-numeric`, so `.text-num`
        // also declares tabular-nums in `styles/tailwind.css` (utilities layer).
        num: [
          "var(--text-num-size)",
          {
            lineHeight: "var(--text-num-line)",
            letterSpacing: "var(--text-num-tracking)",
            fontWeight: "400",
          },
        ],
      },

      spacing: {
        0: "var(--space-0)",
        1: "var(--space-1)",
        2: "var(--space-2)",
        3: "var(--space-3)",
        4: "var(--space-4)",
        5: "var(--space-5)",
        6: "var(--space-6)",
        7: "var(--space-7)",
        8: "var(--space-8)",
        9: "var(--space-9)",
        10: "var(--space-10)",
        11: "var(--space-11)",
        12: "var(--space-12)",
      },

      borderRadius: {
        control: "var(--radius-control)",
        "control-sm": "var(--radius-control-sm)",
        "control-lg": "var(--radius-control-lg)",
        chip: "var(--radius-chip)",
        menu: "var(--radius-menu)",
        panel: "var(--radius-panel)",
        card: "var(--radius-card)",
        sheet: "var(--radius-sheet)",
        window: "var(--radius-window)",
      },

      boxShadow: {
        control: "var(--shadow-control)",
        popover: "var(--shadow-popover)",
        panel: "var(--shadow-panel)",
        highlight: "var(--shadow-inner-highlight)",
        focus: "0 0 0 3px var(--focus-ring)",
        "focus-sm": "0 0 0 2px var(--focus-ring)",
      },

      backdropBlur: {
        thin: "var(--blur-thin)",
        regular: "var(--blur-regular)",
        thick: "var(--blur-thick)",
        popover: "var(--blur-popover)",
      },

      backdropSaturate: {
        160: "1.6",
        170: "1.7",
        180: "1.8",
      },

      transitionTimingFunction: {
        "out-apple": "var(--ease-out-apple)",
        "in-apple": "var(--ease-in-apple)",
        "io-apple": "var(--ease-io-apple)",
        snappy: "var(--ease-snappy)",
      },

      transitionDuration: {
        instant: "var(--dur-instant)",
        fast: "var(--dur-fast)",
        base: "var(--dur-base)",
        slow: "var(--dur-slow)",
        exit: "var(--dur-exit)",
      },

      height: {
        control: "var(--control-md)",
        "control-sm": "var(--control-sm)",
        "control-xs": "var(--control-xs)",
        "control-lg": "var(--control-lg)",
        row: "var(--row-regular)",
        "row-compact": "var(--row-compact)",
        "row-comfortable": "var(--row-comfortable)",
        toolbar: "var(--bar-toolbar)",
        "toolbar-compact": "var(--bar-toolbar-compact)",
        status: "var(--bar-status)",
        panel: "var(--bar-panel)",
        tab: "var(--tab-height)",
        icon: "var(--icon-16)",
      },

      width: {
        control: "var(--control-md)",
        "control-sm": "var(--control-sm)",
        "control-lg": "var(--control-lg)",
        icon: "var(--icon-16)",
      },

      minHeight: {
        hit: "var(--hit-min)",
        row: "var(--row-regular)",
      },

      minWidth: {
        hit: "var(--hit-min)",
      },

      zIndex: {
        base: "var(--z-base)",
        chrome: "var(--z-chrome)",
        popover: "var(--z-popover)",
        modal: "var(--z-modal)",
        toast: "var(--z-toast)",
        tooltip: "var(--z-tooltip)",
      },
    },
  },
  plugins: [],
};
