# 02 — Charts: theme, helpers, signature chart catalogue

Owner: **charts** (00-BASE). The charts owner edits only `components/Chart.vue`, `lib/charts.ts` and
`components/charts/**`. This doc gives the exact APIs that page agents code against. Tokens come from
01-system (`--chart-1..8`, `--chart-grid`, `--chart-axis`, `--chart-other`, `--chart-uncategorized`, `--heat-0..4`,
`--primary`, `--coral`, `--popover`, `--border`, `--shadow-pop`, `--font`). The data types come from `lib/api.ts` and
`lib/insights.ts` (both read-only). Charts use only the data listed in 00-BASE. Nothing in this doc assumes a field
that does not exist. For example, `DayRhythm` has no per-day peak hour, so DayRhythm shows no peak dot.

ECharts is `echarts@6.1.0`, imported tree-shaken from `echarts/core`. Adding npm dependencies is not allowed.

---------------------------------------------------------------------------------------------------------------

## 0. Files

```
components/Chart.vue                 generic ECharts wrapper (all ECharts charts render through it)
lib/charts.ts                        tokens, theme, palette, formatters, tooltip HTML, data shapers, legacy builders
components/charts/index.ts           barrel (components + re-exported types)
components/charts/Sparkline.vue      SVG, no ECharts
components/charts/MiniBars.vue       HTML/CSS, no ECharts
components/charts/DivergingBars.vue  HTML/CSS, no ECharts
components/charts/ClockRing.vue      polar bar
components/charts/Punchcard.vue      scatter on category×category grid
components/charts/YearCalendar.vue   calendar heatmap
components/charts/StackedTimeline.vue stacked bar + HTML legend
components/charts/DayRhythm.vue      custom series (range bars)
components/charts/FlowSankey.vue     sankey
components/charts/UsageTreemap.vue   treemap
components/charts/Sunburst.vue       sunburst
components/charts/Histogram.vue      bar (touching, ramp-coloured)
components/charts/HourProfile.vue    polar line (closed loop) + scatter peak
components/charts/CoverageGauge.vue  gauge (progress arc)
components/charts/Donut.vue          pie (ring) + HTML centre
components/charts/SessionStrip.vue   custom series (24h strips)
```

Barrel `components/charts/index.ts`:
```ts
export { default as Sparkline } from "./Sparkline.vue";
export { default as MiniBars } from "./MiniBars.vue";
export { default as DivergingBars } from "./DivergingBars.vue";
export { default as ClockRing } from "./ClockRing.vue";
export { default as Punchcard } from "./Punchcard.vue";
export { default as YearCalendar } from "./YearCalendar.vue";
export { default as StackedTimeline } from "./StackedTimeline.vue";
export { default as DayRhythm } from "./DayRhythm.vue";
export { default as FlowSankey } from "./FlowSankey.vue";
export { default as UsageTreemap } from "./UsageTreemap.vue";
export { default as Sunburst } from "./Sunburst.vue";
export { default as Histogram } from "./Histogram.vue";
export { default as HourProfile } from "./HourProfile.vue";
export { default as CoverageGauge } from "./CoverageGauge.vue";
export { default as Donut } from "./Donut.vue";
export { default as SessionStrip } from "./SessionStrip.vue";
export type { CatMeta, HierGroup, HierLeaf, DonutItem, DivergingRow, ChartEvent } from "../../lib/charts";
```
Pages import with `import { ClockRing, Sparkline } from "../components/charts";` and
`import Chart from "../components/Chart.vue";`.

**Build protocol for the charts owner.** Write everything first. Then type-check through the lock and filter the
output with `grep -E "src/components/Chart.vue|src/lib/charts.ts|src/components/charts/"`. When your files are clean,
`touch D:/abc/C++/Tai/rust/app/.ready/charts`. The legacy exports in §2.9 must keep compiling, because old pages still
import them until the page agents replace them.

---------------------------------------------------------------------------------------------------------------

## 1. `components/Chart.vue` — the generic wrapper

### 1.1 Registration (module scope, once)
```ts
import * as echarts from "echarts/core";
import { BarChart, LineChart, PieChart, ScatterChart, HeatmapChart, RadarChart, TreemapChart, SunburstChart,
  SankeyChart, GaugeChart, CustomChart } from "echarts/charts";
import { GridComponent, PolarComponent, RadarComponent, CalendarComponent, SingleAxisComponent,
  VisualMapComponent, DataZoomInsideComponent, MarkLineComponent, MarkAreaComponent, GraphicComponent,
  TooltipComponent, LegendComponent, TitleComponent, DatasetComponent, AriaComponent } from "echarts/components";
import { LabelLayout } from "echarts/features";
import { CanvasRenderer } from "echarts/renderers";
echarts.use([BarChart, LineChart, PieChart, ScatterChart, HeatmapChart, RadarChart, TreemapChart, SunburstChart,
  SankeyChart, GaugeChart, CustomChart, GridComponent, PolarComponent, RadarComponent, CalendarComponent,
  SingleAxisComponent, VisualMapComponent, DataZoomInsideComponent, MarkLineComponent, MarkAreaComponent,
  GraphicComponent, TooltipComponent, LegendComponent, TitleComponent, DatasetComponent, AriaComponent,
  LabelLayout, CanvasRenderer]);
```
ECharts 6 layout rules. **Never use `grid.containLabel`.** It is deprecated, and without `LegacyGridContainLabel` it
only logs a warning. The v6 default (`outerBoundsMode:'auto'`, outerBounds = canvas) already keeps axis labels inside
the canvas, so a grid of `{left:4,right:4,top:10,bottom:2}` is enough. A heatmap **must** have a `visualMap` that
targets it, otherwise it throws in dev.

### 1.2 Props / emits / expose
```ts
import type { EChartsCoreOption, ECharts } from "echarts/core";
import type { ChartEvent } from "../lib/charts";

const props = withDefaults(defineProps<{
  option: EChartsCoreOption;      // pass a computed(); the wrapper watches the reference, NOT deep
  height?: number | string;       // px number or CSS string; default 200
  autoresize?: boolean;           // default true (ResizeObserver)
  empty?: boolean;                // default false → shows the empty line instead of the canvas
  emptyText?: string;             // default "这段时间没有记录"
  axisClick?: boolean;            // default false → also emit `axisclick` for clicks anywhere inside grid 0
}>(), { height: 200, autoresize: true, empty: false, emptyText: "这段时间没有记录", axisClick: false });

const emit = defineEmits<{
  click: [e: ChartEvent];
  contextmenu: [e: ChartEvent];        // native menu is prevented
  hover: [e: ChartEvent | null];       // mouseover item / null on mouseout + globalout
  axisclick: [index: number];          // category index under the pointer (grid 0, x axis), only when axisClick
}>();
defineExpose({ instance: () => chart as ECharts | undefined });   // for components/charts/* only, pages must not use it
```
`ChartEvent` is defined in lib/charts.ts:
```ts
export interface ChartEvent {
  componentType: string;          // "series" | "xAxis" | "yAxis" | ...
  seriesType?: string;
  seriesIndex: number;            // -1 when not a series
  seriesId?: string;
  dataIndex: number;              // -1 when not applicable
  name: string;
  data: unknown;                  // raw data item (custom fields such as `tid` survive)
  value: unknown;
  event?: MouseEvent;             // params.event?.event
}
```

### 1.3 Template + CSS
```vue
<template>
  <div class="chart" :style="{ height: typeof height === 'number' ? height + 'px' : height }">
    <div v-show="!empty" ref="el" class="chart-canvas" />
    <div v-if="empty" class="chart-empty">{{ emptyText }}</div>
  </div>
</template>
<style scoped>
.chart { position: relative; width: 100%; min-width: 0; }
.chart-canvas { position: absolute; inset: 0; }
.chart-empty { height: 100%; display: flex; align-items: center; justify-content: center;
  font-size: 12px; color: var(--muted-foreground); }
</style>
```

### 1.4 Lifecycle
- **Lazy init.** In `onMounted`, and again in every ResizeObserver callback, init only once `el.clientWidth > 0 &&
  el.clientHeight > 0`. This avoids the ECharts "can't get DOM width" warning in hidden tabs. Init call:
  `chart = echarts.init(el, chartTheme(), { renderer: "canvas", locale: "ZH" })`. Then bind events (§1.5), then
  `apply()`.
- **Resize.** When `autoresize`, a `ResizeObserver` on the root runs `chart.resize()` coalesced with
  `requestAnimationFrame`. Skip the resize when the width or height is 0.
- **Theme change.** `watch(themeTick, () => { chart?.setTheme(chartTheme()); apply(true); })`. `themeTick` comes
  from lib/charts.ts and is bumped after `state.dark` / the accent change and the DOM class flip (§2.1).
  `setTheme` exists on v6 instances. Option builders also read `tokens()`, which depends on `themeTick`, so a page
  `computed` option re-evaluates by itself and the option watcher runs as well.
- **Option change.** `watch(() => props.option, () => apply())`. This is not deep, because pages pass computeds.
- `onBeforeUnmount`: disconnect the observer and call `chart.dispose()`.

