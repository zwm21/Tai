<script setup lang="ts">
// c card 几点在用 (vA charts_a.py spans()): one row per day on a 6 → 6 axis; hours with >= 5 min (sites 3 min) merge
// into one rounded bar labelled "15–1 点", lighter hours are dots. Day view: the day (tall row) + the 6 days it was used
// most in the 30 before (dimmed); week: the 7 days (a live short week is padded with the days before, dimmed, under a
// dashed divider); month / custom: one thin row per day, weekends shaded, empty runs read "2 天没开"; year: one row per
// month, shade = how much. Footer: usual start / stop.
import { computed } from "vue";
import type { DetailGantt, GanttRow } from "../../lib/api";
import { showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, hourWord, md, isPeriodWindow, periodShort, verb, weekday, type DetailKind } from "../../lib/detail";
import { isLiveRange, parseYmd, rangeOf, today, ymd, type Sel } from "../../lib/time";
import DCard from "./DCard.vue";
import Plot from "./Plot.vue";
import { daysBetween, dark, mix, narrow, tw, type Drill, type FootPart, type Sh } from "./geo";

const props = defineProps<{ kind: DetailKind; sel: Sel; color: string; gantt: DetailGantt; unit: "hour" | "day" | "month"; busy?: boolean }>();
const emit = defineEmits<{ drill: [d: Drill] }>();

const V = computed(() => verb(props.kind));
const THR = computed(() => (props.kind === "site" ? 180 : 300));
const mode = computed<"day" | "week" | "month" | "year">(() => {
  if (props.unit === "hour") return "day";
  if (props.unit === "month") return "year";
  return props.gantt.rows.length <= 7 ? "week" : "month";
});
const yearView = computed(() => mode.value === "year");
const pend = computed(() => ymd(today()));

interface Row {
  r: GanttRow;
  label: string;
  big: boolean;
  dim: boolean;
  wkend: boolean;
  y: number;
  rh: number;
}
interface L {
  shapes: Sh[];
  rows: Row[];
  plotX: number;
  plotW: number;
}
const AXH = 16;

function rowLabel(r: GanttRow): string {
  if (mode.value === "year") return `${Number(r.key.slice(5, 7))} 月`;
  if (mode.value === "month") return String(parseYmd(r.key).getDate());
  return `${weekday(r.key)} ${md(r.key)}`;
}

