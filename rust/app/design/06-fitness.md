# 06 · Apple Fitness palette + density pass (overrides conflicting parts of 00–04)

Owner feedback (2026-12-14): "信息密度不够高" and "默认配色不行，默认应该使用苹果运动那种相关的配色".
These rules override 00-BASE / 01-system wherever they conflict. Everything not mentioned stays as is.

## 1. Palette — Apple Fitness (Activity rings)

Three ring colours are the brand. Each carries a fixed meaning across the whole app:

| Token | Meaning in Tai | Ring / fill (both themes) | Gradient end | Text on light | Text on dark |
|---|---|---|---|---|---|
| `--move` | Screen time / total usage (the primary brand colour) | `#FA114F` | `#FF4F8B` | `#D70F45` | `#FF375F` |
| `--exercise` | Focus / deep work / active-good | `#92E82A` | `#C2FF3D` | `#3E8E0B` | `#A6FF3B` |
| `--stand` | Web / browsing / active hours | `#1EEAEF` | `#00C3FF` | `#007E9E` | `#5CF2F5` |

Supporting Apple system colours (charts and accents; light / dark):
- yellow `#FFCC00` / `#FFD60A` for awards, records and peaks
- orange `#FF9500` / `#FF9F0A`
- blue `#007AFF` / `#0A84FF`
- purple `#AF52DE` / `#BF5AF2`
- teal `#30B0C7` / `#40C8E0`
- gray `#8E8E93` / `#98989D`

### Primary
- `--primary-base` is move pink. On light: `#FA114F`, with `--primary-text: #D70F45`. On dark: `#FF375F`.
- The legacy ThemeColor values (`#2b20d9`, `#5b4bff`, case-insensitive) still mean "unset", so the default is Fitness.
- A custom ThemeColor still overrides primary only. The ring colours stay fixed.

### Categorical chart palette (8, in order)
move `#FA114F`, exercise `#92E82A`→ for light-theme bars use `#6BCB1F`, stand `#1EEAEF`→ light `#14C8D4`, yellow, purple, orange, blue, gray.
- Category colours stored in the DB still win.
- They still pass through the contrast normaliser in lib/charts.ts.

### Heat ramp
A 5-step ramp in move pink.
- Light: `#F2F2F7, #FFD3DF, #FF8FB0, #FA114F, #B00C38`
- Dark: `#1C1C1E, #4A0F22, #8C1238, #E0124C, #FF5C86`
- An alternative exercise-green ramp is available via `--heat-alt-*` for focus charts.

### Neutrals (Apple)
- Light:
  - bg `#F2F2F7`; card `#FFFFFF`
  - muted `#F2F2F7`; border `#E5E5EA`; border-soft `#EFEFF4`
  - fg `#1C1C1E`; muted-fg `#6E6E73`; subtle `#8E8E93`
  - grid `#EDEDF2`
- Dark (the iconic Fitness look):
  - bg `#000000`; card `#1C1C1E`; popover `#2C2C2E`
  - muted `#2C2C2E`; border `#2C2C2E`; border-soft `#242426`
  - fg `#FFFFFF`; muted-fg `#98989D`; subtle `#6C6C70`
  - grid `#2A2A2C`; pill-bg `#3A3A3C`
- Dark cards have no border. Separation comes from `#000` vs `#1C1C1E` only.

### Semantic colours
- success = exercise text colour
- destructive = `#FF3B30` / `#FF453A`
- warning = orange
- The old coral maps to move.

### KPI numerals
- Numerals are coloured by meaning:
  - screen time → move text
  - focus → exercise text
  - web and active hours → stand text
- Font: `"Segoe UI Variable Display"` weight 650–700 with tabular numbers, the closest thing to SF Pro Rounded on Windows.
- Units (h, m, 个) are 0.6em and muted, the way Apple sets them.

## 2. Signature component: ActivityRings (components/charts/ActivityRings.vue)

