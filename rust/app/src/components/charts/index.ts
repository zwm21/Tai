// Chart catalogue (12-dense-varied: small, colourful, VARIED charts — 10px ticks, compact tooltip, 8px square legend; the
// saturated multi-hue palette `--chart-1..8` / `--heat-*` / `--primary` / `--web`, live re-theme on `tai:palette`;
// 11-shadcn-bento look: flat fills, dashed horizontal grid, no glow / gradients).
//
// Shared primitives (data + series [{ key, label, color }] or plain values; colours are CSS vars):
//   AreaChart (simple / stacked / percent) · LineChart (multi-series, dashed comparison, optional light area)
//   DonutChart (centre text, bottom / right legend) · RadialBarChart (shares; `percent` single arc) · RadarChart
//   HeatGrid (N×24 matrix, hover/pick (row, col)) · CalendarHeatmap (GitHub style, 53 weeks, month labels, legend)
//   Sparkline · MeterBar (inline meter cell) · MeterTable (ranked table with meter / Δ / sparkline columns, fills height)
//   ScatterChart (labelled points / bubbles) · TreemapChart (flat one-level treemap, labels on big tiles) · BarChart (vertical / horizontal; use sparingly: ≤ 2 bar charts on overview)
export { default as BarChart } from "./BarChart.vue";
export { default as LineChart } from "./LineChart.vue";
export { default as DonutChart } from "./DonutChart.vue";
export { default as RadialBarChart } from "./RadialBarChart.vue";
export { default as AreaChart } from "./AreaChart.vue";
export { default as HeatGrid } from "./HeatGrid.vue";
export { default as CalendarHeatmap } from "./CalendarHeatmap.vue";
export { default as MeterBar } from "./MeterBar.vue";
export { default as MeterTable } from "./MeterTable.vue";
export { default as ScatterChart } from "./ScatterChart.vue";
export { default as TreemapChart } from "./TreemapChart.vue";
export type { HeatCellEvent } from "./HeatGrid.vue";
export type { CalendarDatum, CalendarEvent } from "./CalendarHeatmap.vue";
export type { MeterRow } from "./MeterTable.vue";
export type { ScatterPoint } from "./ScatterChart.vue";
export type { TreemapItem } from "./TreemapChart.vue";
export type { DonutDatum } from "./DonutChart.vue";
export type { RadialDatum } from "./RadialBarChart.vue";
// existing components (restyled; dense sizes)
export { default as Sparkline } from "./Sparkline.vue";
export { default as MiniBars } from "./MiniBars.vue";
export { default as YearCalendar } from "./YearCalendar.vue";
export { default as Histogram } from "./Histogram.vue";
export { default as ScreenTimeBars } from "./ScreenTimeBars.vue";
export { default as BigNumber } from "./BigNumber.vue";
export { default as ChartCallout } from "./ChartCallout.vue";
export { default as BarList } from "./BarList.vue";
export { default as RadarChart } from "./RadarChart.vue";
export { default as RadialBar } from "./RadialBar.vue";
export type { AreaSeries } from "./AreaChart.vue";
export type { BarListItem } from "./BarList.vue";
export type { RadarSeries } from "./RadarChart.vue";
export type { RadialItem } from "./RadialBar.vue";
export type { ScreenTimeStack } from "./ScreenTimeBars.vue";
export type {
  CatMeta, HierGroup, HierLeaf, DonutItem, DivergingRow, ChartEvent, RingKey, RingColors, RankItem, OtherItem,
  RhythmHour, RhythmSegment, StreamSeries, QuadPoint, BarcodeDay, HeatPiece, HeatRampName, CalloutContent, CalloutFn,
  ChartSeries, ChartRow, IconRef, CalloutRow,
} from "../../lib/charts";
// app / site identity icons (tooltips, legends, rich-text labels; see lib/charts "identity icons")
export {
  tipIcon, tipIconTitle, tipAppRow, tipSiteRow, iconRich, iconRichText, echartsIcon, iconRefFile, iconRefSrc, iconRefKind, iconRadius,
} from "../../lib/charts";
export {
  topNWithOther, isOther, quantilePieces, quantileLevels, heatPieces, heatRamp, ringColors, appColors, webColors,
  normalizeColor, iconSrc, rhythmFromBuckets, showTip, hideTip, nightColor, rampFrom, monotonePath, areaGradient,
  avgMarkLine, periodCallout, areaFill, morandi, DIM, MORANDI, COLOR_BOUNDS, ANIM, GRID_DASH, TICK_FS, lineSeries, barSeries,
  valueAxis, cssColor, seriesColor, chartVar, TIP_FS, LEGEND_SQ, refreshChartTheme, onColor, contrast, luminance, deltaPct, fmtDelta, seriesFill,
} from "../../lib/charts";
export { appCats, webCats, colorForCategory, hierFromApps, hierFromSites, hierFromLinks, compareRows, collapseOther, bucketTotals, toMonthBuckets, downsample, punchFromVisits, hoursFromVisits, periodBarOption } from "../../lib/charts";