```ts
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
let lastSig = "";
function signature(o: any): string {
  const s = ([] as any[]).concat(o.series ?? []);
  return Object.keys(o).sort().join(",") + "|" +
    s.map((x) => `${x.type}:${x.id ?? x.name ?? ""}:${x.coordinateSystem ?? ""}:${x.stack ?? ""}:${!!x.markLine}${!!x.markArea}`).join(";");
}
function apply(force = false) {
  if (!chart || props.empty) return;
  const o = { aria: { enabled: true, decal: { show: false } }, animation: !reduced, ...(props.option as object) };
  const sig = signature(o);
  // same structure → merge (bars/lines animate to new values on tick refresh); otherwise replace everything
  chart.setOption(o, { notMerge: force || sig !== lastSig, lazyUpdate: true });
  lastSig = sig;
}
```
When `empty` flips from true to false, call `nextTick(() => { chart ? (chart.resize(), apply(true)) : tryInit(); })`.

### 1.5 Events
```ts
const toEvt = (p: any): ChartEvent => ({ componentType: p.componentType, seriesType: p.seriesType,
  seriesIndex: p.seriesIndex ?? -1, seriesId: p.seriesId, dataIndex: p.dataIndex ?? -1, name: p.name ?? "",
  data: p.data, value: p.value, event: p.event?.event });
chart.on("click", (p) => emit("click", toEvt(p)));
chart.on("contextmenu", (p: any) => { p.event?.event?.preventDefault(); emit("contextmenu", toEvt(p)); });
chart.on("mouseover", (p) => emit("hover", toEvt(p)));
chart.on("mouseout", () => emit("hover", null));
chart.on("globalout", () => emit("hover", null));
if (props.axisClick) chart.getZr().on("click", (e) => {
  const pt = [e.offsetX, e.offsetY];
  if (!chart!.containPixel({ gridIndex: 0 }, pt)) return;
  const [x] = chart!.convertFromPixel({ gridIndex: 0 }, pt) as number[];
  if (Number.isFinite(x)) emit("axisclick", Math.round(x));
});
```
Also prevent the native context menu on the root element (`@contextmenu.prevent`). Otherwise right-clicking empty
canvas shows the WebView menu.

### 1.6 Theme defaults (built by `chartTheme()` in lib/charts.ts from resolved tokens at call time)
| key | value |
|---|---|
| `color` | `palette()` (8 resolved colours) |
| `backgroundColor` | `"transparent"` |
| `textStyle` | `{ fontFamily: t.font, fontSize: 11, color: t.muted }` |
| animation | `animationDuration: 400, animationDurationUpdate: 400, animationEasing: "cubicOut", animationEasingUpdate: "cubicOut"` |
| `grid` | `{ left: 4, right: 4, top: 10, bottom: 2 }` |
| `categoryAxis` | `axisLine {show:true, lineStyle {color: t.border}}`, `axisTick {show:false}`, `axisLabel {color: t.subtle, fontSize: 11, margin: 6, hideOverlap: true}`, `splitLine {show:false}` |
| `valueAxis` / `timeAxis` / `logAxis` | `axisLine {show:false}`, `axisTick {show:false}`, `axisLabel {color: t.subtle, fontSize: 11, margin: 6}`, `splitLine {show:true, lineStyle {color: t.grid, type: [3,3], width: 1}}`, `splitNumber: 3` |
| `tooltip` | `{ backgroundColor: t.popover, borderColor: t.border, borderWidth: 1, padding: [6, 8], textStyle: { color: t.popoverFg, fontSize: 12, fontFamily: t.font }, extraCssText: \`border-radius:6px;box-shadow:${t.shadowPop};line-height:1.45;z-index:80;\`, appendTo: "body", transitionDuration: 0.12, hideDelay: 60, axisPointer: { lineStyle: { color: t.border, width: 1 }, shadowStyle: { color: alpha(t.fg, 0.05) } } }` |
| `legend` | `{ icon: "roundRect", itemWidth: 8, itemHeight: 8, itemGap: 12, textStyle: { color: t.muted, fontSize: 11 } }` (signature charts use HTML legends instead) |
| `line` | `{ symbol: "circle", symbolSize: 4, showSymbol: false, lineStyle: { width: 1.5 }, emphasis: { lineStyle: { width: 1.5 } } }` |
| `bar` | `{ barMaxWidth: 22, itemStyle: { borderRadius: [3, 3, 0, 0] } }` |
| `pie` | `{ itemStyle: { borderColor: t.card, borderWidth: 1 } }` |
| `calendar` | `{ splitLine: { show: false }, itemStyle: { color: "transparent", borderColor: t.card, borderWidth: 2 }, dayLabel: { color: t.subtle, fontSize: 10 }, monthLabel: { color: t.subtle, fontSize: 10 }, yearLabel: { show: false } }` |
| `radar` | `{ axisName: { color: t.subtle, fontSize: 10 }, splitLine: { lineStyle: { color: t.grid } }, splitArea: { show: false }, axisLine: { lineStyle: { color: t.grid } } }` |
| `visualMap` | `{ show: false }` |

Axis themes apply to polar angle and radius axes too, because ECharts merges the theme by axis type.

Tooltip HTML is appended to `<body>`, so the inline HTML from the §2.5 helpers can use `var(--…)` directly. Only
values passed into ECharts options must be resolved colours.

---------------------------------------------------------------------------------------------------------------

## 2. `lib/charts.ts`

### 2.1 Tokens and theme reactivity
```ts
import { nextTick, ref, watch } from "vue";
import { state } from "./store";

export const themeTick = ref(0);
let cache: ChartTokens | null = null;
watch(() => [state.dark, state.config?.General.Theme, state.config?.General.ThemeColor],
  () => nextTick(() => { cache = null; themeTick.value++; }));
// store.applyTheme runs in its own watcher registered earlier (store module evaluates first) and toggles
// html.dark/.custom-accent synchronously; nextTick guarantees the classes are in place before we re-read.

export interface ChartTokens {
  fg: string; muted: string; subtle: string; border: string; grid: string; axis: string;
  card: string; popover: string; popoverFg: string;
  primary: string; primarySoft: string; coral: string; coralSoft: string;
  palette: string[];      // --chart-1..8
  heat: string[];         // --heat-0..4
  other: string;          // --chart-other
  uncategorized: string;  // --chart-uncategorized
  font: string; mono: string; shadowPop: string;   // raw CSS strings (not colours)
}
export function tokens(): ChartTokens { void themeTick.value; return (cache ??= readTokens()); }
export const palette = () => tokens().palette;
export const heatRamp = () => tokens().heat;          // 5 colours, index 0 = empty
```
**Colour resolution.** `getPropertyValue` returns unresolved `color-mix(...)` text. `getComputedStyle().color` can
return `oklab(...)`/`color(srgb ...)`, and zrender cannot parse those (emphasis lift and opacity would break). So
normalise everything to `rgb()/rgba()` through a 1×1 canvas:
```ts
let probe: HTMLSpanElement | null = null; let ctx: CanvasRenderingContext2D | null = null;
export function resolveColor(expr: string): string {
  if (!probe) { probe = document.createElement("span"); probe.style.display = "none"; document.body.appendChild(probe); }
  probe.style.color = ""; probe.style.color = expr;
  const css = getComputedStyle(probe).color;
  ctx ??= Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  if (!ctx) return css;
  ctx.clearRect(0, 0, 1, 1); ctx.fillStyle = "#000"; ctx.fillStyle = css; ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return a >= 255 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${+(a / 255).toFixed(3)})`;
}
function readTokens(): ChartTokens {
  const v = (n: string) => resolveColor(`var(--${n})`);
  const raw = (n: string) => getComputedStyle(document.documentElement).getPropertyValue(`--${n}`).trim();
  return { fg: v("foreground"), muted: v("muted-foreground"), subtle: v("subtle-foreground"), border: v("border"),
    grid: v("chart-grid"), axis: v("chart-axis"), card: v("card"), popover: v("popover"), popoverFg: v("popover-foreground"),
    primary: v("primary"), primarySoft: v("primary-soft"), coral: v("coral"), coralSoft: v("coral-soft"),
    palette: [1, 2, 3, 4, 5, 6, 7, 8].map((i) => v(`chart-${i}`)), heat: [0, 1, 2, 3, 4].map((i) => v(`heat-${i}`)),
    other: v("chart-other"), uncategorized: v("chart-uncategorized"),
    font: raw("font") || "Segoe UI, Microsoft YaHei UI, sans-serif", mono: raw("font-mono") || "Consolas, monospace",
    shadowPop: raw("shadow-pop") || "0 10px 32px -8px rgba(0,0,0,.22)" };
}
export function chartTheme(): object { /* §1.6 table, built from tokens() */ }
```
Colour utilities:
```ts
export function parseRgb(c: string): [number, number, number, number]  // accepts #rgb/#rrggbb/#rrggbbaa/rgb()/rgba(); otherwise resolveColor first
export function mixColor(a: string, b: string, t: number): string        // t=1 → a, t=0 → b; returns rgb()
export function alpha(c: string, a: number): string                      // rgba() with alpha a
```

### 2.2 Categories
```ts
export interface CatMeta { id: number; name: string; color: string }   // (existing type, keep)
const HEX = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;
/** DB colour wins; invalid/empty → palette by position; id 0 → uncategorized token. */
export function colorForCategory(id: number, cats: CatMeta[]): string {
  if (id === 0) return tokens().uncategorized;
  const i = cats.findIndex((c) => c.id === id);
  if (i >= 0 && HEX.test(cats[i].color)) return cats[i].color;
  return palette()[Math.abs(i >= 0 ? i : id) % 8];
}
/** [...state.categories, 未分类(id 0)] with resolved colours. Reactive (reads state + themeTick). */
export function appCats(): CatMeta[]
/** Same for state.webCategories. */
export function webCats(): CatMeta[]
```
`appCats()` returns `state.categories.map((c, i) => ({ id: c.id, name: c.name, color: HEX.test(c.color) ? c.color :
palette()[i % 8] }))` followed by `{ id: 0, name: "未分类", color: tokens().uncategorized }`.

### 2.3 Formatters
```ts
import { dur } from "./time";
export const WEEKDAYS = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];   // PunchCell.weekday index
export const pad2 = (n: number) => String(n).padStart(2, "0");
export const hourRange = (h: number, end = h + 1) => `${pad2(h)}:00–${pad2(end)}:00`;   // 23 → "23:00–24:00"
export const durShort = (s: number) => dur(s, true);                                     // "2h 3m" / "45m" / "8s"
export const pct = (part: number, total: number) => (total > 0 ? Math.round((part / total) * 100) : 0);
export function dateTitle(ymd: string): string   // "3月14日 周六" (adds "2025年" prefix when not this year)

