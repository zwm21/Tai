<script setup lang="ts">
// 少用应用 c card 每一次是什么时候用的 (vA charts_a.py dots_all): every used hour since the first day as a dot (x = the
// day, y = the hour on a 6 → 6 axis, size = how long); the period's dots full colour on a shaded band; long stops as a
// dashed box "停了 88 天，到现在"; a margin histogram counts uses per clock hour.
import { computed } from "vue";
import type { DetailStop, HourCell } from "../../lib/api";
import { showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, periodShort, verb, weekday, ymdShort, type DetailKind } from "../../lib/detail";
import { parseYmd, rangeOf, today, ymd, type Sel } from "../../lib/time";
import DCard from "./DCard.vue";
import Plot from "./Plot.vue";
import { DAY, dark, mix, psp, type Drill, type FootPart, type Sh } from "./geo";

const props = defineProps<{ kind: DetailKind; sel: Sel; color: string; hours: HourCell[]; stops: DetailStop[]; day0: string; busy?: boolean }>();
const emit = defineEmits<{ drill: [d: Drill] }>();
const V = computed(() => verb(props.kind));
const per = computed(() => {
  const r = rangeOf(props.sel.period, props.sel.anchor, props.sel.end);
  return { a: ymd(r.start), b: ymd(r.end), s: r.start, e: r.end };
});
const byHour = computed(() => {
  const c = new Array(24).fill(0) as number[];
  for (const x of props.hours) c[x.hour]++;
  return c;
});
const pk = computed(() => byHour.value.reduce((bi, v, i, a) => (v > a[bi] ? i : bi), 0));

interface L {
  shapes: Sh[];
  pts: { x: number; y: number; c: HourCell }[];
}
function layout(w: number, h: number): L {
  const S: Sh[] = [];
  const t0 = parseYmd(props.day0 || ymd(today()));
  const t1 = new Date(today().getTime() + DAY);
  const span = Math.max(1, Math.round((t1.getTime() - t0.getTime()) / DAY));
  const GL = 40;
  const AXH = 16;
  const MW = 70;
  const plotW = w - GL - MW - 10;
  const top = 6;
  const bot = h - AXH;
  const xd = (d: Date, hh = 12) => GL + (plotW * ((d.getTime() - t0.getTime()) / DAY + hh / 24)) / span;
  const yh = (hh: number) => top + ((bot - top) * (((hh - 6 + 24) % 24) + 0.5)) / 24;
  for (const [hh, lb] of [
    [6, "6 点"],
    [12, "12 点"],
    [18, "18 点"],
    [0, "次日 0"],
  ] as [number, string][]) {
    const y = top + ((bot - top) * ((hh - 6 + 24) % 24)) / 24;
    S.push({ t: "l", x1: GL, x2: GL + plotW, y1: y, y2: y, cls: "hgrid" });
    S.push({ t: "x", x: GL - 5, y: y + 3.5, s: lb, a: "end", cls: "ax" });
  }
  const pa = per.value.s < t0 ? t0 : per.value.s;
  const pb = per.value.e > t1 ? t1 : per.value.e;
  const xa = xd(pa, 0);
  const xb = xd(pb, 24);
  if (xb > xa - 1) S.push({ t: "r", x: xa, y: top - 4, w: Math.max(3, xb - xa), h: bot - top + 4, rx: 1.5, cls: "band" });
  for (const st of props.stops) {
    const x0 = xd(parseYmd(st.from), 24);
    const gb = parseYmd(st.to);
    const x1 = xd(gb > t1 ? t1 : gb, 0);
    const ym = top + (bot - top) * 0.5;
    S.push({ t: "r", x: x0 + 3, y: ym - 11, w: Math.max(2, x1 - x0 - 6), h: 22, rx: 4, cls: "gapb" });
    if (x1 - x0 > 60) S.push({ t: "x", x: (x0 + x1) / 2, y: ym + 4, s: `停了 ${st.days - 1} 天` + (st.ongoing ? "，到现在" : ""), a: "middle", cls: "pk b" });
  }
  const mxv = Math.max(1, ...props.hours.map((x) => x.secs));
  const pts: L["pts"] = [];
  for (const c of props.hours) {
    const on = c.day >= per.value.a && c.day <= per.value.b;
    const r = 1.8 + 3.2 * Math.sqrt(Math.min(1, c.secs / Math.max(60, mxv)));
    const x = xd(parseYmd(c.day), c.hour);
    const y = yh(c.hour);
    pts.push({ x, y, c });
    S.push(on ? { t: "c", cx: x, cy: y, r: r + 0.6, fill: props.color, stroke: "var(--card)", sw: 1 } : { t: "c", cx: x, cy: y, r, fill: mix(props.color, dark.value ? 50 : 42) });
  }
  // margin: uses per clock hour
  const cm = Math.max(1, ...byHour.value);
  const mx0 = GL + plotW + 14;
  for (let hh = 0; hh < 24; hh++) {
    const ww = ((MW - 22) * byHour.value[hh]) / cm;
    if (ww) S.push({ t: "r", x: mx0, y: yh(hh) - (bot - top) / 48 + 0.8, w: ww, h: (bot - top) / 24 - 1.6, rx: 1.5, cls: "marg" });
  }
  S.push({ t: "x", x: mx0 + (MW - 22) + 3, y: yh(pk.value) + 3.5, s: String(byHour.value[pk.value]), cls: "ph" });
  S.push({ t: "x", x: mx0, y: h - 3, s: "每个钟点几次", cls: "ph" });
  // x axis: quarters, years bold
  for (let y = t0.getFullYear(); new Date(y, 0, 1) < t1; y++)
    for (const m of [1, 4, 7, 10]) {
      const d = new Date(y, m - 1, 1);
      if (d < t0 || d >= t1) continue;
      const x = xd(d, 0);
      S.push({ t: "l", x1: x, x2: x, y1: bot, y2: bot + 4, cls: "axl" });
      S.push({ t: "x", x, y: bot + 13, s: m === 1 ? String(y) : `${m}月`, a: "middle", cls: m === 1 ? "ax b" : "ax" });
    }
  return { shapes: S, pts };
}

