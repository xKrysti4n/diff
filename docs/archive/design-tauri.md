---
name: "diff — Obsidian Dither Design System"
version: "2.0.0"
theme: "dark"
colors:
  surface-0: "#09090b"
  surface-1: "#0e0f14"
  surface-2: "#14151c"
  surface-3: "#1c1e28"
  border-subtle: "rgba(255, 255, 255, 0.075)"
  border-default: "rgba(255, 255, 255, 0.12)"
  border-strong: "rgba(255, 255, 255, 0.18)"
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
  accent-rose: "#fb7185"
  accent-amber: "#f59e0b"
  semantic-win-strong: "#60a5fa"
  semantic-win-delta: "#4ade80"
  semantic-win-neutral: "#e4e4e7"
  semantic-win-weak: "#ef4444"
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

# diff — Design System (`DESIGN.md`)

> Historical Tauri reference. For native development use [DESIGN.md](../../DESIGN.md). **Tauri only:** Read this document in full before creating or modifying any UI component in `apps/diff-app/src/`. The YAML front matter defines normative tokens; the sections below define layout architecture, dithering craft, motion constraints, and hard guardrails.

---

## 1. Overview

**Aesthetic North Star:** Ultra-clean obsidian minimalism inspired by **Linear**, **Raycast**, and **DPM.lol**, anchored by a signature **Ordered Bayer 4×4 Dithering** visual motif and high-density, zero-clutter League of Legends analytics.

### Core Pillars
1. **Obsidian Tonal Depth (Zero "Boxes-in-Boxes"):** Hierarchy comes from restrained surface stepping (`#09090b` → `#0e0f14` → `#14151c` → `#1c1e28`), crisp `1px` hairline borders, and quiet top specular bevels—never thick borders, saturated card fills, or stacked nested panels.
2. **Intentional Bayer 4×4 Dithering:** Dithering is `diff`'s recognizable brand texture—applied to hero splash backdrops, quiet background grain, stippled section dividers, portrait drop shadows, active matrix tabs, and matchup delta bars—while keeping every functional game asset razor-sharp.
3. **Champion-Reactive Accent Temperature:** Base chrome stays monochrome obsidian + platinum (`#f4f4f6`). Champion pages dynamically adopt a single restrained accent palette from `championAccentTheme(champ)` (`apps/diff-app/src/lib/theme.ts`), tinting the Bayer backdrop and key active indicators without turning the UI into a rainbow.
4. **Champ-Select Speed (< 220ms):** Every interaction feels physical, immediate, and flicker-free. Switching roles, filters, or champions never blanks the viewport to a full-screen loading spinner.

---

## 2. Colors

All base surfaces and utility classes live in `apps/diff-app/src/index.css`; champion palettes live in `apps/diff-app/src/lib/theme.ts`.

### Surface & Text Hierarchy
| Token | Value | Strict Usage Boundary |
| :--- | :--- | :--- |
| `--surface-0` | `#09090b` | Root obsidian canvas and Bayer dark pixel floor. |
| `--surface-1` | `#0e0f14` | Primary cards (`.surface-panel`), left build rail, dropdowns, DPM analytics tiles. |
| `--surface-2` | `#14151c` | Icon wells, segmented track backgrounds, inactive item/skill slots. |
| `--surface-3` | `#1c1e28` | Hover elevation on rows, interactive buttons, and active icon wells. |
| Primary Text | `#f4f4f6` / `#ffffff` | Champion names, active tab labels, primary KPI values. |
| Secondary Text | `#a1a1aa` | Uppercase section kickers, subtitles, inactive tab labels. |
| Muted / Dim Text | `#71717a` / `#52525b` | Pick rates, sample counts, disabled or low-sample metadata. |
| Platinum Primary CTA | `#f4f4f6` bg / `#09090b` text | Reserved **exclusively** for the single primary action per view (e.g., `Sync Runes`) and active mode/view pills. |