function layout(w: number, h: number): L {
  const m = mode.value;
  const src = props.gantt.rows;
  const rows: Row[] = src.map((r, i) => {
    const big = m === "day" ? i === 0 : m === "week" ? !r.reference && r.key === pend.value && props.sel.period !== "custom" : false;
    const wkend = m === "month" && [0, 6].includes(parseYmd(r.key).getDay());
    return { r, label: rowLabel(r), big, dim: r.reference, wkend, y: 0, rh: 0 };
  });
  const n = rows.length;
  const LBL = m === "month" ? 22 : 64;
  const RT = 46;
  const plotX = LBL;
  const plotW = w - LBL - RT;
  const hasDiv = m === "week" && rows.some((r) => r.dim);
  const units = n + (rows.some((r) => r.big) ? 0.7 : 0);
  const u = (h - AXH - 4 - (hasDiv ? 6 : 0)) / Math.max(1, units);
  const xh = (i: number) => plotX + (plotW * i) / 24;
  const S: Sh[] = [];
  const AXL: Record<number, string> = { 0: "6 点", 6: "12 点", 12: "18 点", 18: "次日 0 点", 24: "6 点" };
  for (let i = 0; i <= 24; i += 3) {
    const x = xh(i);
    S.push({ t: "l", x1: x, x2: x, y1: 0, y2: h - AXH, cls: i % 6 === 0 ? "vgrid" : "vgrid2" });
    if (i % 6 === 0) S.push({ t: "x", x, y: h - 3, s: AXL[i], a: i === 0 ? "start" : i === 24 ? "end" : "middle", cls: "ax" });
  }
  const vmax = yearView.value ? Math.max(1, ...rows.flatMap((r) => r.r.hours)) : 3600;
  const thr = yearView.value ? 30 : THR.value;
  const C = props.color;
  // dense month: totals only for the 3 biggest days, so the right column does not turn into a smear
  const top3 = new Set<string>();
  const picked: number[] = [];
  for (const i of rows.map((_, k) => k).sort((a, b) => rows[b].r.total - rows[a].r.total)) {
    if (picked.length >= 3 || !rows[i].r.total) break;
    if (picked.some((k) => Math.abs(k - i) < 2)) continue; // neighbours' labels would overlap
    picked.push(i);
    top3.add(rows[i].r.key);
  }
  let y = 2;
  let prevDim: boolean | null = null;
  rows.forEach((row, ri) => {
    const { r, big, dim, wkend } = row;
    if (hasDiv && prevDim && !dim) {
      S.push({ t: "l", x1: 0, x2: w, y1: y + 2, y2: y + 2, cls: "divl" });
      y += 6;
    }
    prevDim = dim;
    const rh = u * (big ? 1.7 : 1);
    row.y = y;
    row.rh = rh;
    const yc = y + rh / 2;
    const bh = Math.min(rh * (big ? 0.58 : 0.62), big ? 22 : 16);
    if (wkend) S.push({ t: "r", x: 0, y, w, h: rh, cls: "wkend" });
    if (m === "month" && !r.total) {
      S.push({ t: "l", x1: plotX, x2: plotX + plotW, y1: yc, y2: yc, cls: "divl" });
      if (ri === 0 || rows[ri - 1].r.total) {
        let k = ri;
        while (k + 1 < n && !rows[k + 1].r.total) k++;
        const nk = k - ri + 1;
        const fut = r.key > pend.value;
        if (rh * nk >= 10)
          S.push({ t: "x", x: plotX + plotW / 2, y: y + (rh * nk) / 2 + 3.5, s: fut ? "还没到" : nk === 1 ? "没开" : `${nk} 天没开`, a: "middle", cls: "ph halo" });
      }
    } else S.push({ t: "l", x1: plotX, x2: plotX + plotW, y1: yc, y2: yc, cls: "track" });
    // a 31-row month leaves ~7px per row: label only 1/5/10/… then (the tooltip names every day)
    const dn = m === "month" ? Number(r.key.slice(8, 10)) : 0;
    if (m === "month") {
      if (u >= 9.5 || dn === 1 || dn % 5 === 0) S.push({ t: "x", x: LBL - 6, y: yc + 3.5, s: row.label, a: "end", cls: "ax" + (wkend ? " b" : "") });
    } else S.push({ t: "x", x: 0, y: yc + 4, s: row.label, cls: dim ? "ph" : "nm" + (big ? " b" : "") });
    const op = dim ? 0.55 : 1;
    const vals = r.hours;
    for (let i = 0; i < 24; ) {
      const v = vals[i];
      if (v >= thr) {
        let j = i;
        while (j + 1 < 24 && vals[j + 1] >= thr) j++;
        const seg = vals.slice(i, j + 1);
        const f = seg.reduce((a, b) => a + b, 0) / seg.length / vmax;
        const o = 34 + 66 * Math.sqrt(Math.min(1, f));
        const x0 = xh(i) + 1;
        const x1 = xh(j + 1) - 1;
        S.push({ t: "r", x: x0, y: yc - bh / 2, w: x1 - x0, h: bh, rx: Math.min(bh / 2, 5), fill: mix(C, o), op });
        const a = (6 + i) % 24;
        const b = (6 + j + 1) % 24 || 24;
        const txt = j > i ? `${a}–${b} 点` : `${a} 点`;
        if (x1 - x0 >= tw(txt, 10.5) + 10 && bh >= 11) S.push({ t: "x", x: (x0 + x1) / 2, y: yc + 3.8, s: txt, a: "middle", cls: "inl" + (o >= 70 && !dark.value ? " dk" : "") });
        i = j + 1;
        continue;
      }
      if (v > 0) S.push({ t: "c", cx: xh(i + 0.5), cy: yc, r: u >= 9 ? 2.2 : 1.6, fill: mix(C, 60), op });
      i++;
    }
    if ((u >= 9 || big) && r.total) S.push({ t: "x", x: w, y: yc + 4, s: dur(r.total), a: "end", cls: dim ? "ph" : "val" });
    else if (m === "month" && r.total && (u >= 9.5 || top3.has(r.key))) S.push({ t: "x", x: w, y: yc + 3.5, s: dur(r.total), a: "end", cls: "ax" });
    y += rh;
  });
  return { shapes: S, rows, plotX, plotW };
}