const foot = computed<FootPart[]>(() => {
  const hs = props.hours;
  if (!hs.length) return [`还没${V.value}过`];
  const big = hs.reduce((a, b) => (b.secs > a.secs ? b : a));
  const nper = hs.filter((c) => c.day >= per.value.a && c.day <= per.value.b).length;
  return [`${hs.length} 个小时里${V.value}过 · ${psp(props.sel)}${nper} 次 · 最久一次 ${ymdShort(big.day)} ${big.hour} 点，${dur(big.secs)} · 多在 ${pk.value} 点`];
});

function near(L: L, x: number, y: number) {
  let best: L["pts"][number] | null = null;
  let bd = 64;
  for (const p of L.pts) {
    const d = (p.x - x) ** 2 + (p.y - y) ** 2;
    if (d < bd) {
      bd = d;
      best = p;
    }
  }
  return best;
}
function onMove(L: L, x: number, y: number, ev: MouseEvent) {
  const p = near(L, x, y);
  if (!p) return;
  showTip(ev, tip(tipTitle(`${ymdShort(p.c.day)} ${weekday(p.c.day)} ${p.c.hour}:00`), tipRow(props.color, `${V.value}了`, dur(p.c.secs), { strong: true }), tipSub("点一下看这天")));
}
function onTap(L: L, x: number, y: number) {
  const p = near(L, x, y);
  if (p) emit("drill", { period: "day", date: p.c.day });
}
</script>

<template>
  <DCard :desc="`从第一次${V}到现在，每个${V}过的小时 · 点越大${V}得越久 · 深色 = ${periodShort(sel)}`" :foot="foot" :busy="busy">
    <template #title>每一次是什么时候{{ V }}的</template>
    <template #default="{ w, h }">
      <template v-for="L in [layout(w, h)]" :key="'l'">
        <Plot :w="w" :h="h" :shapes="L.shapes" pointer @move="(x, y, ev) => onMove(L, x, y, ev)" @tap="(x, y) => onTap(L, x, y)" />
      </template>
    </template>
  </DCard>
</template>