Props:
```ts
{
  rings: { key: 'move'|'exercise'|'stand'; value: number; goal: number; label: string; display: string }[]; // outer→inner
  size?: number;        // px, default 132
  thickness?: number;   // px, default size*0.11
  gap?: number;         // default 2
  animate?: boolean;    // default true: sweep from 0 on mount and on value change (dur ~700ms, ease-out)
  showLegend?: boolean; // default false: right-side legend rows "label  display / goal  pct%"
}
```
- Rendered in pure SVG; do not use ECharts here.
- Each ring has:
  - a track at 18% opacity of its colour (dark) or 14% (light)
  - a stroke with a conic-like gradient (two-stop linear gradient along the arc is acceptable) and round caps
  - an arrow glyph at the start, as on the Apple Watch
- Above 100%, draw additional laps over the first. The overlap end gets a soft shadow cap so the lap reads as one continuous ring.
- Clicking a ring emits `select(key)`.

`RingWeek.vue`: seven mini rings (size 26–30) labelled 一..日. Props:
```ts
{
  days: { date: string; rings: Ring[] }[];
  selected?: string;
}
```
It emits `select(date)`.

Ring semantics on Overview (front-end computable from the existing API):
- **Move (屏幕时间):** today's total divided by the goal. The goal is the median daily total over the last 28 active days, rounded to 15 minutes.
- **Exercise (专注):** focus minutes today divided by 120 minutes. Focus is the sum of focusBlocks, meaning runs of 20 minutes or more per hour.
- **Stand (活跃小时):** the number of hours with at least 5 minutes of use, divided by 12.
- The goals are shown in the legend.
- Weekly and monthly ranges use the same metrics, summed or averaged per day.

## 3. Density (owner: "信息密度不够高")

### Tokens
| Token | New value |
|---|---|
| `--fs-xs` | 10.5px |
| `--fs-sm` | 11px |
| `--fs-base` | 12px |
| `--fs-md` | 12.5px |
| `--fs-lg` | 14px |
| `--fs-xl` | 18px |
| `--fs-2xl` | 22px |
| `--h-sm` | 20px |
| `--h-md` | 24px |
| `--h-lg` | 28px |
| `--grid-gap` | 8px |
| `--card-p` | 10px 12px |
| `--page-max` | 1920px |
| `--page-px` | 16px |
| `--subheader-h` | 34px |
| `--radius-lg` (cards) | 10px |
| `--radius-xl` | 12px |

### Rules (every page agent obeys)
1. **No card carries a single sentence.**
   - Insights become a compact list: 2–3 columns, 26–28px rows, made of icon, text and value.
   - Alternatively, use inline chips in the page header.
2. **Every card shows at least two layers of data.**
   - Examples: value + Δ + sparkline, or a bar + percentage + rank.
   - Big empty plot areas are not allowed. Size each chart to its data. When a period has 1–2 data points, switch to a compact form (bars, not an empty 7-day axis), or fill the space with comparison data such as the previous period as a ghost series.
3. **Ranked lists:**
   - Row height is 24px with 16px icons.
   - Show the rank as plain digits; never truncate it ("1…" is a bug).
   - Each row has an inline meter, Δ% and a 7-day sparkline.
   - Long lists go in two side-by-side columns on wide screens, or are capped with "显示全部 N 个".
   - Lists over 200 rows must be virtualised or paginated (50 per page).
4. **KPI strip:**
   - 6–8 KPIs in one row, each 48–56px tall: label, numeral, Δ, sparkline.
   - KPI hero cards must not be taller than 120px, except the ActivityRings hero.
5. **Use the width.**
   - Pages span up to 1920px.
   - At ≥1600px, layouts use a 3–4 column arrangement, not 2.
   - Side panels (sites, focus) sit beside the main content rather than below it.
6. **Fill the space with insight.** Adopt from 05-inspiration.md (data already exists):
   - the 24h rhythm band, vs-normal diverging bars, the first/last activity barcode, app quadrant scatter, milestone cards, and per-category Top-3 small multiples
   - a one-sentence page summary in the header, e.g. "今天 6h39m，比平常多 1h12m，主要在社交"
   - neutral Δ colouring, ≤8 series with "其他", and quantile heat
7. **Year and month views:**
   - Tables are capped or paginated.
   - Treemaps are limited to the top 30 plus "其他".
   - Long tails are folded into "其他 N 个".

## 4. Overview layout (dense, Fitness-led)

At ≥1440px, rows run top to bottom:

- **R1, height ~150, 12 columns:**
  - ActivityRings hero with legend (span 4): rings plus three legend rows with goal and percentage, and a one-line summary.
  - KPI grid of 8 KPIs in 2 rows × 4 (span 8): 屏幕时间, 日均对比, 应用数, 专注, 活跃小时, 首次/最后活跃, 深夜, 网页.
- **R2, height ~84:** RingWeek (last 7 days, clickable) on the left. On the right is the 24h rhythm band: a category colour band with the hour scale, where clicking an hour opens the existing HourPopover.
- **R3:**
  - Top apps table, 12–16 rows in 2 columns, each with sparkline and Δ (span 6).
  - Category stacked timeline (span 3).
  - Web snapshot: donut plus top sites (span 3).
- **R4:**
  - Insights as a compact list of 6–9 items in 3 columns (span 6).
  - Focus sessions strip (span 3).
  - vs-normal diverging bars by category (span 3).

The week view (`?r=week`) must load week data. It currently looks identical to today, which is a bug.

## 5. Each page gets its own layout archetype (the owner's top complaint: "太千篇一律了，每个布局都是一样的风格布局")

Today every page is the same grid of bordered cards: KPI strip, then chart cards, then a table. That is banned. Each page below has its own visual language, structure and signature element. Two pages must not share a skeleton. The tokens and palette stay shared.

| Page | Archetype | Structure | Signature |
|---|---|---|---|
| 概览 `#/` | **Fitness Summary**, Apple Fitness app style | Below the rings there are no card borders. Large section titles (15px, 700) sit over borderless panels. In dark mode the canvas is black with `#1C1C1E` tiles. | The ActivityRings hero with RingWeek, and the 24h rhythm band. The trend section uses "tiles", Apple Fitness Trends style: an arrow chip with a metric. |
| 应用 `#/apps` | **Workbench / spreadsheet** | Full-height split. The left ~68% is a dense virtualised table (24px rows, sticky header, inline meter, sparkline, Δ, category chip) with a compact filter/toolbar row above it. The right ~32% is a sticky **Inspector** showing the selected app: rings for that app, hour profile, a 30-day mini calendar, rank and streak. A thin full-width band on top is a horizontal stacked "share bar" (top 12 + 其他) that doubles as a filter. | Inspector pane and share-bar filter. No chart cards grid. |
| 应用详情 `#/app/:id` | **Profile / magazine** | A wide hero banner tinted with the app icon's dominant colour or category colour: 48px icon, name, path and big numerals. Then a 2-column layout: a sticky left "fact sheet" (milestones, first seen, total, streak, rank), and on the right a vertical story of sections such as "这个月", "一天中的哪个时候", "全年" with year calendar and hour profile. | Story timeline with section anchors. |
| 网站 `#/web` | **Flow / browsing stream** | Edge-to-edge stream: a full-width day/week **stream graph or swimlane** of domains over time, with stand-cyan accents. Below it, two side-by-side panels: a **packed-bubble cloud** of domains (size = time, favicon in the bubble), and a **history feed** that looks like browser history (time · favicon · title · duration, grouped by hour, virtualised). Coverage gauge and KPIs are inline chips in the header. | Stream graph, bubble cloud and history feed. |
| 网站详情 `#/site/:id` | **Report** | Single column, max-width ~1100px, centred, like a printed report. Header block, then numbered sections with a 7×24 heat, page/path table, calendar, before/after. | Reading-oriented report. |
| 分类 `#/categories` | **Board / mosaic** | App and web categories shown as a **mosaic of tiles** whose size follows the time share. Each tile has the category colour as a gradient wash, its emoji icon, a mini ring (share of total) and top 3 app icons. A Segmented control switches between app and web. Clicking a tile opens the members page. The "未分类" bucket is a striped tile with a "去归类" CTA. | Treemap-like tile mosaic, not a list. |
| 分类成员 | **Kanban-ish split** | Left: the category's members as a dense list. Right: candidate apps to add, with search. Drag or click to move. Virtualised. | Two-pane transfer. |
| 设置 `#/settings` | **Apple Settings** | A left sticky anchor index, then inset grouped lists: rounded 10px groups with 36px rows, an icon in a coloured rounded square, label, control on the right, and section footers in muted text. | iOS/macOS Settings look. |