### Champion-Reactive Accents (`apps/diff-app/src/lib/theme.ts`)
Used for `<DitherBackdrop />` `ditherRgb`, active build-rail indicator, active matrix tab underline, and subtle radial glow:
- **Sky (`#60a5fa` / RGB `147, 197, 253`):** Default & Supports (e.g., Ryze, Gwen, Yasuo)
- **Gold (`#e6b968` / RGB `243, 212, 152`):** Marksmen (e.g., Jhin, Ezreal, Lux)
- **Emerald (`#4ade80` / RGB `134, 239, 172`):** Tanks & Shadow Isles (e.g., Viego, Amumu, Thresh)
- **Violet (`#a78bfa` / RGB `196, 181, 253`):** Mages (e.g., Ahri, Syndra, Viktor)
- **Rose (`#fb7185` / RGB `253, 164, 175`):** Assassins & Noxus/Darkin (e.g., Aatrox, Darius, Zed)
- **Amber (`#f59e0b` / RGB `252, 211, 77`):** Fighters (e.g., Leona, Lee Sin)

### Semantic Data Colors
| Meaning | Hex | Rule |
| :--- | :--- | :--- |
| Strong Win Rate (`≥ 51.5%`) | `#60a5fa` | Primary positive WR indicator in tables, rail, and item matrix. |
| Positive Delta / Matchup | `#4ade80` | `+X.X%` matchup advantage bars and `Sync ✓` confirmation. |
| Neutral Win Rate (`49.5% – 51.4%`) | `#e4e4e7` | Balanced performance; avoids visual noise. |
| Weak Win Rate (`< 49.5%`) | `#ef4444` / `#f87171` | Underperforming items/builds and negative matchup deltas. |
| Mastery / OTP / Ultimate | `#facc15` / `#fde047` | OTP crown filter, `R` skill level cells, and `S+` tier highlights. |
| Rune Tree Accents (`RuneMatrix.tsx`) | Precision `#e6b968`, Domination `#f87171`, Sorcery `#818cf8`, Inspiration `#38bdf8`, Resolve `#4ade80` | Applied only to active rune rings and tree glow. |
| Tier Rings (`TierListView.tsx`) | `S+` `#e5b85c`, `S` `#a78bfa`, `A` `#5eead4`, `B` `#a1a1aa`, `C` `#d9895b`, `D` `#e06c75` | `1px` border + subtle outer glow on `40×40` champion icons. |

---

## 3. Typography

Loaded in `apps/diff-app/index.html` and mapped via `@theme` in `apps/diff-app/src/index.css`:
- **Display (`--font-display` / `.font-display`):** `Space Grotesk` (`600`, `700`) — Champion hero names, Top 3 Spotlight titles, and primary KPI figures. Always pair with tight tracking (`-0.025em` to `-0.035em`).
- **UI Body (`--font-sans`):** `Plus Jakarta Sans` (`400`, `500`, `600`, `700`, `800`) — Controls, labels, build names, tooltips, and kickers.
- **Data & Stats (`--font-mono`):** `JetBrains Mono` (`400`–`800`) — Win rates, pick rates, ban rates, match counts, patch tags, gold costs, and `1–18` skill grids. **Always pair numeric values with `.tabular-nums`.**

### Scale Discipline
| Role | Size | Weight | Font & Style |
| :--- | :--- | :--- | :--- |
| Hero Champion Name | `32px` (`2rem`) | `700` | `Space Grotesk`, `leading-none`, `-0.035em` |
| Hero KPI (`Win rate`, `Matches`) | `21px` | `600` | `Space Grotesk` / `JetBrains Mono`, `tabular-nums` |
| Section Kicker | `10.5px–11px` | `700` | `Plus Jakarta Sans`, `uppercase`, `tracking-[0.08em–0.1em]`, `#a1a1aa` |
| Matrix Data Cell (`WR`) | `12px` | `700` | `JetBrains Mono`, `tabular-nums` |
| Matrix Sub-metrics (`PR` / `Games`) | `10px` / `9.5px` | `500–600` | `JetBrains Mono`, `#71717a` / `#52525b` |

---

## 4. Layout

Use a strict `4px` / `8px` spacing rhythm (`gap-2`, `gap-3`, `gap-4`, `p-4`, `px-5`). Separate major architectural bands with `.dither-rule` instead of wrapping entire page sections in redundant outer boxes.

