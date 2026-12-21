# 09 · shadcn, high density, many charts, random palette (authoritative; overrides colour/shape of 06/07/08)

What the owner said, in order:
- The Morandi version is "这太淡了". They want more saturation.
- "我喜欢类shadcn那种感觉，高密度高图表的"
- They were offered 4 fixed palettes and replied "这些都不行".
- Then: "应该有随机颜色，这样我来不断随机". They want a random palette they can keep re-rolling.

Still valid:
- No rings, goals, focus or 专注, and no insight panels.
- The overview fits on one screen (bento structure from 08 §4, the judges' winner, variant c).
- Each page keeps its own archetype (06 §5).
- The density rules in 06 §3 apply and are pushed further here.

## 1. shadcn look (neutral UI chrome)

The UI is neutral zinc, as in shadcn/ui "new-york". Colour lives in data and in the primary accent.

| Element | Light | Dark |
|---|---|---|
| Background | `#FFFFFF` | `#09090B` |
| Page canvas | `#FAFAFA` | `#09090B` |
| Card | `#FFFFFF`, 1px `#E4E4E7` border, radius 8px | `#09090B`, 1px `#27272A` border |
| Shadow | `0 1px 2px rgba(0,0,0,.04)` | none |
| Foreground | `#09090B` | `#FAFAFA` |
| Muted foreground | `#71717A` | `#A1A1AA` |
| Muted | `#F4F4F5` | `#27272A` |
| Primary | the palette primary | the palette primary |

- **Card header:** `CardTitle` 13px/600 plus a `CardDescription` line (11.5px muted), with an optional right action. Content sits directly below.
- **Controls:**
  - Buttons are 24–28px.
  - The primary button uses the palette primary.
  - Outline buttons use the border and turn muted on hover.
  - Tabs are a muted track with a white active pill (shadcn Tabs).
  - Badges are outline or secondary.
- **Typography:**
  - Base 12px; KPI numerals 22–26px/700 in the foreground colour. Δ badges carry a small tinted background, green or red by direction.
  - Optional uppercase micro-labels are not allowed. Use plain labels.
- **Tiles:** uniform radius 8. Shapes are plain rectangles.

## 2. Random palette (the key feature)

### `app/src/lib/palette.ts`, pure TS with no dependencies

1. `generatePalette(seed?: number): Palette` is a deterministic PRNG (mulberry32) seeded from `seed`, or from a random seed when none is given.
2. It works in OKLCH and converts to sRGB hex with gamut clipping by chroma reduction.
3. **Primary:**
   - random hue 0–360
   - L ≈ 0.55–0.66 (light), C ≈ 0.14–0.22
   - It must be clearly saturated but not neon. Check contrast ≥ 4.5:1 for white text on the primary, adjusting L if needed.
4. **Chart palette, 8 colours.** Pick a random harmony scheme:
   - analogous spread
   - complementary split
   - triadic
   - tetradic
   - "primary + 7 evenly spaced hues with jitter"

   Each colour has L 0.58–0.74 and C 0.12–0.20. Neighbouring colours must differ by at least 25° in hue or at least 0.08 in L. All 8 must be distinguishable, with a minimum OKLab ΔE between any two.
5. **Dark variants:** each colour gets L +0.06–0.10 and C −0.01.
6. **Heat ramp:** 5 levels from the primary hue, running from near-background to primary, for light and dark.
7. **Accent hue usage:** `--primary`, `--primary-text` (L adjusted for ≥ 4.5:1 on the card), `--primary-soft` (12%), `--ring`.
8. **Web data colour:** chart colour #2, or the colour most distant in hue from the primary.
9. **Returns** `{ seed, scheme, primary, chart[8], heat[5], dark: {...same}, web }`.

### `applyPalette(p)`

- Sets CSS variables on `<html>`: `--primary-base`, `--chart-1..8`, `--heat-0..4` (heat-0 stays neutral), `--web`, and the dark-mode equivalents through a `<style id="tai-palette">` block with `:root{}` and `html.dark{}` rules.
- Dispatches `window` event `tai:palette`.
- Every chart, ECharts ones included, listens for that event and re-themes in place without a reload. `lib/charts.ts` theme getters read the CSS variables at call time, and `Chart.vue` calls `setOption` again on the event.

### Persistence

- localStorage key `tai.palette`: `{ current: seed|null, history: seed[] (last 30), favorites: seed[] }`.
- `null` means the default palette, which is the seed a curated default resolves to: the shadcn teal-blue mix built from seed `DEFAULT_SEED`.
- A seed reproduces its palette exactly.
- The custom-accent mechanism (config ThemeColor) remains. If the user picks a fixed accent colour in Settings, it overrides the generated primary only.

### UI

1. **TopBar:**
   - A dice icon button sits left of the gear.
   - Click: roll a new random palette and apply it instantly, with a 200ms cross-fade on colours (transition on background-color, fill and stroke).
   - Shift+click goes back to the previous palette.
   - Right-click opens a small menu:
     - ← 上一个 / 下一个 →
     - ★ 收藏当前
     - 复制配色码 (the seed as base36, e.g. `#k3f9a2`)
     - 输入配色码…
     - 恢复默认
2. **Keyboard:** `Alt+R` rolls and `Alt+Shift+R` goes back. Both are ignored while typing in inputs.
3. **Settings › 外观 › "配色":**
   - shows the current palette swatches (primary plus 8 chart colours plus the heat ramp), the scheme name and the code
   - a "随机" button and a history strip of the last 30 as clickable mini swatch rows
   - favourites with remove (×) and "恢复默认"
4. **Toast** after a roll: "已切换配色 #k3f9a2 · ★收藏 · 撤销".

## 3. High density, many charts ("高密度高图表")

- **More charts per page.** Each card pairs a numeral with a chart. Use the shadcn charts vocabulary:
  - area charts (gradient fill 30%→0%)
  - stacked and grouped bar charts
  - horizontal bar lists
  - radial or donut
  - radar
  - line with dots
  - heatmap
  - sparkline KPI cards
- **KPI cards:** label, numeral, Δ badge and a 32–40px sparkline or area chart inside the card.
- **Shared chart style (shadcn charts):**
  - dashed horizontal gridlines in border colour, no vertical grid
  - axis labels 10.5px muted on the left, sparse x labels
  - tooltip as a small card (border, radius 6, shadow): label, then rows of colour square, name and value
  - legend below as small colour squares
  - bars with radius 4 at the top; stacked segments separated by a 1px gap
  - animations 300–400ms
- **Overview (one screen, bento):** keep the 08 §4 structure but render it in shadcn cards. Each tile gets a real chart:
  - hero area or bar chart
  - spotlight bars
  - 24-hour bar strip
  - web list plus hourly bars
  - category stacked bar plus a mini donut
  - stat cards with sparklines (not bare numbers)
  - movers diverging bars
  - heat calendar plus weekly bars

  It must still fit 1440×900, 1280×800, 1920×1080 and 1080×720 with no vertical scroll, in day and week views, light and dark. At 1920 it adds columns or charts instead of stretching.
- **Other pages:** keep their archetypes, but every region gains a chart where useful:
  - apps workbench inspector: area, hour bars and calendar
  - app detail: more chart sections, e.g. a monthly area and a weekday radar
  - web: stream, bubbles, history, and also a category stacked area and a dwell histogram
  - site detail report: each section has a chart
  - categories mosaic: a mini sparkline per tile
  - settings: remains the Apple-Settings-style list, but in shadcn styling

## 4. Logo

- The logo must look right under any random palette. Make it **neutral**: a zinc-900 rounded tile (white in dark mode) with a white T mark (zinc-900 in dark mode).
- One small accent element uses `currentColor`, mapped to `var(--primary)` in `LogoMark.vue`, so it follows the palette.
- The static app and tray icons use a fixed neutral version with a neutral or mid-grey accent.
- Regenerate the icons as before.
