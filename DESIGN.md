---
name: "diff — Obsidian Dither Design System"
version: "3.0.0"
theme: "dark"
colors:
  surface-0: "#09090b"
  surface-1: "#0e0f14"
  surface-2: "#14151c"
  surface-3: "#1c1e28"
  border-subtle: "rgba(255, 255, 255, 0.057)"
  border-default: "rgba(255, 255, 255, 0.085)"
  border-strong: "rgba(255, 255, 255, 0.14)"
  specular-top: "rgba(255, 255, 255, 0.07)"
  text-primary: "#f4f4f6"
  text-secondary: "#a1a1aa"
  text-muted: "#71717a"
  text-dim: "#52525b"
  cta-bg: "#f4f4f6"
  cta-text: "#09090b"
  accent-sky: "#60a5fa"
  accent-gold: "#e6b968"
  accent-emerald: "#4ade80"
  accent-violet: "#a78bfa"
  accent-red: "#f87171"
  accent-rose: "#fb7185"
  accent-amber: "#f59e0b"
  semantic-win-strong: "#60a5fa"
  semantic-win-delta: "#4ade80"
  semantic-win-neutral: "#e4e4e7"
  semantic-win-weak: "#f87171"
  semantic-mastery: "#facc15"
typography:
  display-hero:
    fontFamily: "Space Grotesk"
    fontSize: "2rem"
    fontWeight: 700
    lineHeight: 1.0
    letterSpacing: "-0.035em"
  display-kpi:
    fontFamily: "Space Grotesk"
    fontSize: "1.3125rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.025em"
  body-md:
    fontFamily: "Plus Jakarta Sans"
    fontSize: "0.875rem"
    fontWeight: 500
    lineHeight: 1.45
  body-sm:
    fontFamily: "Plus Jakarta Sans"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.4
  label-kicker:
    fontFamily: "Plus Jakarta Sans"
    fontSize: "0.6875rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.09em"
  mono-stat:
    fontFamily: "JetBrains Mono"
    fontSize: "0.75rem"
    fontWeight: 700
    lineHeight: 1.25
  mono-micro:
    fontFamily: "JetBrains Mono"
    fontSize: "0.625rem"
    fontWeight: 600
    lineHeight: 1.2
spacing:
  base: "4px"
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "32px"
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  full: "9999px"
motion:
  ease-craft: "cubic-bezier(0.22, 1, 0.36, 1)"
  fast: "130ms"
  base: "170ms"
  reveal: "220ms"
  tooltip-warm-window: "320ms"
---

# Obsidian Dither · GPUI

Use the YAML above as the visual specification. Keep it aligned with [theme tokens](crates/diff-ui/src/theme.rs) and [embedded fonts](crates/diff-ui/src/assets.rs). Follow the [desktop acceptance criteria](PLAN-GPUI.md) when building a new screen.

## Screen composition

1. Preserve the player's immediate decision. On Tier List, keep mode, role and champion easy to locate. On builds, keep the champion, role, mode and actions visible. In draft, reserve space for both teams while recommendations update.
2. Start with [shared components](crates/diff-ui/src/components.rs). Use `view_masthead` for headers, `dither_rule` for dividers and `stat_box` for metrics. Use `game_icon` and `tooltip_card` for game assets, `toggle_switch` and `led_dot` for settings.
3. Derive presentation data before constructing the element tree. Follow the [build tabs](apps/diff-desktop/src/views/builds.rs) for section boundaries. Keep element IDs and scroll position stable across data updates.

## Hierarchy and color

| Purpose | Design rule |
|---|---|
| Window, panel, card and active layer | Use `SURFACE_0` through `SURFACE_3`. Separate groups with `border_seam()`, `border_line()` and `border_high()`. |
| Champion and primary KPI | Space Grotesk, 24–32 px. Give each area one dominant heading. |
| Labels and copy | Plus Jakarta Sans, 12–14 px. Use `TEXT_PRIMARY` for key data and `TEXT_SECONDARY` for context. |
| Numeric data | JetBrains Mono, 12 px. Align values and reserve room for signs and units. |
| Win rate and change | Use `wr_tone` for percentages and `delta_tone` for percentage points. Include the sign of a change. |
| Tier, rarity and rune path | Use `tier_hex`, `rarity_hex` and `rune_style_hex`. Pair color with a label or icon. |

The default theme is dark. Define surface, text, border and state tokens independently for any additional theme. Preserve artwork and semantic color meanings. Check contrast on the brightest part of a splash.

## Layout and motion

- Use a 4 px grid. Allow 4–8 px within controls, 16 px inside panels and 24–32 px between sections. Use 4–6 px radii for icons, 8–12 px for cards and 16 px for large surfaces.
- Apply ordered Bayer 4×4 dithering to image transitions and dividers. Keep text backgrounds quiet. Use cached images from diff-graphics.
- On narrower screens, reduce decoration first, then move secondary metrics. Keep filters, actions and dialog dismissal reachable. Confine table scrolling to the panel.
- Allow 130 ms for hover, 170 ms for state changes and up to 220 ms for reveals. Avoid replaying animations on scroll or data refresh.

## Interaction states

| State | Expected behavior |
|---|---|
| Hover, focus and selection | Hover changes the surface. Focus has a visible outline. Selection persists after pointer exit. |
| Loading and empty | Reserve the panel size. Explain empty results and offer a filter change. Never substitute 0% for missing data. |
| Offline and error | Preserve navigation, mark stale data and explain unavailable actions. |
| Dialog and tooltip | Keep content within the window. Escape dismisses the active layer and restores focus. Keep the inspected value visible. |

Compare 1040×680, 1360×860 and widescreen layouts at 100%, 125% and 150% scaling. Use a fixed fixture, long names and a missing icon. Check Tab, Enter, Escape, champion back navigation and Board/Table switching. Record dimensions, DPI and input state with visual defects.