### A. Builds View (`apps/diff-app/src/features/champion/ChampionView.tsx`)
1. **Bayer-Dithered Cinematic Hero:**
   - Top utility strip: Back, Switch Champion (`Cmd/Ctrl+K`), Mode switcher, Rank crest + Patch, and Audio mute toggle.
   - Main row: `56×56` / `64×64` square portrait with offset `.dither-shadow`, champion title, inline KPIs (`Win rate`, `Pick rate`, `Matches`), and Platinum `Sync Runes` + secondary `Spells` buttons.
2. **Top Split (`lg:grid-cols-[276px_1fr]`):**
   - **Left Build Selector Rail:** Segmented sort bar (`Best | Win Rate | Common` with sliding indicator) + OTP Crown toggle, followed by grouped feeds: **Emerald+ Builds** (live from `analytics.coreSets`), **OTP Builds** (KR/EUW Master+ slot), and **Pro Builds** (`vs` matchup slot).
   - **Right Active Build Sheet (`xl:grid-cols-[auto_1fr]`):**
     - **Compact Runes** (`<RuneMatrix />` as tight `inline-grid`—zero center void between primary and secondary trees) separated by a dashed hairline from:
     - **Item Progression** (`Starter → Core 1 → Boots → Core 2 → Core 3 → Late`) + **Stippled `1–18` Skill Leveling Matrix** with real DataDragon `Q/W/E/R` icons.
3. **Full-Width Diversity & Match Analytics (`apps/diff-app/src/features/champion/BuildAnalyticsSection.tsx`):**
   - **2×2 Diversity Grid (`<SpotlightCard />`):** `Summoner Spells` | `Skill Priority` | `Boots` | `Starting Items`. Low-sample options dim to `opacity-35` and restore to `opacity-100` on hover.
   - **Items Matrix (`2 | 3 | 4 | 5`):** Sliding segmented header with `.dither-tab-active`. Left column aligns `ITEM SETS` + `ITEM 1 / 2 / 3` (+ `4 / 5`) with `winrate / pickrate / games` bottom-aligned; right columns render vertical item stacks and per-slot stats.
4. **Matchups & Mode Extensions:** Two-column `Strong against / Weak against` list with square champion icons and stippled dither delta bars; `ARAM Mayhem Augments` grid when mode is `aramMayhem`.

### B. Tier List View (`apps/diff-app/src/features/tierlist/TierListView.tsx`)
- Same `#09090b` canvas, `.dither-grain`, and `.dither-rule`.
- **Top 3 Meta Spotlight** cards over subtle splash tint with metallic `#1/#2/#3` badges.
- **Single Compact Filter Bar:** Role pills (`All / TOP / JGL / MID / ADC / SUP`), custom Rank dropdown with official LoL `ranked-mini-crests`, `/` keyboard-focused search, and `Table / Board` toggle.
- **Zero-Flicker Data Flow:** Fetch once per `(mode, rank)`. Role and search filtering run instantaneously client-side (`0ms`). Mode/rank changes keep stale rows visible with subtle opacity transition. Clicking any champion navigates directly to Builds.

---

## 5. Elevation, Depth & The Dithering Motif

### Surface Classes (`apps/diff-app/src/index.css`)
- **`.surface-deck`:** Elevated hero/primary deck — subtle vertical obsidian gradient (`rgba(18,19,25,0.86)` → `rgba(12,13,17,0.95)`), `1px` `rgba(255,255,255,0.08)` border, `inset 0 1px 0 rgba(255,255,255,0.07)` specular bevel, and `0 18px 42px rgba(0,0,0,0.45)` ambient shadow.
- **`.surface-panel`:** Standard panel — `rgba(15,16,21,0.8)`, `1px` `rgba(255,255,255,0.075)` border, `inset 0 1px 0 rgba(255,255,255,0.045)`.
- **Floating Overlays (`<GameTooltip />`, Dropdowns, Command Palette):** `bg-[#0e0f15]/96`, `border-white/[0.15]`, `backdrop-blur-xl`, `shadow-[0_18px_44px_rgba(0,0,0,0.75)]`.

