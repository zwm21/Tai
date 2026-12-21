<script setup lang="ts">
// i card for non-browsers 占电脑时间 (vA charts_r2.py share_card): its share of all app time per week (12 Monday weeks
// ending in the period's week) or per month (year view); dashed line = median of the used weeks (平时), dot size = its
// time that week, the period's points full colour on a shaded band; weeks without use sit hollow on the baseline.
import { computed } from "vue";
import type { SharePoint } from "../../lib/api";
import { showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, md, periodShort, verb, type DetailKind } from "../../lib/detail";
import type { Sel } from "../../lib/time";
import DCard from "./DCard.vue";
import Plot from "./Plot.vue";
import { dark, median, mix, narrow, type Drill, type FootPart, type Sh } from "./geo";

const props = defineProps<{ kind: DetailKind; sel: Sel; color: string; share: SharePoint[]; /** points are months (trend unit "month") */ monthly: boolean; busy?: boolean }>();
const emit = defineEmits<{ drill: [d: Drill] }>();

const monthly = computed(() => props.monthly);
const U = computed(() => (monthly.value ? "个月" : "周"));
const sh = computed(() => props.share.map((p) => (p.all ? (100 * p.secs) / p.all : 0)));
/** 平时 = the used points BEFORE the period (USUAL_NOTE); none before (e.g. year view) → no 平时 line */
const med = computed(() => {
  const pool = sh.value.filter((x, i) => x > 0 && !props.share[i].inPeriod);
  return pool.length ? median(pool) : null;
});
const cur = computed(() => {
  const on = props.share.filter((p) => p.inPeriod);
  const a = on.reduce((s, p) => s + p.all, 0);
  return a ? (100 * on.reduce((s, p) => s + p.secs, 0)) / a : 0;
});

interface L {
  shapes: Sh[];
  xi: (i: number) => number;
  slot: number;
  GL: number;
}
function layout(w: number, h: number): L {
  const S: Sh[] = [];
  const pts = props.share;
  const n = pts.length;
  const mx = Math.max(5, ...sh.value);
  const stp = [1, 2, 5, 10, 20, 25].find((x) => mx / x <= 4) ?? 25;
  const ymax = Math.ceil(mx / stp) * stp;
  const GL = 32;
  const AXH = 16;
  const RT = 8;
  const top = 14;
  const bot = h - AXH;
  const plotW = w - GL - RT;
  const xi = (i: number) => GL + (plotW * (i + 0.5)) / Math.max(1, n);
  const yv = (v: number) => bot - ((bot - top) * v) / ymax;
  for (let k = 0; k <= Math.round(ymax / stp); k++) {
    const v = k * stp;
    const y = yv(v);
    S.push({ t: "l", x1: GL, x2: GL + plotW, y1: y, y2: y, cls: v === 0 ? "axl" : "hgrid" });
    S.push({ t: "x", x: GL - 5, y: y + 3.5, s: `${v}%`, a: "end", cls: "ax" });
  }
  const on = pts.map((p, i) => (p.inPeriod ? i : -1)).filter((i) => i >= 0);
  if (on.length && on.length < n) {
    const xa = GL + (plotW * on[0]) / n;
    const xb = GL + (plotW * (on[on.length - 1] + 1)) / n;
    S.push({ t: "r", x: xa + 2, y: top - 8, w: xb - xa - 4, h: bot - top + 8, rx: 4, cls: "band" });
  }
  if (med.value != null) {
    const ym = yv(med.value);
    S.push({ t: "l", x1: GL, x2: GL + plotW, y1: ym, y2: ym, cls: "ref" });
    S.push({ t: "x", x: GL + 4, y: ym - 4, s: `平时 ${Math.round(med.value)}%`, cls: "ph halo" });
  }
  if (n) S.push({ t: "p", d: "M" + pts.map((_, i) => `${xi(i).toFixed(1)},${yv(sh.value[i]).toFixed(1)}`).join(" L"), fill: "none", stroke: mix(props.color, 60), sw: 1.6, join: "round" });
  const hmax = Math.max(1, ...pts.map((p) => p.secs));
  const rad = (i: number) => 2.6 + 3.4 * Math.sqrt(pts[i].secs / hmax);
  pts.forEach((p, i) => {
    const x = xi(i);
    const y = yv(sh.value[i]);
    if (sh.value[i] <= 0) {
      S.push({ t: "c", cx: x, cy: y, r: 2.6, fill: "var(--card)", stroke: "var(--subtle-foreground)", sw: 1 });
      return;
    }
    if (p.inPeriod) {
      S.push({ t: "c", cx: x, cy: y, r: rad(i) + 0.8, fill: props.color, stroke: "var(--card)", sw: 1.5 });
      S.push({ t: "x", x, y: y - rad(i) - 6, s: `${Math.round(sh.value[i])}%`, a: "middle", cls: "val halo" });
    } else S.push({ t: "c", cx: x, cy: y, r: rad(i), fill: mix(props.color, dark.value ? 62 : 55) });
  });
  const oth = pts.map((p, i) => (!p.inPeriod && sh.value[i] > 0 ? i : -1)).filter((i) => i >= 0);
  if (oth.length) {
    const i = oth.reduce((a, b) => (sh.value[b] > sh.value[a] ? b : a));
    S.push({ t: "x", x: xi(i), y: yv(sh.value[i]) - rad(i) - 5, s: `${Math.round(sh.value[i])}%`, a: "middle", cls: "ph halo" });
  }
  pts.forEach((p, i) => {
    if (n <= 12 && (i % 2 === (n - 1) % 2 || p.inPeriod))
      S.push({ t: "x", x: xi(i), y: bot + 12, s: monthly.value ? `${Number(p.from.slice(5, 7))}月` : md(p.from), a: "middle", cls: "ax" + (p.inPeriod ? " b" : "") });
  });
  return { shapes: S, xi, slot: plotW / Math.max(1, n), GL };
}