const title = computed(() => {
  const v = V.value;
  switch (mode.value) {
    case "day":
      return `${periodShort(props.sel)} 和平时${v}得多的几天几点在${v}`;
    case "week":
      return props.sel.period === "week" ? `${isLiveRange(rangeOf(props.sel.period, props.sel.anchor, props.sel.end)) ? "本周" : "这周"}每天几点在${v}` : `每天几点在${v}`;
    case "month":
      return props.sel.period === "month" ? `${periodShort(props.sel)}每天几点在${v}` : `每天几点在${v}`;
    default:
      return props.sel.period === "year" ? `每个月几点在${v}` : `每个月几点在${v}`;
  }
});
const desc = computed(() => {
  const v = V.value;
  const t = props.kind === "site" ? 3 : 5;
  if (yearView.value) return `早上 6 点到次日 6 点 · 那个月这些钟点${v}过，越深越多 · 小点 = 不到半分钟`;
  if (narrow.value) return `满 ${t} 分钟的小时连成一条 · 小点 = 不到 ${t} 分钟`;
  const base = `早上 6 点到次日 6 点 · 一小时满 ${t} 分钟算在${v}，连着的并成一条 · 小点 = 不到 ${t} 分钟`;
  return mode.value === "day" && !narrow.value ? `${base} · 下面是前 30 天${v}得最多的 6 天` : base;
});
const hs = (x: number) => hourWord(x);
const foot = computed<FootPart[]>(() => {
  const g = props.gantt;
  const out: FootPart[] = [];
  const n = daysBetween(g.from, g.to) + 1;
  const win = isPeriodWindow(props.sel, g.from, g.to) ? periodShort(props.sel) : n === 30 || n === 90 ? `近 ${n} 天` : periodShort(props.sel);
  if (yearView.value) {
    const used = g.rows.filter((r) => r.total > 0).length;
    out.push(`${periodShort(props.sel)}有 ${used} 个月${V.value}过`);
    if (g.usualStart != null && g.usualEnd != null) out.push(" · 多在", { b: hs(g.usualStart) }, "开始、", { b: hs(g.usualEnd) }, "收工");
    return out;
  }
  if (g.usualStart != null && g.usualEnd != null) out.push(`${win}多在`, { b: hs(g.usualStart) }, "开始、", { b: hs(g.usualEnd) }, "收工");
  if (mode.value === "day" && g.rows[0]) {
    const hh = g.rows[0].hours;
    let idx = hh.map((v, i) => (v >= THR.value ? i : -1)).filter((i) => i >= 0);
    if (!idx.length) idx = hh.map((v, i) => (v > 0 ? i : -1)).filter((i) => i >= 0);
    if (idx.length) {
      if (out.length) out.push(" · ");
      out.push(`${md(g.rows[0].key)} 是 ${hs(idx[0] + 6)}到 ${hs(idx[idx.length - 1] + 7)}`);
    }
  }
  if (!out.length) out.push(`${periodShort(props.sel)}没有${V.value}满 ${props.kind === "site" ? 3 : 5} 分钟的小时`);
  return out;
});

function rowAt(L: L, y: number): Row | null {
  return L.rows.find((r) => y >= r.y && y < r.y + r.rh) ?? null;
}
function onMove(L: L, x: number, y: number, ev: MouseEvent) {
  const row = rowAt(L, y);
  if (!row) return;
  const i = Math.floor(((x - L.plotX) / L.plotW) * 24);
  const r = row.r;
  const head = yearView.value ? `${r.key.slice(0, 4)} 年 ${Number(r.key.slice(5, 7))} 月` : `${md(r.key)} ${weekday(r.key)}`;
  const parts: (string | false)[] = [tipTitle(head), tipRow(null, "一共", r.total ? dur(r.total) : `没${V.value}`, { strong: true })];
  if (i >= 0 && i < 24) {
    const hh = (6 + i) % 24;
    parts.push(tipRow(props.color, `${hh}:00–${hh + 1}:00`, r.hours[i] ? dur(r.hours[i]) : "0"));
  }
  if (row.dim && mode.value === "day") parts.push(tipSub("前 30 天里用得多的一天"));
  if (!yearView.value && r.key <= pend.value) parts.push(tipSub("点一下看这天"));
  else if (yearView.value) parts.push(tipSub("点一下看这个月"));
  showTip(ev, tip(...parts));
}
function onTap(L: L, _x: number, y: number) {
  const row = rowAt(L, y);
  if (!row) return;
  if (yearView.value) emit("drill", { period: "month", date: row.r.key + "-01" });
  else if (row.r.key <= pend.value) emit("drill", { period: "day", date: row.r.key });
}
</script>

<template>
  <DCard :desc="desc" :foot="foot" :busy="busy">
    <template #title>{{ title }}</template>
    <template #default="{ w, h }">
      <template v-for="L in [layout(w, h)]" :key="'l'">
        <Plot :w="w" :h="h" :shapes="L.shapes" pointer @move="(x, y, ev) => onMove(L, x, y, ev)" @tap="(x, y) => onTap(L, x, y)" />
      </template>
    </template>
  </DCard>
</template>