### Signature Dithering System
| Utility / Component | Exact Spec | Where Used |
| :--- | :--- | :--- |
| `<DitherBackdrop />` | Real-time `4×4` Bayer ordered dithering on HTML `<canvas>` sized dynamically via `ResizeObserver` at `pixelSize={2}` (strict 1:1 square pixels, zero stretching), contrast-lifted luminance, transparent dark pixels, tinted with `theme.ditherRgb` at `opacity: 0.62`, framed in a `760×250` right-aligned hero stage fading smoothly into `#09090b`. | Champion Hero art stage (`ChampionView.tsx`). |
| `.dither-grain` | `radial-gradient(rgba(255,255,255,0.045) 1px, transparent 1px)` at `4px × 4px`. | Ambient background texture across views. |
| `.dither-rule` | `3px` height, `3px × 3px` radial dot pattern at `rgba(255,255,255,0.15)`, `opacity: 0.65`. | Horizontal dividers between major sections. |
| `.dither-shadow` | `3px × 3px` stippled dot matrix at `rgba(255,255,255,0.28)`. | Offset drop-shadow behind champion hero portrait. |
| `.dither-tab-active` | `4px × 4px` dot grain layered over subtle white top-to-bottom sheen. | Active segmented tabs in Items Matrix & build rail. |

**Rule of Restraint:** Never apply dithering, grayscale, or opacity wash to functional game icons (items, runes, champions, summoner spells, skill icons, rank crests). They must remain crisp and full-color.

---

## 6. Shapes

| Element Type | Border Radius | Notes |
| :--- | :--- | :--- |
| Skill grid dots / micro badges | `4px`–`6px` (`rounded` / `rounded-md`) | Crisp tactical geometry for `1–18` cells and `Q/W/E/R` overlays. |
| Item, spell & champion square icons | `8px` (`rounded-lg`) | Consistent `1px` `border-white/[0.14–0.18]` framing. |
| Cards, panels, tooltips & inputs | `12px` (`rounded-xl`) | Standard radius for `.surface-panel`, `<SpotlightCard />`, `<GameTooltip />`. |
| Hero decks & modal containers | `12px`–`16px` (`rounded-xl` / `rounded-2xl`) | Never exceed `16px` on structural containers. |
| Runes & status badges | `9999px` (`rounded-full`) | Circular rune nodes (Keystone `44–56px`, minor `32–40px`) and small status pills only. |

---

## 7. Components

### `<DitherBackdrop />` (`apps/diff-app/src/components/DitherBackdrop.tsx`)
- Renders splash art through a `4×4` Bayer threshold matrix (`BAYER4`) with a `220ms` ease-out luminance reveal on champion switch.
- Gracefully falls back to a desaturated CSS splash background if CORS/image loading fails.

### `<SpotlightCard />` (`apps/diff-app/src/components/SpotlightCard.tsx`)
- Obsidian card with a `240px` cursor-tracked radial specular light (`--mx`, `--my`, `--spot-o`) updated directly via DOM CSS variables (**zero React re-renders on `mousemove`**).

### `<GameTooltip />` & `useGameTooltip()` (`apps/diff-app/src/components/GameTooltip.tsx`)
- Portal-rendered floating glass tooltip (`max-w-[274px]`, `z-[9999]`) displaying icon, title, gold/metric badge in `#f6d78a` mono, subtitle, and description.
- **Origin-Aware Positioning:** Flips above/below cursor and clamps to viewport edges.
- **320ms Warm Window:** First hover plays `.animate-tooltip-pop` (`135ms`); gliding across adjacent items or runes switches content instantaneously with zero animation replay.

### `<RuneMatrix />` (`apps/diff-app/src/components/RuneMatrix.tsx`)
- Renders Primary tree, Secondary tree, and 3×3 Stat Shards as a compact `inline-grid` (no stretched empty middle gap).
- Active runes display full-color icons with tree-colored ring glow; unselected runes dim cleanly. All nodes wire into `<GameTooltip />`.

### Buttons & Segmented Controls
- **Primary CTA:** Platinum `#f4f4f6` fill, `#09090b` bold text, `rounded-lg`, `.tactile-press`. One primary CTA per view (`Sync Runes`). On click, triggers `.cta-sweep` light pass and `.animate-check-draw` SVG checkmark.
- **Secondary Action:** `bg-white/[0.04]`, `border-white/[0.1]`, `#e4e4e7` text, hover `bg-white/[0.08]`, `.tactile-press`.
- **Segmented Controls:** `Best | Win Rate | Common` and `2 | 3 | 4 | 5` use a sliding GPU `translateX` indicator (`--ease-craft`) rather than abrupt background toggling.

