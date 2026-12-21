<script setup lang="ts">
// f card 一次连着用多久 (vA charts_r2.py runs_card + flow()): two 100 % rows — 段数 (how many runs of each length) and
// 时间 (how much time they hold) — joined by light ribbons, so "1 小时的段最多，只占 10% 的时间" reads at a glance.
// The period's own runs are ticks above the 段数 row. A run = consecutive clock hours with >= 5 min each.
import { computed } from "vue";
import type { DetailRuns } from "../../lib/api";
import { showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, md, periodShort, RUN_BINS, RUN_IDLE_HOURS, splitHour, verb, windowWord, type DetailKind } from "../../lib/detail";
import type { Sel } from "../../lib/time";
import DCard from "./DCard.vue";
import Plot from "./Plot.vue";
import { dark, mix, narrow, pct, psp, tw, type FootPart, type Sh } from "./geo";

const props = defineProps<{ kind: DetailKind; sel: Sel; color: string; runs: DetailRuns; firstDay: string; busy?: boolean }>();

const V = computed(() => verb(props.kind));
const win = computed(() => windowWord(props.runs.from, props.runs.to, props.firstDay));
const ca = computed(() => props.runs.bins.map((b) => b.count));
const ta = computed(() => props.runs.bins.map((b) => b.secs));
const cp = computed(() => props.runs.bins.map((b) => b.periodCount));
const nc = computed(() => ca.value.reduce((a, b) => a + b, 0));
const nt = computed(() => ta.value.reduce((a, b) => a + b, 0));
const argmax = (a: number[]) => a.reduce((bi, v, i) => (v > a[bi] ? i : bi), 0);
const bt = computed(() => argmax(ta.value));
const bc = computed(() => argmax(ca.value));
const thr = computed(() => (props.kind === "site" ? 3 : 5));

/** fill of bin i (lighter for short runs, full colour for 6 h+) */
const P5 = [20, 36, 54, 74, 100];
const binFill = (i: number) => (P5[i] >= 100 ? props.color : mix(props.color, P5[i] + (dark.value ? 6 : 0)));

interface L {
  shapes: Sh[];
  XT: [number, number][];
  XB: [number, number][];
  y1: number;
  y2: number;
  RH: number;
}
function layout(w: number, h: number): L {
  const n = 5;
  const LBL = narrow.value ? 38 : 44;
  const plotW = w - LBL;
  const S: Sh[] = [];
  const LEG = 18;
  let y = 2;
  const tickY = y;
  y += 19;
  const avail = h - y - LEG - 4;
  const RH = Math.min(30, Math.max(20, avail * 0.26));
  const RB = avail - 2 * RH;
  const y1 = y;
  const y2 = y1 + RH + RB;
  const xs = (vals: number[], tot: number) => {
    const out: [number, number][] = [];
    let x = LBL;
    for (const v of vals) {
      const w_ = tot > 0 ? (plotW * v) / tot : 0;
      out.push([x, x + w_]);
      x += w_;
    }
    return out;
  };
  const XT = xs(ca.value, nc.value);
  const XB = xs(ta.value, nt.value);
  const G = 1.5;
  // ribbons
  for (let i = 0; i < n; i++) {
    if (!ca.value[i] && !ta.value[i]) continue;
    const a0 = XT[i][0] + G / 2;
    const a1 = Math.max(a0 + 0.5, XT[i][1] - G / 2);
    const b0 = XB[i][0] + G / 2;
    const b1 = Math.max(b0 + 0.5, XB[i][1] - G / 2);
    const ya = y1 + RH;
    const yb = y2;
    const ym = (ya + yb) / 2;
    const p = P5[i] / 100;
    S.push({
      t: "p",
      d: `M${a0},${ya} C${a0},${ym} ${b0},${ym} ${b0},${yb} L${b1},${yb} C${b1},${ym} ${a1},${ym} ${a1},${ya} Z`,
      fill: props.color,
      op: dark.value ? 0.1 + 0.14 * p : 0.07 + 0.11 * p,
    });
  }
  // note between the rows: the bin holding the most time when it is not the most frequent one
  if (bt.value !== bc.value && nc.value && RB >= 26) {
    const i = bt.value;
    const lines = [`${RUN_BINS[i]}的段占 ${pct(ca.value[i], nc.value)}%`, `时间却占 ${pct(ta.value[i], nt.value)}%`].slice(0, RB >= 46 ? 2 : 1);
    let xm = ((XT[i][0] + XT[i][1]) / 2 + (XB[i][0] + XB[i][1]) / 2) / 2;
    xm = Math.min(Math.max(xm, LBL + 70), LBL + plotW - 70);
    const ymid = (y1 + RH + y2) / 2;
    lines.forEach((ln, j) => S.push({ t: "x", x: xm, y: ymid - 7 * (lines.length - 1) + 14 * j + 4, s: ln, a: "middle", cls: (j === 0 ? "pk b" : "ph") + " halo" }));
  }
  const rows: [number, [number, number][], number[], (i: number) => string[], string][] = [
    [y1, XT, ca.value, (i) => [`${ca.value[i]} 段 · ${pct(ca.value[i], nc.value)}%`, `${pct(ca.value[i], nc.value)}%`], "段数"],
    [y2, XB, ta.value, (i) => [`${pct(ta.value[i], nt.value)}% · ${dur(ta.value[i], true)}`, `${pct(ta.value[i], nt.value)}%`], "时间"],
  ];
  for (const [yy, X, vals, labf, rn] of rows) {
    S.push({ t: "x", x: 0, y: yy + RH / 2 + 4, s: rn, cls: "nm b" });
    for (let i = 0; i < n; i++) {
      if (!vals[i]) continue;
      const x0 = X[i][0] + G / 2;
      const x1 = X[i][1] - G / 2;
      S.push({ t: "r", x: x0, y: yy, w: Math.max(1.2, x1 - x0), h: RH, rx: 3, fill: binFill(i) });
      for (const txt of labf(i)) {
        if (x1 - x0 >= tw(txt, 10.5) + 8) {
          S.push({ t: "x", x: (x0 + x1) / 2, y: yy + RH / 2 + 4, s: txt, a: "middle", cls: "inl" + (P5[i] >= 70 && !dark.value ? " dk" : "") });
          break;
        }
      }
    }
  }
  // the period's runs as ticks over the 段数 row
  const pw = periodShort(props.sel);
  S.push({ t: "x", x: 0, y: tickY + 11, s: tw(pw, 10.5) <= LBL - 2 ? pw : props.sel.period === "week" ? "那周" : props.sel.period === "year" ? "这年" : "这段", cls: "pk b" });
  for (let i = 0; i < n; i++) {
    const k = cp.value[i];
    if (!k) continue;
    let x0 = XT[i][0] + 3;
    let x1 = XT[i][1] - 3;
    if (x1 - x0 < 2) [x0, x1] = [XT[i][0], XT[i][0] + 2];
    // too many to tick (long periods): a thin bar = the period's share of that bin's runs
    if (k * 3 > x1 - x0) {
      const ww = Math.max(2, ((x1 - x0) * k) / Math.max(1, ca.value[i]));
      S.push({ t: "r", x: x0, y: tickY + 6, w: ww, h: 5, rx: 2, cls: "tick", op: 0.7 });
      if (ww >= 24) S.push({ t: "x", x: x0 + ww + 4, y: tickY + 11, s: `${k} 段`, cls: "ph" });
      continue;
    }
    const stp = k > 1 ? Math.min(5, (x1 - x0) / k) : 0;
    const xs0 = (x0 + x1) / 2 - (stp * (k - 1)) / 2;
    for (let j = 0; j < k; j++) S.push({ t: "r", x: xs0 + j * stp - 1, y: tickY + 3, w: 2, h: 11, rx: 1, cls: "tick" });
  }
  // legend
  const ly = h - 4;
  const lstep = plotW / n;
  RUN_BINS.forEach((nm, i) => {
    const x = LBL + lstep * i;
    S.push({ t: "r", x, y: ly - 9, w: 9, h: 9, rx: 2, fill: binFill(i) });
    S.push({ t: "x", x: x + 13, y: ly, s: nm, cls: "ax b" });
  });
  return { shapes: S, XT, XB, y1, y2, RH };
}