/** Value-axis settings for a seconds axis. Data stays in SECONDS; the labels pick s/m/h. */
export function durAxis(maxSec: number, ticks = 3): { type: "value"; max: number; interval: number;
  axisLabel: { formatter: (v: number) => string } } {
  const unit = maxSec >= 7200 ? 3600 : maxSec >= 120 ? 60 : 1;
  const sym = unit === 3600 ? "h" : unit === 60 ? "m" : "s";
  const steps = unit === 3600 ? [0.5, 1, 2, 3, 4, 6, 8, 12, 24, 48, 100, 200, 500, 1000] : [1, 2, 5, 10, 15, 20, 30, 40, 60];
  const raw = Math.max(maxSec, unit) / unit / ticks;
  const step = steps.find((s) => s >= raw) ?? Math.ceil(raw);
  const interval = step * unit;
  return { type: "value", interval, max: Math.max(interval, Math.ceil(maxSec / interval) * interval),
    axisLabel: { formatter: (v) => (v === 0 ? "0" : `${+(v / unit).toFixed(1)}${sym}`) } };
}
/** Hour-of-day stacks: a bucket can never exceed one hour → fixed 0–60m scale. */
export const hourAxis = () => ({ type: "value" as const, max: 3600, interval: 1200,
  axisLabel: { formatter: (v: number) => (v ? `${v / 60}m` : "0") } });
export const compactNum = (n: number) => (n >= 10000 ? `${+(n / 10000).toFixed(1)}万` : n >= 1000 ? `${+(n / 1000).toFixed(1)}k` : `${n}`);
```

### 2.4 Heat pieces
```ts
/** Piecewise visualMap pieces: 0 → heat-0; non-zero values split by quartiles → heat-1..4. */
export function heatPieces(values: number[]): { min?: number; max?: number; gt?: number; lte?: number; color: string }[] {
  const h = heatRamp();
  const nz = values.filter((v) => v > 0).sort((a, b) => a - b);
  if (!nz.length) return [{ min: 0, max: 0, color: h[0] }];
  const q = (p: number) => nz[Math.min(nz.length - 1, Math.floor(p * nz.length))];
  const [q1, q2, q3] = [q(0.25), q(0.5), q(0.75)];
  return [{ min: 0, max: 0, color: h[0] }, { gt: 0, lte: q1, color: h[1] }, { gt: q1, lte: q2, color: h[2] },
    { gt: q2, lte: q3, color: h[3] }, { gt: q3, color: h[4] }].filter((p, i, a) => i < 2 || (p.gt ?? 0) > (a[i - 1].gt ?? -1));
}
```

### 2.5 Tooltip HTML helpers
Every string interpolated from data (app names, titles, domains) **must** go through `esc()`.
```ts
export const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
export const tipTitle = (t: string) =>
  `<div style="font-weight:600;margin-bottom:4px;color:var(--popover-foreground)">${esc(t)}</div>`;
export const tipSub = (t: string) => `<div style="font-size:11px;color:var(--muted-foreground);margin-top:2px">${esc(t)}</div>`;
/** One row: [dot] label ............ value (right-aligned, tabular). color null → no dot. */
export function tipRow(color: string | null, label: string, value: string, o: { strong?: boolean; muted?: boolean; valueColor?: string } = {}): string {
  const dot = color ? `<i style="width:8px;height:8px;border-radius:2px;background:${color};flex:none"></i>` : "";
  return `<div style="display:flex;align-items:center;gap:6px;min-width:150px;${o.muted ? "color:var(--muted-foreground);" : ""}">`
    + `${dot}<span style="flex:1;min-width:0;max-width:180px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(label)}</span>`
    + `<span style="margin-left:12px;font-variant-numeric:tabular-nums;${o.strong ? "font-weight:600;" : ""}${o.valueColor ? `color:${o.valueColor};` : ""}">${esc(value)}</span></div>`;
}
export const tipDivider = () => `<div style="height:1px;background:var(--border);margin:4px 0"></div>`;
export const tip = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join("");
```
Row cap: tooltips that list categories show at most 8 rows. Anything beyond that is folded into a muted
`「其他 N 项」` row with the summed value.

### 2.6 Shared data types
```ts
export interface HierLeaf { id: number; name: string; value: number; iconFile?: string }   // id < 0 = aggregate "其他"
export interface HierGroup { id: number; name: string; color: string; children: HierLeaf[] } // group = category (id 0 = 未分类)
export interface DonutItem { id: number; name: string; value: number; color: string }
export interface DivergingRow { id: number; name: string; iconFile: string; current: number; previous: number }
```

### 2.7 Data shapers (pure; pages call them)
```ts
import { displayName, siteName } from "./actions";
/** Top `top` apps grouped by category; the rest folded into one "其他" leaf (id -1 - categoryId) per category.
 *  Groups sorted by total desc, leaves by value desc, empty groups dropped. */
