<script setup lang="ts">
// A 屏幕时间 area (design/13 §8.3 A). Linear segments (no smoothing, so nothing overshoots), fixed left gutter so the
// HTML strip under the plot lines up with the hour bands.
//   hourly: apps per clock hour (y fixed 0–60m), web drawn INSIDE the apps area (subset, never stacked), the previous
//           day as a thin dashed muted line, and under the hour axis a row of each hour's leading app ICON (identity
//           comes from the icon, never a colour key): consecutive hours with the same leader merge into one run = one
//           icon centred over a thin line in the app's icon colour. Narrow plots (cells < 14px) drop the icon on
//           1-hour runs (the line stays); hovering a run shows that hour's top apps, clicking opens the hour.
//   daily:  totals per day (no-record days are gaps), the previous equal range dashed, faint weekend bands, and the
//           average as a short tick on the y axis only (no line across the plot).
import { computed, ref } from "vue";
import { t as tx } from "../../i18n";
import Chart from "../Chart.vue";
import AppIcon from "../AppIcon.vue";
import { useSize } from "./useSize";
import { ANIM, GRID_DASH, TICK_FS, alpha, areaFill, cssColor, durAxis, durShort, hideTip, hourRange, showTip, sparseInterval, tip, tipRow, tipTitle, tokens, type CalloutFn } from "../../lib/charts";

/** the leading app of one clock hour (hourly strip) */
export interface StripApp {
  id: number;
  name: string;
  /** icon file ("" = letter avatar) */
  icon: string;
  color: string;
  seconds: number;
}

const props = withDefaults(
  defineProps<{
    kind: "hour" | "day";
    labels: string[];
    /** primary values (seconds); null = gap / future */
    apps: (number | null)[];
    /** web seconds (hourly only); hidden when all 0 */
    web?: (number | null)[];
    /** previous day / range (dashed) */
    prev?: (number | null)[];
    /** daily: average tick on the y axis (seconds) */
    avg?: number;
    /** daily: indices to shade (weekends) */
    shade?: number[];
    /** hourly: leading app per hour (null = none) */
    strip?: (StripApp | null)[];
    /** hourly: tooltip HTML of hour h (its top apps); default = the leading app only */
    stripTip?: (hour: number) => string | null;
    callout?: CalloutFn;
    height: number;
    emptyText?: string;
  }>(),
  { web: () => [], prev: () => [], avg: 0, shade: () => [], strip: () => [] },
);
const emit = defineEmits<{ pick: [index: number] }>();

const LEFT = 32;
const RIGHT = 6;
/** icon row height under the hour labels (icon + 2px gap + 1.5px line) */
const STRIP_H = 18;
const hourly = computed(() => props.kind === "hour");
const showStrip = computed(() => hourly.value && props.strip.some(Boolean));
const root = ref<HTMLElement>();
const { w: boxW } = useSize(root);
const cellW = computed(() => (boxW.value - LEFT - RIGHT) / 24);
const iconSize = computed(() => (cellW.value >= 18 ? 14 : 12));
/** consecutive hours with the same leading app → one run */
const stripRuns = computed(() => {
  const out: { start: number; end: number; app: StripApp; icon: boolean }[] = [];
  props.strip.forEach((a, h) => {
    if (!a) return;
    const last = out[out.length - 1];
    if (last && last.end === h - 1 && last.app.id === a.id) last.end = h;
    else out.push({ start: h, end: h, app: a, icon: true });
  });
  for (const r of out) r.icon = r.end > r.start || cellW.value >= 14;
  return out;
});
function runHour(ev: MouseEvent, r: { start: number; end: number }) {
  const el = ev.currentTarget as HTMLElement;
  const rect = el.getBoundingClientRect();
  const span = r.end - r.start + 1;
  return r.start + Math.max(0, Math.min(span - 1, Math.floor(((ev.clientX - rect.left) / Math.max(1, rect.width)) * span)));
}
function onRun(ev: MouseEvent, r: { start: number; end: number }) {
  const h = runHour(ev, r);
  const a = props.strip[h];
  const html = props.stripTip?.(h) ?? (a ? tip(tipTitle(hourRange(h)), tipRow(null, a.name, durShort(a.seconds), { icon: a.icon })) : null);
  if (html) showTip(ev, html);
  else hideTip();
}
function onRunClick(ev: MouseEvent, r: { start: number; end: number }) {
  hideTip();
  emit("pick", runHour(ev, r));
}
const empty = computed(() => !props.apps.some((v) => (v ?? 0) > 0) && !props.prev.some((v) => (v ?? 0) > 0));
const hasWeb = computed(() => props.web.some((v) => (v ?? 0) > 0));
const n = computed(() => props.labels.length);

function runs(idx: number[]): [number, number][] {
  const s = [...new Set(idx)].filter((i) => i >= 0 && i < n.value).sort((a, b) => a - b);
  const out: [number, number][] = [];
  for (const i of s) {
    const last = out[out.length - 1];
    if (last && i === last[1] + 1) last[1] = i;
    else out.push([i, i]);
  }
  return out;
}