---

## 8. Motion, Hover & Tactile Craft

> **Motion Philosophy (Linear / Raycast / Emil Kowalski / Rauno Freiberg):**
> - Keep every interactive transition **under 220ms** using `--ease-craft: cubic-bezier(0.22, 1, 0.36, 1)`.
> - Never add heavy bounce or slow entrance animations to high-frequency list rows; reserve signature motion for deliberate state changes (champion swap, build swap, `Sync to LoL`).
> - Always honor `@media (prefers-reduced-motion: reduce)` (already enforced in `index.css` and `DitherBackdrop.tsx`).

| Interaction | Spec | Source |
| :--- | :--- | :--- |
| **Bayer Dither Reveal** | `220ms` cubic ease-out luminance threshold sweep on champion change. | `DitherBackdrop.tsx` |
| **Sliding Segmented Indicators** | GPU `translateX` pill/underline on sort & matrix tabs. | `ChampionView.tsx`, `BuildAnalyticsSection.tsx` |
| **Cursor-Tracked Specular Glow** | `--mx/--my` radial light with `200ms` opacity fade. | `SpotlightCard.tsx` |
| **Live Matrix Cross-Highlight** | Hovering or clicking any item in `ITEM 1–5` / `Boots` illuminates matching `ITEM SETS` and dims non-matching columns. | `BuildAnalyticsSection.tsx` |
| **Instant-Scan Game Tooltip** | `135ms` origin-aware pop + `320ms` warm window. | `GameTooltip.tsx` |
| **Tactile Press** | `.tactile-press` (`active:scale-[0.97]`, `130ms`). | `index.css` |
| **Build Swap Cascade** | `.animate-build-cascade` (`170ms`, staggered `32ms` per core item tile). | `ChampionView.tsx`, `index.css` |
| **Morphing Sync CTA** | `420ms` `.cta-sweep` sheen + `240ms` `.animate-check-draw` SVG stroke. | `ChampionView.tsx`, `index.css` |
| **Optional Micro-Sounds** | Synthesized Web Audio API (`playUiTick`, `playBuildSelect`, `playSyncSuccess`), 0 KB assets, persisted mute toggle (`diff_ui_sound_enabled`). | `src/lib/sound.ts` |

---

## 9. Do's and Don'ts (AI Agent Guardrails)

### Do
- **Do** use `--surface-0` through `--surface-3` and `.surface-panel` / `.surface-deck` for all containers.
- **Do** pair every numeric stat (WR, PR, BR, games, gold, patch) with `font-mono tabular-nums`.
- **Do** use `<GameTooltip />` + `useGameTooltip()` for item, rune, spell, augment, and counter details.
- **Do** use official League of Legends assets (DataDragon spell/item/champion icons, CommunityDragon rune styles & `ranked-mini-crests`).
- **Do** preserve stale data with a subtle opacity transition during async refetches instead of unmounting the view.
- **Do** add `.tactile-press` to interactive buttons, tabs, and selectable build tiles.

### Never Do This (Strict Prohibitions)
- **Never** invent arbitrary hex colors, neon purple/indigo gradients, or heavy drop-shadows outside the tokens in this file.
- **Never** stack bordered boxes inside bordered boxes ("boxes-in-boxes")—use hairline dividers, `.dither-rule`, or whitespace instead.
- **Never** dither, blur, or desaturate functional game icons (items, runes, champions, spells, rank crests).
- **Never** use more than **one** Platinum primary CTA (`#f4f4f6` bg / `#09090b` text) per view header.
- **Never** replace `<GameTooltip />` with static `"Hover for details..."` footer bars.
- **Never** clear the table or build sheet to a blank `"Loading..."` screen when switching roles, filters, or modes.
- **Never** animate high-frequency table rows with spring/bounce physics or transitions longer than `220ms`.
- **Never** use stretched `grid` wrappers around `<RuneMatrix />` that create empty horizontal voids between rune trees—keep it compact (`inline-grid` / `xl:grid-cols-[auto_1fr]`).