export function hierFromApps(list: AppUsage[], cats: CatMeta[], top = 30): HierGroup[]
export function hierFromSites(list: SiteUsage[], cats: CatMeta[], top = 30): HierGroup[]
/** insights.categoryApps → groups (no "其他"; it is already top-N per category). */
export function hierFromLinks(links: CategoryAppLink[], cats: CatMeta[]): HierGroup[]
export function compareRows(list: AppCompare[]): DivergingRow[]   // name = displayName(app), iconFile = app.iconFile
/** Sum of each CategoryBucket (for KPI sparklines). */
export const bucketTotals = (b: CategoryBucket[]) => b.map((x) => x.values.reduce((s, [, v]) => s + v, 0));
/** Daily CategoryBuckets of one year → 12 month buckets ("yyyy-MM-01 00:00:00"), values summed per category. */
export function toMonthBuckets(daily: CategoryBucket[]): CategoryBucket[]
/** Sum equal chunks so length <= maxPoints (sparkline downsampling). */
export function downsample(values: number[], maxPoints: number): number[]
/** PageVisit[] → 168 zero-filled PunchCells (weekday from logTime, Monday=0) and 24 hourly sums. */
export function punchFromVisits(visits: PageVisit[]): PunchCell[]
export function hoursFromVisits(visits: PageVisit[]): number[]
/** Collapse to at most `max` items (largest first), the rest into {id:-1, name:"其他", color: tokens().other}. */
export function collapseOther(items: DonutItem[], max = 6): DonutItem[]
```

### 2.8 Period bar builder (for AppDetail / SiteDetail "使用时长" and other page-owned bar charts)
```ts
export function periodBarOption(o: {
  buckets: Bucket[]; kind: SeriesKind; period?: Period;
  color?: string;               // resolved colour or "var(--x)"; default tokens().primary
  avg?: boolean;                // dashed average markLine over non-future buckets, label "日均 2h 3m" / "均 32m"
  highlight?: number | null;    // index drawn at full colour, others at alpha .45 (used for "today"/hover)
}): EChartsCoreOption
```
- Grid `{left:4,right:4,top:14,bottom:2}`, xAxis category `bucketLabel(...)` with `interval: kind==="hour" ? 2 : "auto"`.
  For `kind === "hour"` the y axis is `hourAxis()`, otherwise `durAxis(max)`.
- Bar `barMaxWidth: kind==="hour" ? 14 : 22`, `itemStyle.borderRadius: [3,3,0,0]`.
- `showBackground: true` with `backgroundStyle: { color: alpha(t.fg, .035), borderRadius: [3,3,0,0] }`. This gives a
  subtle full-height track on every bar.
- Future buckets (time after now) get `itemStyle.opacity 0`. The average markLine is
  `{ silent: true, symbol: "none", lineStyle: { color: t.axis, type: [4,3], width: 1 }, label: { position: "insideEndTop", color: t.muted, fontSize: 10, formatter } }`.
- Tooltip `trigger: "axis"`, `axisPointer.type: "shadow"`. Content: `tipTitle(tooltipTitle(time, kind))` +
  `tipRow(color, "时长", dur(s))`. When `avg`, add `tipSub("比日均 +23%")`.
- Use with `<Chart :option="opt" :height="200" axis-click @axisclick="drill" />`.

### 2.9 Legacy exports (keep, so old pages compile until replaced)
`bucketLabel`, `tooltipTitle`, `barOption(buckets, kind, period, color)` (re-implemented as
`periodBarOption({buckets, kind, period, color})`), `stackedOption`, `donutOption`, `CatMeta`. Mark them all
`/** @deprecated use charts/* or periodBarOption */`. `barOption` must still accept `"var(--accent)"`: resolve it
with `resolveColor`.

---------------------------------------------------------------------------------------------------------------

## 3. Signature chart catalogue

Common conventions for every component in `components/charts/*`:
- ECharts-based components render `<Chart>` and build their option in a `computed` that reads `tokens()`, so they
  re-theme automatically.
- **Empty state.** Each component takes `emptyText?: string` (default「这段时间没有记录」) and decides emptiness itself
  (all values 0 / no rows). It then renders `<Chart empty>`, or the same `.chart-empty` line for HTML/SVG components,
  at the same height.
- **Loading** is a page concern (`Skeleton` of the same height). Components have no loading prop.
- The selection emit is named **`pick`** with a typed payload. Right-click is **`menu`** `{ id, event: MouseEvent }`.
  Hover is **`hover`** (`id | null`). Pages wire these to router, appMenu, siteMenu and Popover.
- Colours: categories use `colorForCategory` / `appCats()` / `webCats()`. Single-series charts default to
  `tokens().primary`. Coral (`tokens().coral`) is used **only** for late night (00:00–05:00), fallers, and low
  coverage.
- The late-night motif is consistent everywhere: hours 0–4 (lateNightSeconds = 00:00–05:00) carry a faint coral band,
  `alpha(coral, .06)`, on every hour-of-day chart that has a linear hour axis (StackedTimeline hour kind, Punchcard,
  DayRhythm, SessionStrip).
- Hour labels are 0/6/12/18(/24) only. Weekday labels are 一…日 (charts) or 周一…周日 (tooltips).

### 3.1 Sparkline (SVG, no ECharts)
Purpose: a trend inside `Stat #spark` (88×30), table cells (70×18), the hero (full width × 36) and category cards
(full × 22).
```ts
defineProps<{
  values: number[];
  width?: number | string;   // default "100%"
  height?: number;           // default 30
  color?: string;            // any CSS colour incl. "var(--coral)"; default "var(--primary)"
  area?: boolean;            // default true (gradient fill)
  dot?: boolean;             // default true (last point)
  strokeWidth?: number;      // default 1.5
}>()
```
- Root `<span class="spark" style="position:relative;display:block;width;height">` contains an
  `<svg viewBox="0 0 100 H" preserveAspectRatio="none">`.
- Line path: `x = i/(n-1)*100`, `y = 2 + (1 - v/max)*(H-4)` with `max = Math.max(...values) || 1`. Stroke via
  `style="stroke: {color}"`, `vector-effect="non-scaling-stroke"`, `stroke-linejoin:round`, `fill:none`.
- Area: same path closed to the bottom, filled with a `<linearGradient>` (id from Vue `useId()`), stops
  `stop-color:{color}` at opacity .22 → 0.
- The dot is an absolutely-positioned HTML span (so it is not distorted by the viewBox): 5×5, radius 50%,
  `background:{color}`, `box-shadow: 0 0 0 2px var(--card)`, at `left: x%`, `top: ypx`, translated -50%.
- n = 1 → a flat line. All zeros / n = 0 → a single 1px dashed baseline in `var(--chart-grid)` at the bottom. There
  is no empty text, because sparklines are too small for one.
- Mount: fade-in opacity 0 → 1 over 400ms. No tooltip, no events.
- What makes it Tai: the emphasised last point is always "now", so every KPI ends on the present.

### 3.2 MiniBars (HTML/CSS, no ECharts)
Purpose: tiny bar distributions. Weekday profile on AppDetail (7 bars, h=128). SiteDetail day: 24 hourly bars
(h=150), but see §4 rule 4.
```ts
defineProps<{
  values: number[];
  labels?: string[];                 // one per bar; "" hides that label. Omitted → no label row
  height?: number;                   // total incl. label row; default 128
  color?: string;                    // default "var(--primary)"
  mutedColor?: string;               // default "var(--chart-other)"
  highlight?: number | null;         // index in `color`; others in mutedColor. undefined → all bars in `color`
  format?: (v: number, i: number) => string;  // hover/highlight value label; default durShort
  titles?: string[];                 // native title per bar (multi-line detail, e.g. "周三\n平均 2h 3m · 活跃 31 天")
  emptyText?: string;
}>()
defineEmits<{ pick: [index: number] }>()
```
- Layout: a column flex with the value-label lane on top (14px), the bars area (flex 1, `align-items:flex-end`), and
  the label row (16px, 10px `--subtle-foreground`, centred under each bar).
- Bar gap: 6px when n ≤ 12, 2px when n ≤ 24, otherwise 1px. Bar `max-width: 28px`, centred in its slot. Radius
  `2px 2px 0 0`. Height `v/max*100%`, with a 2px minimum when v > 0. A zero bar is a 1px line in `--chart-grid`.
- When `highlight` is undefined, bars run at opacity .85 and go to 1 on hover. Height transitions over 400ms with
  `var(--ease-out)`.
- The value label (10.5px tabular `--muted-foreground`) appears above the hovered bar. It also appears permanently
  above the `highlight` bar in `--primary-text`.
- What makes it Tai: the "you are here" bar (today's weekday or the current hour) is the only coloured one.

### 3.3 DivergingBars (HTML/CSS, no ECharts)
Purpose: risers and fallers versus the previous period (`insights.periodCompare` → `compareRows`).
```ts
defineProps<{
  rows: DivergingRow[];          // ≤ 12; component sorts by (current - previous) desc
  height?: number;               // default 176
  labelWidth?: number;           // default 120 (centre column)
  emptyText?: string;            // default "与上期相比没有明显变化"
}>()
defineEmits<{ pick: [id: number]; menu: [p: { id: number; event: MouseEvent }]; hover: [id: number | null] }>()
```
- Rows with `|diff| < 60` s are dropped. Empty after filtering → empty line.
- Row height `clamp(13, floor((height-4)/rows), 22)`, vertically centred block.
- Each row is a 3-column grid `1fr {labelWidth}px 1fr`:
  - **Left lane** (fallers). The bar is right-aligned against the centre, width `|diff|/maxAbs*100%`, colour
    `var(--coral)` at .85, radius `2px 0 0 2px`. The value text `「−35m」` sits to the left of the bar end, 10.5px
    tabular `--coral-text`.
  - **Centre**: `AppIcon` 12 (from `components/AppIcon.vue`, `:file="iconFile" :name="name" :size="12"`) + name 11px
    ellipsis, centred. Thin 1px `--border` hairlines run down both edges of the centre column, acting as the zero
    axis.
  - **Right lane** (risers). The bar is left-aligned, colour `var(--primary)` at .85, radius `0 2px 2px 0`. The value
    `「+1h 2m」` follows in `--primary-text`.
- `previous === 0` → append a 9px「新」 chip (primary-soft bg). `current === 0` → a muted「未用」 chip.
- The bar width animates from 0 over 400ms `var(--ease-out)` on mount and on data change.
- Row hover bg `var(--hover)`, cursor pointer. Native `title`:
  `「{name}\n上期 {dur(previous)} → 本期 {dur(current)}（{±pct}%）」`, or `（新）` when previous is 0.
- Row click → `pick(id)`. Right-click → `menu`. mouseenter/leave → `hover`.
- What makes it Tai: a butterfly ranking, read top-down from "used much more" to "used much less", with app
  identity in the spine.

### 3.4 ClockRing (polar bar)
Purpose: a 24-hour clock face of today's activity (day mode), or of the average hour profile (week mode, `avg`).
```ts
defineProps<{
  values?: number[];                 // 24 seconds (api.appSeries("hour") .seconds, or insights.hourProfile)
  buckets?: CategoryBucket[];        // 24 hourly CategoryBuckets (api.categorySeries("hour", d, d)); wins over values
  cats?: CatMeta[];                  // required with buckets; default appCats()
  mode?: "day" | "avg";              // default "day"
  date?: string;                     // yyyy-MM-dd of the data (day mode); the clock hand shows only when it is today
  size?: number;                     // square px; default 160 (pages: 168 / 160 / 132)
  center?: "peak" | "total";         // default "peak"
  centerTitle?: string;              // overrides the computed title
  centerSub?: string;                // overrides the computed sub
  emptyText?: string;                // default "今天还没有记录"
}>()
defineEmits<{ pick: [hour: number] }>()
```
- Root: a `size×size` relative box, `margin: 0 auto`. Contains `<Chart :height="size">` plus an absolutely-centred
  HTML centre (`pointer-events:none`): title 15px semibold tabular `--foreground` and sub 10.5px
  `--muted-foreground`.
  - Peak mode: title `「{peakHour} 时」`, sub `「最活跃」` (day) / `「日均最活跃」` (avg).
  - Total mode: title `durShort(total)`, sub `「今日」` / `「日均」`.
- Coordinate system: `polar: { radius: ["40%", "80%"], center: ["50%", "50%"] }`.
  - `angleAxis: { type: "category", data: 0..23, startAngle: 90, clockwise: true, boundaryGap: true,
    axisLine: {show:false}, axisLabel: {show:false}, splitLine: {show:false},
    axisTick: { show: true, length: 2, lineStyle: { color: t.grid } } }`. Ticks land on hour boundaries, like a dial.
  - `radiusAxis: { type: "value", max: mode==="day" ? 3600 : niceMax, axisLine/axisLabel/splitLine: show:false }`.
    **In day mode a sector filled to the rim means the whole hour was used.**
- Series:
  - With `buckets`: one `bar` per category that has any value in the range, `coordinateSystem: "polar"`,
    `stack: "h"`, `barCategoryGap: "18%"`, colour = category colour. The **first** series has
    `showBackground: true, backgroundStyle: { color: alpha(t.fg, .045) }`, which draws 24 grey wedges (the clock
    face).
  - Otherwise one bar series in `t.primary` (avg mode: `mixColor(primary, card, .8)`).
  - `roundCap: false`, `emphasis: { focus: "none", itemStyle: { opacity: .85 } }`.
- **Dial graphics** (`graphic`, silent; geometry from `size`): `cx = cy = size/2`, `R0 = .40*size/2`,
  `R1 = .80*size/2`. Angle φ(h) = h/24·360° clockwise from the top: `x = cx + r·sin φ`, `y = cy − r·cos φ`.
  - Hour labels "0", "6", "12", "18" as `text` at r = R1 + 7 (`textAlign/verticalAlign` centred), 10px `t.subtle`.
  - Major ticks at 0/6/12/18: lines from R1+1 to R1+4, 1px `t.axis`.
  - **Clock hand** (day mode, `date` is today): h = hours + minutes/60. A line from R0−2 to R1+3, 1.5px `t.fg`,
    `lineCap: round`, plus a 2.5px-radius `circle` at R1+3 filled `t.primary`. It refreshes when the option is
    recomputed (on tick).
  - Late night: a faint ring segment is not drawn here, because the dial is already busy.
- Tooltip `trigger: "axis"`, `axisPointer: { type: "shadow" }`. Content:
  `tipTitle(hourRange(h) + (avg ? " · 日均" : ""))`, then category rows (desc, ≤ 8) via `tipRow(color, name,
  durShort)`, `tipDivider()`, `tipRow(null, "合计", dur(sum), {strong:true})`. Day mode adds
  `tipSub("占该小时 {pct(sum,3600)}%")`.
- Click on a sector → `pick(dataIndex)`.
- Empty (sum 0) → `<Chart empty>` but keep the square size.
- What makes it Tai: the 24 wedges read like a watch face, the fill depth is literally "minutes of that hour", and a
  live hand marks now.

### 3.5 Punchcard (scatter on weekday × hour)
Purpose: the weekly rhythm (`insights.punchcard`, `insights.webPunchcard`, `punchFromVisits`).
```ts
defineProps<{
  cells: PunchCell[];        // 168, zero-filled (missing cells treated as 0)
  color?: string;            // default tokens().primary
  height?: number;           // default 176
  emptyText?: string;
}>()
defineEmits<{ pick: [cell: PunchCell] }>()
```
- Grid `{ left: 4, right: 6, top: 6, bottom: 2 }`.
  - `xAxis: category 0..23`, labels only at 0/6/12/18 (`interval: 0`, formatter returns "" otherwise),
    `axisLine.show:false`, `splitLine.show:false`.
  - `yAxis: category ["一","二","三","四","五","六","日"], inverse: true`, `axisLine.show:false`.
  - Late-night band: `xAxis.splitArea: { show: true, interval: 0, areaStyle: { color: Array.from({length:24},
    (_, h) => h < 5 ? alpha(coral, .06) : "transparent") } }`. The colours cycle per band, so only 0–4 tint.
- Series 1, **lattice** (silent scatter): all 168 cells, `symbolSize: 2`, colour `t.grid`. This draws the grid as
  dots, so empty hours still show the structure.
- Series 2, **bubbles**: data `[hour, weekday, seconds]` for seconds > 0, `symbol: "circle"`.
  - `symbolSize: (v) => 3 + Math.sqrt(v[2] / max) * (maxD - 3)`, with
    `maxD = Math.max(8, Math.min(18, (height - 24) / 7 - 3))`.
  - Fill = `color` with opacity `0.35 + 0.65 * sqrt(v/max)` (per-item `itemStyle.opacity`).
  - The peak cell gets `itemStyle: { borderColor: t.fg, borderWidth: 1.5 }`.
  - `emphasis: { scale: 1.15, itemStyle: { opacity: 1 } }`.
- Tooltip `trigger: "item"` (bubbles only):
  `tipTitle("{周X} · {hourRange(h)}")` + `tipRow(color, "时长", dur(s))` + `tipSub("占本期 {pct}%")`. For the peak
  cell, add `tipSub("一周中最活跃的时段")`.
- Click bubble → `pick({ weekday, hour, seconds })`.
- What makes it Tai: GitHub-style punchcard bubbles with the late-night stripe, so "when do I work" is visible in
  one glance and more legible than a flat heatmap.

### 3.6 YearCalendar (calendar heatmap)
Purpose: a GitHub-style year of usage (`insights.yearCalendar(year, appId?)`).
```ts
defineProps<{
  buckets: Bucket[];          // 365/366 day buckets (time "yyyy-MM-dd 00:00:00")
  year: number;
  height?: number;            // default 128 (canvas = height - 18; legend row 18)
  emptyText?: string;         // default "这一年没有记录"
}>()
defineEmits<{ pick: [p: { date: string; seconds: number }] }>()
```
- Root: an `overflow-x: auto` wrapper. Inner `min-width: 26 + 53*cell + 4` px. `cell = clamp(floor((width-30)/53),
  10, 13)`, from the component's own ResizeObserver on the wrapper.
- The legend row (18px, right-aligned, 10px `--subtle-foreground`) reads `少 ▪▪▪▪▪ 多`: five 9×9 squares with radius 2
  in heat-0..4. On the left of the same row, muted text: `「{n} 天有记录 · 最长连续 {k} 天」`, computed from the
  buckets up to today.
- `calendar`:
  - `{ range: String(year), orient: "horizontal", cellSize: [cell, cell], left: 26, top: 16, right: 2, bottom: 0 }`.
  - `dayLabel: { firstDay: 1, nameMap: ["", "一", "", "三", "", "五", ""], margin: 4 }` (the nameMap is indexed
    from Sunday).
  - `monthLabel: { nameMap: ["1月",…,"12月"], margin: 4, position: "start" }`.
  - `itemStyle: { color: "transparent", borderColor: t.card, borderWidth: 2 }`. The border in the card colour
    creates a 2px gap and makes future days blank.
- Series 0, `heatmap` on calendar: data `[ymd, seconds]` **only for days ≤ today**,
  `itemStyle: { borderRadius: 2, borderColor: t.card, borderWidth: 2 }`,
  `emphasis: { itemStyle: { borderColor: t.fg, borderWidth: 1 } }`.
- `visualMap: { type: "piecewise", show: false, seriesIndex: 0, dimension: 1, pieces: heatPieces(values) }`.
- Series 1 (only when `year` is the current year): `scatter` on calendar, data `[[todayYmd, 1]]`,
  `symbol: "rect", symbolSize: cell - 2`, `itemStyle: { color: "transparent", borderColor: t.fg, borderWidth: 1 }`,
  `silent: true, z: 3`. This outlines today.
- Tooltip `trigger: "item"` (series 0): `tipTitle(dateTitle(ymd))` + (`seconds > 0` ? `tipRow(color, "时长",
  dur(s))` : `tipSub("无记录")`).
- Click → `pick({ date: ymd, seconds })`. Pages drill to the day.
- Empty: all zeros → keep the calendar (structure is informative) and show the empty text in the legend row instead
  of the summary.
- What makes it Tai: tiny 10–13px tiles, an outlined today, a blank future, and the streak summary built in.

### 3.7 StackedTimeline (stacked bar + HTML legend)
Purpose: category composition over time (`api.categorySeries` / `api.webCategorySeries` / `toMonthBuckets`).
```ts
defineProps<{
  buckets: CategoryBucket[];
  cats: CatMeta[];                    // appCats() / webCats()
  kind: SeriesKind;                   // "hour" | "day" | "month"
  period?: Period;                    // labels: week → 周一…, month → day numbers
  height?: number;                    // total incl. legend; default 200
  legend?: boolean;                   // default true
  highlightCat?: number | null;       // dims the other categories (series opacity .25)
  emptyText?: string;
}>()
defineEmits<{ pick: [p: { index: number; time: string }]; hoverCat: [id: number | null] }>()
```
- **HTML legend** (22px row above the canvas): chips for categories with a range total > 0, sorted by total desc.
  Each chip is a `ColorDot`-like 8px square + name, 11px `--muted-foreground`, gap 10, horizontal scroll without
  wrapping.
  - Click toggles visibility. Hidden categories get `opacity:.4; text-decoration: line-through` and are dropped
    from the series. This is internal state, `ref<Set<number>>`.
  - mouseenter/leave → `hoverCat(id|null)`. The component also applies the highlight internally while hovering.
- The canvas height is `height - (legend ? 22 : 0)`. It uses `<Chart axis-click @axisclick="i => pick(i)">`, so
  clicking anywhere in a column drills.
- `xAxis`: category `bucketLabel(time, kind, period)`, `axisLabel.interval: kind==="hour" ? 2 : "auto"`. The label
  of the current bucket (today / this hour / this month) uses rich `{now|…}` with `color: t.primary, fontWeight: 600`.
- `yAxis`: `hourAxis()` for kind hour, otherwise `durAxis(maxStack)`.
- Hour kind extras:
  - Late-night band via `xAxis.splitArea` (same trick as §3.5).
  - When the buckets are today, a "now" markLine on the first series:
    `{ silent: true, symbol: "none", data: [{ xAxis: currentHour }], lineStyle: { color: t.fg, type: [2,2], width: 1, opacity: .5 }, label: { show: false } }`.
- Series: one `bar` per visible category, `stack: "t"`, `barCategoryGap: kind==="hour" ? "28%" : "36%"`,
  `barMaxWidth: 22`, colour = category colour, `emphasis: { focus: "series" }`. The **top non-zero segment** of each
  bucket gets item-level `itemStyle.borderRadius: [2,2,0,0]` (computed per index). The other segments have radius 0.
- Tooltip `trigger: "axis"`, `axisPointer.type: "shadow"`:
  `tipTitle(tooltipTitle(time, kind))`, then rows per visible category desc (≤ 8 + 其他), `tipDivider()`,
  `tipRow(null, "合计", dur(sum), {strong:true})`. Hour kind adds `tipSub("占该小时 {pct(sum,3600)}%")`.
  An empty bucket shows `tipSub("无记录")`.
- What makes it Tai: an in-chart "now" cursor and a late-night stripe; the legend doubles as a filter that
  cross-highlights the table.

### 3.8 DayRhythm (custom series range bars)
Purpose: daily routine, from first to last active hour (`insights.dailyRhythm`). Used for week and month periods.
```ts
defineProps<{
  days: DayRhythm[];          // one per day, zero-filled by backend
  period?: Period;            // label style; default "month"
  height?: number;            // default 150 (pages: 150 week / 170 month)
  emptyText?: string;
}>()
defineEmits<{ pick: [date: string] }>()
```
- Grid `{ left: 4, right: 8, top: 8, bottom: 2 }`.
  - `xAxis`: category days (week → 一…日, month → day number), `triggerEvent: true` (label click → pick).
    Today's label uses rich `{now|…}` in the primary colour.
  - `yAxis`: `{ type: "value", min: 0, max: 24, interval: 6, inverse: true,
    axisLabel: { formatter: (v) => v === 24 ? "" : `${v}时` } }`. 0 is at the top and the day reads downward, like a
    calendar app.
- Series 0 `custom`: data `[i, firstHour ?? NaN, (lastHour ?? NaN) + 1, activeHours, seconds, lateNightSeconds]`,
  with `encode: { x: 0, y: [1, 2] }`.
  ```ts
  renderItem: (params, api) => {
    const f = api.value(1) as number, l = api.value(2) as number;
    if (!Number.isFinite(f)) return null;
    const i = api.value(0) as number;
    const [x, y0] = api.coord([i, f]); const [, y1] = api.coord([i, l]);
    const bw = Math.max(4, Math.min(12, (api.size!([1, 0]) as number[])[0] * 0.46));
    const span = l - f, density = Math.min(1, (api.value(3) as number) / span);   // share of the span actually active
    const children: any[] = [{ type: "rect", shape: { x: x - bw / 2, y: y0, width: bw, height: Math.max(2, y1 - y0), r: bw / 2 },
      style: { fill: t.primary, opacity: 0.28 + 0.62 * density } }];
    if ((api.value(5) as number) > 0 && f < 5) {
      const [, ly1] = api.coord([i, Math.min(l, 5)]);
      children.push({ type: "rect", shape: { x: x - bw / 2, y: y0, width: bw, height: Math.max(2, ly1 - y0), r: [bw / 2, bw / 2, 1, 1] },
        style: { fill: t.coral, opacity: 0.9 } });
    }
    return { type: "group", children };
  }
  ```
- Series 0 also carries `markArea` for the late-night band:
  `{ silent: true, itemStyle: { color: alpha(coral, .06) }, data: [[{ yAxis: 0 }, { yAxis: 5 }]] }`. It also carries
  `markLine` (silent, `symbol: "none"`) with the **average start** and **average end** over active days:
  `[{ yAxis: avgFirst }, { yAxis: avgLast + 1 }]`, `lineStyle: { color: t.primary, type: [4,3], width: 1, opacity: .55 }`,
  and `label: { position: "insideEndTop", fontSize: 10, color: t.muted, formatter: "均 09:20" }` (fractional hour →
  `HH:mm`).
- Tooltip `trigger: "axis"`, `axisPointer: { type: "shadow" }`; the formatter reads `days[ps[0].dataIndex]`:
  `tipTitle(dateTitle(date))`, then
  - active: `tipRow(null, "作息", hourRange(firstHour, lastHour+1))`, `tipRow(null, "活跃", "{activeHours} 小时")`,
    `tipRow(null, "使用", dur(seconds))`, and when `lateNightSeconds > 0`
    `tipRow(coral, "深夜", dur(late), { valueColor: coral })`.
  - inactive: `tipSub("无记录")`.
- Click (bar or x label) → `pick(date)`.
- Empty: every day has `firstHour === null`.
- What makes it Tai: the whole period's routine as vertical "day pills". Opacity encodes how dense the day was,
  coral caps flag nights, and dashed lines mark the typical start and end.

### 3.9 FlowSankey (sankey)
Purpose: category → app flow (`insights.categoryApps(ws, we, perCategory)`).
```ts
defineProps<{
  links: CategoryAppLink[];
  cats?: CatMeta[];                   // default appCats()
  height?: number;                    // default 240
  highlightCat?: number | null;
  emptyText?: string;                 // default "本周还没有记录"
}>()
defineEmits<{ pick: [p: { kind: "category" | "app"; id: number }]; menu: [p: { id: number; event: MouseEvent }] }>()
```
- Nodes have unique names `c:{categoryId}` and `a:{appId}`. Display text goes in each node's `label.formatter`
  (closure over a lookup map).
- Category nodes are ordered by total desc. App nodes are ordered by category order, then seconds desc.
  `layoutIterations: 0` keeps that order.
- Series: `{ type: "sankey", left: 76, right: 112, top: 6, bottom: 6, nodeWidth: 8, nodeGap: 6, nodeAlign: "justify",
  draggable: false, layoutIterations: 0, emphasis: { focus: "adjacency" },
  lineStyle: { color: "source", opacity: .28, curveness: .5 },
  levels: [{ depth: 0, label: { position: "left" } }, { depth: 1, label: { position: "right" } }] }`.
- Node `itemStyle`: category colour (app nodes use their category's colour too), `borderWidth: 0`, radius 2.
  `highlightCat` → nodes and links of other categories get opacity .2 (rebuild option).
- Labels: rich `{n|name} {v|2h 3m}` with `n` 11px `t.fg` and `v` 10px `t.muted`, `width: 70/104, overflow: "truncate"`.
- Tooltip `trigger: "item"`:
  - Node: `tipTitle(name)` + `tipRow(color, "时长", dur(v))` + `tipSub("占本周 {pct}%")`. Category nodes add
    `tipSub("仅统计每个分类前 N 个应用")`.
  - Edge: `tipTitle("{cat} → {app}")` + `tipRow(color, "时长", dur(v))`.
- Click node → `pick({kind, id})` (`c:`/`a:` prefix parsed). Right-click on an app node → `menu`.
- What makes it Tai: shows which categories pour into which apps; link thickness is time.

### 3.10 UsageTreemap (treemap)
Purpose: share of time by app or domain, grouped by category (`hierFromApps` / `hierFromSites`).
```ts
defineProps<{
  groups: HierGroup[];
  height?: number;                    // default 200
  highlightId?: number | null;        // leaf id → 1.5px t.fg border (two-way hover with the table)
  emptyText?: string;
}>()
defineEmits<{ pick: [p: { id: number; group: boolean }]; menu: [p: { id: number; event: MouseEvent }]; hover: [id: number | null] }>()
```
- Data items carry custom fields `tid` (our id) and `isGroup`. Events read `e.data.tid`.
- Series:
  `{ type: "treemap", roam: false, nodeClick: false, breadcrumb: { show: false }, left: 0, right: 0, top: 0, bottom: 0,
  squareRatio: 0.5 * (1 + Math.sqrt(5)), visibleMin: 80, animationDurationUpdate: 400,
  levels: [ /* 0 = virtual root */ { itemStyle: { gapWidth: 3, borderWidth: 0 } },
            /* 1 = category */ { upperLabel: { show: true, height: 16, color: t.muted, fontSize: 10, fontWeight: 500, padding: [0, 4] },
                                 itemStyle: { gapWidth: 1, borderWidth: 2, borderColor: alpha(groupColor, .12) } },
            /* 2 = leaf */ { itemStyle: { borderWidth: 0, borderRadius: 3 } } ] }`.
  The level-1 `borderColor` is set per group node, because it depends on the group colour.
- **Leaf colour** = `mixColor(groupColor, t.card, k)` with k from .62 (largest leaf in the group) down to .22
  (smallest), linear by rank. These are soft shadcn-like tiles with `t.fg` text that stays legible in both themes.
  "其他" leaves use `t.other`.
  `emphasis: { itemStyle: { borderColor: groupColor, borderWidth: 1.5 } }`.
- Leaf label: `position: "insideTopLeft", padding: [4, 6], overflow: "truncate", lineOverflow: "truncate"`,
  formatter `{n|name}\n{v|2h 3m}` with `n` 11px 500 `t.fg` and `v` 10.5px `t.muted`. ECharts truncates the text in
  small tiles. No images (labels only).
- Tooltip `trigger: "item"`: `tipTitle(name)` + `tipRow(groupColor, groupName, dur(v))` +
  `tipSub("占分类 {pct}% · 占全部 {pct}%")`. Group tiles: `tipTitle(group)` + `tipRow(color, "时长", dur)` +
  `tipSub("{n} 项")`.
- Events: click leaf (id ≥ 0) → `pick({id, group:false})`. Click on the group header band →
  `pick({id, group:true})`. Right-click leaf (id ≥ 0) → `menu`. mouseover leaf → `hover(id)`; out → `hover(null)`.
- What makes it Tai: the category frames make the "what kind of work" level visible, and the soft tiles keep it
  calm next to the bright timeline.

### 3.11 Sunburst (2-ring)
Purpose: category → top apps/sites composition on the Categories page (`hierFromLinks` / `hierFromSites`).
```ts
defineProps<{
  groups: HierGroup[];
  height?: number;                                  // default 240
  centerTitle?: string;                             // default durShort(total)
  centerSub?: string;                               // default "本周"
  highlightCat?: number | null;                     // other groups and their leaves → opacity .25
  emptyText?: string;                               // default "本周还没有记录"
}>()
defineEmits<{ pick: [p: { kind: "group" | "leaf"; id: number }]; menu: [p: { id: number; event: MouseEvent }] }>()
```
- Series: `{ type: "sunburst", radius: ["24%", "92%"], center: ["50%", "50%"], nodeClick: false, sort: undefined,
  emphasis: { focus: "ancestor" }, itemStyle: { borderColor: t.card, borderWidth: 1.5, borderRadius: 3 },
  levels: [ {}, { r0: "24%", r: "56%", label: { rotate: 0, fontSize: 11, color: "#fff", fontWeight: 500, minAngle: 22 } },
                { r0: "58%", r: "92%", label: { show: false } } ] }`.
  The input is pre-sorted desc, so `sort: undefined` keeps that order.
- Inner ring = category colour. Outer ring = `mixColor(groupColor, t.card, .55)`. "其他" uses `t.other`.
- Centre: an HTML overlay (absolutely centred), title 15px semibold tabular and sub 10.5px muted. It is
  `pointer-events: none`.
- Tooltip `trigger: "item"`:
  - Group: `tipTitle(name)` + `tipRow(color, "时长", dur)` + `tipSub("占全部 {pct}%")`.
  - Leaf: `tipTitle("{group} › {name}")` + `tipRow(color, "时长", dur)` + `tipSub("占分类 {pct}% · 占全部 {pct}%")`.
- Click inner → `pick({kind:"group", id})`. Click outer → `pick({kind:"leaf", id})` (ignored when id < 0).
  Right-click outer → `menu`.
- What makes it Tai: one glance answers both "which kinds of work" and "which apps inside them". It pairs with the
  ranked legend list on the page.

### 3.12 Histogram (touching bars, ramp-coloured)
Purpose: single-visit duration distribution (`insights.webDurationHistogram`).
```ts
defineProps<{
  buckets: DurationBucket[];               // 7 fixed buckets in backend order
  metric?: "count" | "seconds";            // default "count"
  height?: number;                         // default 170
  emptyText?: string;                      // default "没有访问记录"
}>()
defineEmits<{ pick: [index: number] }>()
```
- The Chinese bucket label is derived from `minSec`/`maxSec` (do not parse `label`) by `bucketLabelZh(b)`, also
  exported from lib/charts.ts. `f(s) = s < 60 ? `${s}秒` : `${s/60}分``. The result is
  `minSec === 0 ? `<${f(max)}`` : `maxSec == null ? `≥${f(min)}`` : same unit ? `${n1}–${f(max)}`` : `${f(min)}–${f(max)}``.
  This gives `<10秒 · 10–30秒 · 30秒–1分 · 1–3分 · 3–10分 · 10–30分 · ≥30分`.
- Grid `{left:4,right:4,top:16,bottom:2}`. xAxis category = zh labels, `axisLabel.interval: 0`.
  yAxis = metric count ? `{ type: "value", minInterval: 1, axisLabel: { formatter: compactNum } }` : `durAxis(max)`.
- Series `bar`, `barCategoryGap: "6%"`. The bars nearly touch, like a true histogram, and the log-like bucket widths
  are made equal on purpose. `itemStyle.borderRadius: [2,2,0,0]`.
- Colour per bar i = `mixColor(t.primary, t.card, .35 + .65 * i/6)`: pale for skims, deep for long reads (the
  "depth of reading" ramp).
- Value labels on top: `label: { show: true, position: "top", fontSize: 10, color: t.subtle, formatter: count ?
  compactNum : durShort }`. The **mode bucket** (max of the current metric) label uses `t.primary`, fontWeight 600.
- Tooltip `trigger: "axis"`, `axisPointer.type: "shadow"`: `tipTitle(zhLabel)` +
  `tipRow(color, "访问", "{count} 次 · {pct}%")` + `tipRow(null, "总时长", "{dur(seconds)} · {pct}%")`.
- What makes it Tai: the colour ramp turns a dry histogram into "skimming versus reading".

### 3.13 HourProfile (closed polar line)
Purpose: an app's (or the overall) average hour-of-day profile as a radial "fingerprint" (`insights.hourProfile`),
optionally with today overlaid.
```ts
defineProps<{
  values: number[];               // 24 average seconds per hour
  overlay?: number[];             // 24 seconds, e.g. today's api.appSeries("hour", t, t, id)
  valuesLabel?: string;           // default "本期日均"
  overlayLabel?: string;          // default "今天"
  color?: string;                 // default tokens().primary
  height?: number;                // default 200
  emptyText?: string;
}>()
defineEmits<{ pick: [hour: number] }>()
```
- `polar: { radius: ["8%", "82%"], center: ["50%", "52%"] }`.
  - `angleAxis: { type: "value", min: 0, max: 24, interval: 6, startAngle: 90, clockwise: true,
    axisLabel: { formatter: (v) => v === 24 ? "" : `${v}时`, fontSize: 10 }, axisLine: { lineStyle: { color: t.grid } },
    splitLine: { show: true, lineStyle: { color: t.grid, type: [3,3] } } }`. The spokes sit at 0/6/12/18.
  - `radiusAxis: { type: "value", max: niceMax(all), splitNumber: 3, axisLabel: { show: false },
    axisLine: { show: false }, splitLine: { lineStyle: { color: t.grid, type: [3,3] } } }`.
- Polar data is `[radius, angle]`. Points are `values.map((v, h) => [v, h])`, plus a **closing point** `[values[0],
  24]`, so the loop closes at the top.
- Series:
  1. `line` on polar, avg: `smooth: 0.35, symbol: "none", lineStyle: { width: 1.5, color }, areaStyle: { color: alpha(color, .16) }`.
  2. Optional overlay `line`: `smooth: 0.35, symbol: "none", lineStyle: { width: 1.25, color: t.fg, type: [3,2], opacity: .7 }`,
     no area.
  3. Peak `scatter`: `[[values[peak], peak]]`, `symbolSize: 6`, colour `color`, `label: { show: true,
     formatter: "{peak} 时", position: "top", fontSize: 10, color: t.muted }`.
- A tiny HTML legend at the top-left (10.5px muted): `▬ 本期日均  ┄ 今天`, shown only with an overlay.
- Tooltip `trigger: "axis"`, `axisPointer: { type: "line" }`. Hour = `dataIndex % 24` (index 24 maps to 0):
  `tipTitle(hourRange(h))` + `tipRow(color, valuesLabel, durShort(values[h]))` (+ overlay row in `t.fg`).
- Click a point → `pick(hour)`.
- What makes it Tai: every app gets a recognisable shape (night-owl tools bulge at the bottom-left, work tools at the
  right), and "today versus usual" reads as two loops.

### 3.14 CoverageGauge (progress arc)
Purpose: how much of the foreground browser time the extension captured (`insights.webCoverage`).
```ts
defineProps<{
  coverage: WebCoverage;
  height?: number;              // default 120 (the page puts the browser list below it inside the same card)
}>()
```
- `ratio = browserSeconds > 0 ? webSeconds / browserSeconds : null`; `percent = ratio == null ? 0 : Math.min(100,
  Math.round(ratio * 100))`.
- Colour: ≥ 80 → `t.primary`, 60–79 → `palette()[2]` (amber), < 60 → `t.coral`.
- Series: `{ type: "gauge", startAngle: 215, endAngle: -35, min: 0, max: 100, radius: "96%", center: ["50%", "60%"],
  progress: { show: true, roundCap: true, width: 8, itemStyle: { color } },
  axisLine: { roundCap: true, lineStyle: { width: 8, color: [[1, alpha(t.fg, .07)]] } },
  pointer: { show: false }, anchor: { show: false }, axisTick: { show: false }, splitLine: { show: false }, axisLabel: { show: false },
  title: { offsetCenter: [0, "34%"], fontSize: 10.5, color: t.muted },
  detail: { offsetCenter: [0, "-4%"], fontSize: 22, fontWeight: 600, color: t.fg, fontFamily: t.font,
            formatter: ratio == null ? "—" : ratio > 1 ? "100%" : "{value}%", valueAnimation: true },
  data: [{ value: percent, name: ratio == null ? "无浏览器数据" : `${durShort(webSeconds)} / ${durShort(browserSeconds)}` }] }`.
- Tooltip (item): `tipTitle("记录覆盖率")` + `tipRow(null, "扩展记录", dur(web))` + `tipRow(null, "浏览器前台",
  dur(browser))`. When ratio > 1, add `tipSub("扩展记录可能包含后台标签页")`.
- No empty state (shows "—"). No events.
- What makes it Tai: a trust meter for the web data itself, telling the user whether the numbers can be believed.

### 3.15 Donut (ring + centre slot)
Purpose: small composition rings (web category share on Overview, size 72; generic elsewhere).
```ts
defineProps<{
  items: DonutItem[];             // pass collapseOther(items, 6) for long lists
  size?: number;                  // square px; default 72
  centerTitle?: string;           // default durShort(total)
  centerSub?: string;
  highlightId?: number | null;    // others → opacity .3
  emptyText?: string;
}>()
defineEmits<{ pick: [id: number] }>()
// slot "center" replaces the default centre text
```
- Root: a `size×size` relative box containing `<Chart :height="size">` and an HTML centre (`pointer-events:none`).
  Title is 12px (size < 96) or 15px semibold tabular. Sub is 10px muted.
- Series `pie`: `radius: size < 96 ? ["70%", "96%"] : ["64%", "92%"]`, `padAngle: 2`, `minAngle: 3`,
  `itemStyle: { borderRadius: 3, borderWidth: 0 }`, `label/labelLine: show:false`, `avoidLabelOverlap: false`,
  `emphasis: { scale: false, focus: "self" }`.
- All zero → one full ring in `alpha(t.fg, .07)`, centre "—". `emptyText` is not shown at this size.
- Tooltip (item): `tipTitle(name)` + `tipRow(color, "时长", dur(v))` + `tipSub("占 {pct}%")`.
- Click → `pick(id)` (id < 0 ignored).
- What makes it Tai: compact enough to sit inline in a panel, with real numbers in the hole.

### 3.16 SessionStrip (custom series 24h strips)
Purpose: focus blocks (`insights.focusBlocks`) on a 24h timeline: one strip for a day, seven for a week.
```ts
defineProps<{
  blocks: FocusBlock[];
  days: string[];                // yyyy-MM-dd, one strip each, top→bottom (week: 7 dates Monday first)
  rowHeight?: number;            // default days.length === 1 ? 22 : 12
  gap?: number;                  // default 4
  cats?: CatMeta[];              // default appCats(); block colour = topApp category colour, primary when topApp null
  emptyText?: string;            // default "今天还没有专注时段" (1 day) / "本周还没有专注时段"
}>()
defineEmits<{ pick: [b: FocusBlock] }>()
```
- Height is computed (no height prop): `days.length * (rowHeight + gap) + 18`. 18 is the axis label lane.
- Grid `{ left: days.length > 1 ? 30 : 2, right: 6, top: 2, bottom: 16 }`.
  - `xAxis: { type: "value", min: 0, max: 24, interval: 6, axisLabel: { formatter: (v) => `${v}` },
    splitLine: { show: true, lineStyle: { color: t.grid, type: [2,3] } }, axisLine: { show: false } }`.
  - `yAxis: { type: "category", data: days.map(weekdayShort), inverse: true, axisLine: { show: false },
    axisLabel: { show: days.length > 1, fontSize: 11 } }`.
- Series 0, **track** (custom, silent): one item per row. Each draws a full 0→24 rect (`r: rowHeight/2` capped 4) in
  `alpha(t.fg, .045)`. It also carries `markArea` for late night,
  `{ silent: true, itemStyle: { color: alpha(coral, .06) }, data: [[{ xAxis: 0 }, { xAxis: 5 }]] }`. When `days`
  contains today, it carries a "now" `markLine`
  `{ silent: true, symbol: "none", data: [{ xAxis: hours + minutes/60 }], lineStyle: { color: t.primary, width: 1 }, label: { show: false } }`.
- Series 1, **blocks** (custom): data `[rowIndex, startHour, endHour, seconds, blockIndex]`, with `encode: { x: [1, 2], y: 0 }`.
  ```ts
  renderItem: (params, api) => {
    const r = api.value(0) as number;
    const [x0, yc] = api.coord([api.value(1), r]); const [x1] = api.coord([api.value(2), r]);
    const h = rowHeight, w = Math.max(2, x1 - x0 - 1), b = blocks[api.value(4) as number];
    const name = b.topApp ? displayName(b.topApp) : "";
    return { type: "rect", shape: { x: x0 + 0.5, y: yc - h / 2, width: w, height: h, r: Math.min(4, h / 2) },
      style: { fill: colorOf(b) },
      textContent: w >= 48 && h >= 16 ? { style: { text: name, fill: "#fff", fontSize: 10, fontWeight: 500, width: w - 8, overflow: "truncate" } } : undefined,
      textConfig: { position: "inside" } };
  }
  ```
  `emphasis: { itemStyle: { opacity: .85 } }`.
- Tooltip `trigger: "item"` (blocks): `tipTitle(hourRange(startHour, endHour) + (multi ? " · " + dateTitle(date) : ""))` +
  `tipRow(color, "专注", dur(seconds))` + (topApp ? `tipRow(null, "主要应用", displayName(topApp))` : "").
- Click block → `pick(block)`.
- Empty (`blocks.length === 0`) → the empty line at the computed height.
- What makes it Tai: deep-work stretches shown as solid capsules on the day's timeline, coloured by the kind of
  work, with a live now line.

---------------------------------------------------------------------------------------------------------------

## 4. Rules

1. **Never two identical chart forms on one page.** A form is the component, or for page-built charts the
   (series type × coordinate system × encoding) combination. The current 04-pages layout satisfies this:
   - Overview: Sparkline / ClockRing / StackedTimeline / Donut / SessionStrip.
   - Apps: StackedTimeline / UsageTreemap / Punchcard or ClockRing / DivergingBars / DayRhythm.
   - AppDetail: period bars / HourProfile / YearCalendar / MiniBars.
   - Web: StackedTimeline / CoverageGauge / WebHours / Histogram / UsageTreemap.
   - Categories: Sunburst or FlowSankey + Sparklines.

   On Web, three bar-based charts are kept distinct. StackedTimeline is a category stack. WebHours (page-owned)
   must use **thin single-colour bars with `barMaxWidth: 10`** plus the visits line. Histogram uses touching
   ramp-coloured bars.
2. **Sizes stay small.** Most charts are 150–240px tall. Sparklines are 18–36px. MiniBars and YearCalendar are
   ≤ 150px. ClockRing and Donut are square (72–168px). Never exceed 260px.
3. **Animation is 400ms `cubicOut`** for both enter and update. HTML/SVG charts use 400ms `var(--ease-out)`. All
   animation is disabled under `prefers-reduced-motion`.
4. **No redundant pairs.** Do not show the same data twice in the same form. Example: on SiteDetail **day** period
   the period bars already show 24 hourly bars, so the "访问时段" card there should use `ClockRing` (size 140, values
   = `hoursFromVisits`), **not** MiniBars. This is a recommendation to page-sitedetail; MiniBars stays supported.
5. **Typography**: axis and labels 10–11px `--subtle-foreground`; tooltips 12px; centre numerals 15px (22 in
   CoverageGauge) semibold with tabular figures. Nothing is bold except titles and the one emphasised datum (peak,
   mode, now).
6. **Grid lines are hairlines**: dashed `[3,3]` in `--chart-grid`, only on value axes. Category axes have a baseline
   only. No axis ticks except the dial ticks in ClockRing.
7. **Interactivity**: every datum has a Chinese tooltip built with the §2.5 helpers. Everything clickable navigates
   or drills through `pick`. Right-click on app or site items emits `menu`. Charts never route by themselves; pages
   decide.
8. **Colour discipline**: categories use their colour. A single series uses primary. Coral is reserved for late
   night, fallers and low coverage. Neutral grey (`--chart-other`) is for "其他" and muted bars. Never invent hex
   values in components; derive from `tokens()` / `mixColor`.
9. **Empty states never draw an empty axis grid.** Use the component's empty line at the same height. Exceptions:
   YearCalendar keeps its structure, Sparkline shows a baseline, CoverageGauge shows "—".
10. **Performance**: tables use the SVG `Sparkline` (never `<Chart>` per row). Options are `computed` (the wrapper
    is not deep-watched). Tick refreshes merge in place, so they animate rather than re-create.