const option = computed(() => {
  const t = tokens();
  const c1 = cssColor("var(--chart-1)");
  const c2 = cssColor("var(--chart-2)");
  const muted = t.avg;
  const peak = Math.max(60, ...props.apps.map((v) => v ?? 0), ...props.prev.map((v) => v ?? 0));
  const ax = hourly.value
    ? { type: "value" as const, max: 3600, interval: 1800, axisLabel: { formatter: (v: number) => (v ? `${v / 60}m` : "0") } }
    : durAxis(peak);
  const base = {
    type: "line",
    symbol: "circle",
    symbolSize: 5,
    showSymbol: false,
    smooth: false,
    connectNulls: false,
    emphasis: { disabled: true },
    animationDuration: ANIM.enter,
    animationEasing: ANIM.easing,
  };
  const shadeRuns = hourly.value ? [] : runs(props.shade);
  const series: any[] = [
    {
      ...base,
      id: "apps",
      name: tx("common.apps"),
      data: props.apps,
      lineStyle: { width: 2, color: c1, join: "round" },
      itemStyle: { color: c1, borderColor: t.card, borderWidth: 1 },
      areaStyle: { opacity: 1, color: areaFill(c1, 0.26) },
      z: 3,
      ...(shadeRuns.length
        ? {
            markArea: {
              silent: true,
              animation: false,
              itemStyle: { color: alpha(t.fg, 0.04) },
              // category bounds snap to indices: a one-day run (window edge) borrows its neighbour
              data: shadeRuns.map(([a, b]) => (a === b ? (a > 0 ? [a - 1, a] : [a, Math.min(n.value - 1, a + 1)]) : [a, b]).map((x) => ({ xAxis: x }))),
            },
          }
        : {}),
    },
  ];
  if (hourly.value && hasWeb.value)
    series.push({
      ...base,
      id: "web",
      name: tx("ov.screen.series.web"),
      data: props.web,
      lineStyle: { width: 1, color: alpha(c2, 0.9) },
      itemStyle: { color: c2 },
      areaStyle: { opacity: 1, color: areaFill(c2, 0.35) },
      z: 4,
      silent: true,
    });
  if (props.prev.some((v) => (v ?? 0) > 0))
    series.push({
      ...base,
      id: "prev",
      name: tx("ov.screen.series.prev"),
      data: props.prev,
      silent: true,
      lineStyle: { width: 1.25, color: alpha(muted, 0.9), type: [4, 3] },
      itemStyle: { color: muted },
      z: 2,
    });
  const yAxes: any[] = [
    {
      ...ax,
      min: 0,
      position: "left",
      axisLine: { show: false },
      axisTick: { show: false },
      splitLine: { show: true, lineStyle: { color: t.grid, width: 1, type: GRID_DASH } },
      axisLabel: { ...ax.axisLabel, color: t.muted, fontSize: TICK_FS, margin: 6 },
    },
  ];
  if (!hourly.value && props.avg > 0)
    yAxes.push({
      type: "value",
      min: 0,
      max: ax.max,
      position: "left",
      axisLine: { show: false },
      splitLine: { show: false },
      axisLabel: { show: false },
      axisTick: { show: true, inside: true, length: 6, customValues: [props.avg], lineStyle: { color: muted, width: 2 } },
    });
  return {
    grid: { left: LEFT, right: RIGHT, top: 6, bottom: showStrip.value ? 20 + STRIP_H : 18, containLabel: false },
    xAxis: {
      type: "category",
      boundaryGap: hourly.value,
      data: props.labels,
      axisTick: { show: false },
      axisLine: { show: false },
      axisLabel: { color: t.muted, fontSize: TICK_FS, margin: 6, interval: sparseInterval(n.value, hourly.value ? "hour" : "auto", 6), hideOverlap: true },
    },
    yAxis: yAxes,
    series,
  };
});
</script>

<template>
  <div ref="root" class="sc" :style="{ height: height + 'px' }">
    <Chart :option="option" :height="height" :empty="empty" :empty-text="emptyText" :callout="callout" axis-click @axisclick="(i: number) => emit('pick', i)" />
    <div v-if="showStrip && cellW > 0" class="strip" :style="{ left: LEFT + 'px', right: RIGHT + 'px', height: STRIP_H + 'px' }" @mouseleave="hideTip">
      <div
        v-for="r in stripRuns"
        :key="r.start"
        class="run"
        :style="{ gridColumn: `${r.start + 1} / ${r.end + 2}`, '--c': r.app.color }"
        :aria-label="`${hourRange(r.start, r.end + 1)} ${r.app.name}`"
        @mousemove="onRun($event, r)"
        @click="onRunClick($event, r)"
      >
        <AppIcon v-if="r.icon" :file="r.app.icon || undefined" :name="r.app.name" :size="iconSize" :radius="3" />
        <i class="br" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.sc {
  position: relative;
  width: 100%;
}
.strip {
  position: absolute;
  bottom: 0;
  display: grid;
  grid-template-columns: repeat(24, minmax(0, 1fr));
}
.run {
  position: relative;
  min-width: 0;
  display: flex;
  justify-content: center;
  align-items: flex-start;
  border-radius: 3px;
  cursor: pointer;
}
.run:hover {
  background: color-mix(in oklab, var(--muted) 60%, transparent);
}
.br {
  position: absolute;
  left: 2px;
  right: 2px;
  bottom: 0;
  height: 1.5px;
  border-radius: 1px;
  background: var(--c);
  opacity: 0.85;
}
</style>