const foot = computed<FootPart[]>(() => {
  const v = sh.value;
  if (!v.length) return [];
  const k = Math.min(4, v.length);
  const a4 = v.slice(0, k).reduce((a, b) => a + b, 0) / k;
  const b4 = v.slice(-k).reduce((a, b) => a + b, 0) / k;
  let trend = b4 > a4 * 1.4 + 1 ? "越用越多" : b4 < a4 / 1.4 - 1 ? "越用越少" : "比较稳";
  let zero = v.filter((x) => x <= 0).length;
  if (zero >= 3 && a4 <= 0.5) {
    trend = `停了 ${zero} ${U.value}后又${verb(props.kind)}起来`;
    zero = 0;
  }
  const out: FootPart[] = [`最近 ${k} ${U.value}平均 ${Math.round(b4)}%，最早 ${k} ${U.value} ${Math.round(a4)}% · `, { b: trend }];
  if (zero) out.push(` · ${zero} ${U.value}没开`);
  return out;
});
const desc = computed(() =>
  narrow.value
    ? `每${U.value === "周" ? "周" : "月"}占所有应用时间的几成 · 虚线 = 平时`
    : `每${U.value === "周" ? "周" : "月"}它占所有应用时间的比例 · 虚线 = 之前${verb(props.kind)}过的${U.value === "周" ? "周" : "月"}的中位 · 点越大${verb(props.kind)}得越久 · 深色 = ${periodShort(props.sel)}`,
);

function idxAt(L: L, x: number) {
  const i = Math.floor((x - L.GL) / L.slot);
  return i >= 0 && i < props.share.length ? i : -1;
}
function onMove(L: L, x: number, _y: number, ev: MouseEvent) {
  const i = idxAt(L, x);
  if (i < 0) return;
  const p = props.share[i];
  showTip(
    ev,
    tip(
      tipTitle(monthly.value ? `${p.from.slice(0, 4)} 年 ${Number(p.from.slice(5, 7))} 月` : `${md(p.from)}–${md(p.to)} 那周`),
      tipRow(props.color, "占电脑时间", `${Math.round(sh.value[i])}%`, { strong: true }),
      tipRow(null, "它", dur(p.secs)),
      tipRow(null, "所有应用", dur(p.all), { muted: true }),
      tipSub(monthly.value ? "点一下看这个月" : "点一下看这周"),
    ),
  );
}
function onTap(L: L, x: number) {
  const i = idxAt(L, x);
  if (i < 0) return;
  emit("drill", { period: monthly.value ? "month" : "week", date: props.share[i].from });
}
</script>

<template>
  <DCard :desc="desc" :foot="foot" :busy="busy">
    <template #title>
      <span>占电脑时间</span>
      <span class="hero">{{ Math.round(cur) }}%</span>
      <span v-if="med != null" class="chip" :class="{ up: cur > med * 1.3 }">平时 {{ Math.round(med) }}%</span>
    </template>
    <template #default="{ w, h }">
      <template v-for="L in [layout(w, h)]" :key="'l'">
        <Plot :w="w" :h="h" :shapes="L.shapes" pointer @move="(x, y, ev) => onMove(L, x, y, ev)" @tap="(x) => onTap(L, x)" />
      </template>
    </template>
  </DCard>
</template>