General:
- Section headers differ per archetype:
  - Fitness: big bold titles, no description.
  - Workbench: toolbar.
  - Profile: anchored sections.
  - Report: numbered headings.
- Not every block needs a Card border. The Fitness and Web pages are mostly borderless on the canvas.
- Animated, purposeful transitions:
  - rings sweep
  - the inspector cross-fades on selection
  - mosaic tiles scale slightly on hover

## 6. Chart component APIs (generated)

Import with `import { ActivityRings, RingWeek, RhythmBand, StreamGraph, BubbleCloud, QuadrantScatter, ActivityBarcode, ShareBar, MetricTrend } from "../components/charts";`. Types and helpers come from the same barrel or from `lib/charts`. All of these components support light and dark themes and include an empty state. SVG/HTML components show the shared chart tooltip (`showTip`/`hideTip`). Animations respect `prefers-reduced-motion`.

### lib/charts.ts additions
```ts
type RingKey = "move" | "exercise" | "stand";
interface RingColors { color; end; text; bar; track; soft: string }      // tokens().rings[key] / ringColors(key)
interface Ring { key: RingKey; value: number; goal: number; label: string; display: string; goalDisplay?: string }
tokens(): ChartTokens  // + heatAlt (exercise ramp), heatStand (stand ramp), rings, yellow, orange, blue, purple, teal, gray
heatRamp(name?: "move" | "exercise" | "stand"): string[]                     // 5 colours, [0] = no data
heatPieces(values, ramp?: HeatRampName | string[]): HeatPiece[]            // quantile 5-level visualMap pieces
quantilePieces = heatPieces
quantileLevels(values): (v) => 0|1|2|3|4                                   // for SVG/HTML heat
normalizeColor(c: string): string   // contrast-adjusts legacy DB colours (#000000, #0000A0, …) per theme; cached
colorForCategory / appCats / webCats   // now return normalised colours
interface RankItem { id: number | string; name: string; value: number; color?: string; icon?: string }
topNWithOther(items, n, otherName = "其他"): (T | OtherItem)[]  // ≤ n + 1; OtherItem = { id: -1, other: true, count, color: --chart-other }
isOther(item): item is OtherItem
iconSrc(fileOrUrl?): string           // DB icon file → taiicon URL; URLs pass through
interface RhythmHour { hour: number; seconds: number; segments?: RhythmSegment[] }
interface RhythmSegment { id: number | string; name: string; color: string; seconds: number }
rhythmFromBuckets(hourBuckets: CategoryBucket[], cats: CatMeta[]): RhythmHour[]   // 24 zero-filled
interface StreamSeries { name: string; color?: string; values: number[] }
interface QuadPoint { id: number | string; name: string; x: number; y: number; color?: string; icon?: string; sub?: string }
interface BarcodeDay { date: string; first: number | null; last: number | null; hours: number[] }
showTip(ev, html) / hideTip()         // shared DOM tooltip for non-ECharts charts (html from tip()/tipRow())
lateBand()   // now purple (night), not coral; nightColor() = purple
isDark()
```
Existing components were recoloured:
- Coral now equals move, so late-night bands and caps use purple.
- DivergingBars: risers are move pink, fallers are neutral gray.
- CoverageGauge: stand / orange / move.
- DayRhythm: stand pills.
- SessionStrip: exercise fallback.

### ActivityRings
```ts
props: { rings: Ring[] /* outer→inner */; size?: number = 132; thickness?: number = size*0.11; gap?: number = 2;
         animate?: boolean = true; showLegend?: boolean = false; tooltip?: boolean = true }
emits: select(key: RingKey)        slot: #center (shown when the hole is ≥ 28px)
```
- The track is the ring colour at 14% (light) or 18% (dark).
- The arc runs as a gradient from the ring colour to its end colour, with round caps and an arrow glyph at the leading cap.
- Laps above 100% are drawn over the first lap (up to 4×) with a shadowed cap.
- The sweep runs for 700ms.
- The legend shows `label`, then `display/goalDisplay` coloured with `--{key}-text`, then `pct%`.