const foot = computed<FootPart[]>(() => {
  const out: FootPart[] = [];
  if (!nc.value) return [`${win.value}没有${V.value}满 ${thr.value} 分钟的小时`];
  if (bt.value !== bc.value && !narrow.value)
    out.push(`${RUN_BINS[bc.value]}的段最多，${pct(ca.value[bc.value], nc.value)}%，只占 ${pct(ta.value[bc.value], nt.value)}% 的时间`);
  const pr = props.runs.periodRuns;
  if (pr.length) {
    const lg = pr.reduce((a, b) => (b.hours > a.hours ? b : a));
    const { day, hour } = splitHour(lg.start);
    const e = (hour + lg.hours) % 24 || 24;
    if (out.length) out.push(" · ");
    out.push(`${psp(props.sel)}最长 ${props.sel.period === "day" ? "" : md(day) + " "}${hour}–${e} 点，`, { b: String(lg.hours) }, "小时");
    if (lg.hours >= RUN_IDLE_HOURS && lg.secs / lg.hours >= 3000) out.push("（可能挂着没关）");
  } else {
    if (out.length) out.push(" · ");
    out.push(`${psp(props.sel)}没有${V.value}满 ${thr.value} 分钟的小时`);
  }
  return out;
});
const desc = computed(() =>
  narrow.value
    ? `${win.value} · 每小时满 ${thr.value} 分钟算在${V.value} · 竖标 = ${periodShort(props.sel)}`
    : `${win.value}，一小时${V.value}满 ${thr.value} 分钟算在${V.value}，连着的并成一段 · 竖标 = ${periodShort(props.sel)}的每一段`,
);

function onMove(L: L, x: number, y: number, ev: MouseEvent) {
  const top = y < L.y1 + L.RH + (L.y2 - L.y1 - L.RH) / 2;
  const X = top ? L.XT : L.XB;
  const i = X.findIndex(([a, b]) => x >= a && x < b);
  if (i < 0) return;
  const b = props.runs.bins[i];
  showTip(
    ev,
    tip(
      tipTitle(`连着${V.value} ${RUN_BINS[i]}`),
      tipRow(binFill(i), "段数", `${b.count} 段 · ${pct(b.count, nc.value)}%`, { strong: top }),
      tipRow(null, "时间", `${dur(b.secs)} · ${pct(b.secs, nt.value)}%`, { strong: !top }),
      tipRow(null, periodShort(props.sel), b.periodCount ? `${b.periodCount} 段 · ${dur(b.periodSecs)}` : "没有", { muted: true }),
      tipSub(win.value),
    ),
  );
}
</script>

<template>
  <DCard :desc="desc" :foot="foot" :busy="busy">
    <template #title>一次连着{{ V }}多久</template>
    <template #default="{ w, h }">
      <template v-for="L in [layout(w, h)]" :key="'l'">
        <Plot :w="w" :h="h" :shapes="L.shapes" @move="(x, y, ev) => onMove(L, x, y, ev)" />
      </template>
    </template>
  </DCard>
</template>