### RingWeek
```ts
props: { days: { date: string; rings: Ring[] }[]; selected?: string; size?: number = 28; animate?: boolean = true }
emits: select(date: string)
```
- Labels are 一..日, taken from each date.
- Today's label is shown in move text. The selected day gets a filled pill.
- Future dates are disabled.

### RhythmBand
```ts
props: { hours: RhythmHour[]; mode?: "dominant" | "stacked" = "dominant"; color?: string /* move */; height?: number = 22;
         ticks?: boolean = true; now?: boolean | number = false; selected?: number | null; nightBand?: boolean = true }
emits: select(hour: number), hover(hour: number | null)
```
- Dominant mode: each cell is coloured by its largest segment, with opacity scaled by seconds/3600.
- Stacked mode: each cell shows a vertical split of its segments.
- The tooltip lists the categories for the hour.
- Use it on Overview R2 with `rhythmFromBuckets(hourBuckets, appCats())`, then open the HourPopover on `select`.

### StreamGraph (ECharts)
```ts
props: { series: StreamSeries[]; labels: string[]; titles?: string[]; top?: number = 7; stream?: boolean = true;
         height?: number = 180; selected?: string | null; nowIndex?: number = -1; format?: (v) => string; emptyText?: string }
emits: select(name: string), pick(index: number), hover(name: string | null)
```
- Keeps the top-N series by total and folds the rest into 「其他」.
- `stream=true` draws a centred silhouette baseline. `false` draws a plain stacked area with a duration axis.

### BubbleCloud
```ts
props: { items: RankItem[]; max?: number = 40; height?: number = 260; selected?: id | null; format?: (v) => string; emptyText?: string }
emits: select(id: number | string /* 其他 = -1 */), hover(id | null)
```
- Packing is deterministic, and bubble area is proportional to value.
- Each bubble shows an icon when its radius is ≥ 9px (falling back to a letter), a label at ≥ 26px, and a value at ≥ 34px.
- The default colour is stand cyan.

### QuadrantScatter
```ts
props: { points: QuadPoint[]; height?: number = 240; xLabel?: string = "总时长"; yLabel?: string = "活跃天数";
         yFormat?: (v) => string; xFormat?: (v) => string; quadrants?: [右上, 左上, 左下, 右下] = ["主力","常驻小用","偶用","集中爆发"];
         iconTop?: number = 8; selected?: id | null; emptyText?: string }
emits: select(id), hover(id | null)
```
- The x axis is log-scaled.
- Dashed median cross-lines split the plot, and each quadrant gets a tinted wash.
- The `iconTop` largest points render their icon instead of a dot.

### ActivityBarcode
```ts
props: { days: BarcodeDay[]; orientation?: "rows" | "columns" = "rows"; rowSize?: number /* 6 rows, 10 columns */;
         length?: number = 120 /* columns: time-axis px */; color?: string /* stand */; lineColor?: string;
         labels?: boolean = true; average?: boolean = true; selected?: string | null }
emits: select(date: string)
```
- Each day draws a thin line from first to last activity, one block per active hour, and dots at both ends.
- The 0–5h night band is tinted purple.
- Dashed lines mark the average first and last activity times.

### ShareBar
```ts
props: { items: RankItem[]; top?: number = 12; height?: number = 22; selected?: id | null; showLegend?: boolean = false;
         format?: (v) => string; emptyText?: string }
emits: select(id | null /* re-click selected → null; 其他 = -1 */), hover(id | null)
```
- A 100% stacked bar with a 1.5px gap between segments.
- Inside a segment, the icon shows at ≥ 26px, the % at ≥ 38px, and the name at ≥ 72px.
- Segments too narrow for a name are listed in the legend row.

### MetricTrend (content for an Apple Fitness "Trends" tile, without its own card)
```ts
props: { label: string; current: number; baseline: number; display?: string; baselineDisplay?: string;
         metric?: RingKey | cssColor = "move"; values?: number[]; flatPct?: number = 3; compact?: boolean = false;
         caption?: string = "近 90 天" }
emits: select()
```
Arrow chip:
- Up: solid metric colour with a dark arrow.
- Down: metric colour at 22% with the arrow in metric text colour.
- Flat (|Δ| below `flatPct`): gray dash.

The 30-day line uses a dashed baseline rule. Compact mode is one row: chip · label · value · Δ.
