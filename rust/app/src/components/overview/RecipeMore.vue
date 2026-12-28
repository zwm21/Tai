<script setup lang="ts">
// The forms of a recipe beyond bars, lines and tables (RecipeChart.vue): comparisons with before, distributions, parts
// within parts, patterns of the day. ECharts where it has the chart, else plain SVG / HTML in the colours of the theme.
import { computed } from "vue";
import { t as tx, tn } from "../../i18n";
import { compactNum, hourNum, num } from "../../i18n/fmt";
import { alpha, cssColor, durAxis, durShort, hideTip, iconRich, iconRichText, mixColor, monotonePath, onColor, showTip, tip, tipIconTitle, tipRow, tipTitle, tokens, valueAxis, ANIM, TICK_FS } from "../../lib/charts";
import { corner } from "../../lib/corners";
import { dayStart } from "../../lib/dayStart";
import { dur } from "../../lib/time";
import { HOUR, spanOf as timeSpan, stampOf } from "../../lib/timeline";
import AppIcon from "../AppIcon.vue";
import Chart from "../Chart.vue";
import { RadarChart, RadialBar, ScatterChart, TreemapChart } from "../charts";
import AppBump from "./AppBump.vue";
import { across, isTime, type Entry, type Recipe, type Result } from "./recipe";

const props = defineProps<{ recipe: Recipe; result: Result; w: number; h: number }>();
const emit = defineEmits<{ open: [to: string] }>();
const f = computed(() => props.recipe.form);
const keys = computed(() => props.result.keys);
const series = computed(() => props.result.series);
const text = (v: number, count = props.result.count) => (count ? num(Math.round(v)) : dur(v, true));
const go = (e?: Entry) => e?.link && emit("open", e.link);
const small = computed(() => props.h < 100 || props.w < 170);
const total = computed(() => list.value.reduce((a, x) => a + x.v, 0));
const share = (v: number, of: number) => `${of ? Math.round((v / of) * 1000) / 10 : 0}%`;

/** One value per entry. */
const list = computed(() => keys.value.map((e, i) => ({ e, v: series.value[0]?.values[i] ?? 0, was: series.value.find((s) => s.dashed)?.values[i] ?? 0 })).filter((x) => x.v > 0 || x.was > 0));
/** Two parts as lines of one chart each: `cols` go across. */
const grid = computed(() => {
  const own = across(props.recipe) === props.recipe.by;
  const [cols, rows] = own ? [keys.value, series.value as Entry[]] : [series.value as Entry[], keys.value];
  const lines = rows.map((e, r) => ({ e, v: cols.map((_, c) => (own ? series.value[r].values[c] : series.value[c].values[r])) }));
  return { cols, rows: isTime(own ? props.recipe.split : props.recipe.by) ? lines : lines.filter((l) => l.v.some((v) => v > 0)) };
});
const top = computed(() => Math.max(1, ...grid.value.rows.flatMap((r) => r.v)));
const at = (n: number, i: number) => (n === 24 ? i % 6 === 0 : i % Math.max(1, Math.ceil(n / Math.max(2, Math.floor(props.w / 70)))) === 0);
function say(ev: MouseEvent, e: Entry, col: Entry | null, v: number, of = 0) {
  showTip(ev, tip(e.icon !== undefined ? tipIconTitle(e.name, e.icon, e.kind) : tipTitle(e.long), tipRow(e.icon === undefined ? e.color : null, col?.long ?? tx(props.result.count ? "bd.now" : "common.duration"), text(v)), of ? tipRow(null, tx("common.share"), share(v, of), { muted: true }) : ""));
}

// ------------------------------------------------------------------ now and before
const rowsFit = computed(() => Math.max(1, Math.floor((props.h + 4) / 24)));
const two = computed(() => {
  const l = list.value.slice(0, rowsFit.value);
  const d = Math.max(1, ...l.map((x) => Math.abs(x.v - x.was)));
  const m = Math.max(1, ...l.flatMap((x) => [x.v, x.was]));
  return l.map((x) => ({ ...x, d: x.v - x.was, part: Math.abs(x.v - x.was) / d, a: x.v / m, b: x.was / m }));
});
function sayTwo(ev: MouseEvent, e: Entry, v: number, was: number) {
  const d = v - was;
  showTip(ev, tip(e.icon !== undefined ? tipIconTitle(e.name, e.icon, e.kind) : tipTitle(e.long), tipRow(null, tx("bd.now"), text(v)), tipRow(null, tx("bd.before"), text(was)), tipRow(null, tx("bd.form.change"), `${d < 0 ? "−" : "+"}${text(Math.abs(d))}`, { strong: true })));
}

// ------------------------------------------------------------------ ECharts: change over time, box, distribution, pareto, parts within parts
const names = (l: Entry[], side: boolean, time: boolean) => {
  const t = tokens();
  return { type: "category", data: l.map((k) => k.name), inverse: side, axisLine: { show: false }, axisTick: { show: false }, axisLabel: { color: t.muted, fontSize: TICK_FS, margin: 6, hideOverlap: true, ...(side ? { width: Math.min(110, props.w * 0.32), overflow: "truncate", interval: 0 } : time ? { interval: (i: number) => at(l.length, i) } : { interval: 0, width: props.w / l.length - 4, overflow: "truncate" }) } };
};
const values = (max: number, side: boolean, min = 0) => {
  const a = durAxis(Math.max(60, max), side ? Math.max(2, Math.floor(props.w / 110)) : props.h < 110 ? 2 : 3);
  const base = props.result.count ? { type: "value", minInterval: 1, splitNumber: 3, axisLabel: { formatter: (v: number) => compactNum(v) } } : min < 0 ? { type: "value", interval: a.interval, min: -Math.ceil(-min / a.interval) * a.interval, max: Math.ceil(max / a.interval) * a.interval, axisLabel: { formatter: (v: number) => (v < 0 ? `−${a.axisLabel.formatter(-v)}` : a.axisLabel.formatter(v)) } } : a;
  return side ? { ...valueAxis(base as object), position: "bottom" } : valueAxis(base as object);
};
const GRID = { left: 2, right: 6, top: 8, bottom: 2, outerBoundsMode: "same", outerBoundsContain: "axisLabel" };
const quant = (l: number[], q: number) => {
  const i = (l.length - 1) * q;
  return l[Math.floor(i)] + (l[Math.ceil(i)] - l[Math.floor(i)]) * (i % 1);
};
/** Width of the steps of the distribution. */
const STEPS = [300, 600, 900, 1800, 3600, 7200, 10800, 14400, 21600];
const option = computed(() => {
  const t = tokens();
  const r4 = corner(4);
  const color = cssColor(series.value[0]?.color);
  if (f.value === "change") {
    const d = keys.value.map((_, i) => (series.value[0].values[i] ?? 0) - (series.value[1]?.values[i] ?? 0));
    const [lo, hi] = [Math.min(0, ...d), Math.max(0, ...d)];
    return {
      grid: GRID,
      xAxis: names(keys.value, false, true),
      yAxis: values(Math.max(hi, -lo / 3), false, Math.min(lo, -hi / 3)),
      tooltip: { trigger: "axis", axisPointer: { type: "shadow", shadowStyle: { color: t.cursor, opacity: 1 }, z: 0 }, formatter: (p: any) => { const i = p[0]?.dataIndex ?? 0; return tip(tipTitle(keys.value[i].long), tipRow(null, tx("bd.now"), text(series.value[0].values[i])), tipRow(null, tx("bd.before"), text(series.value[1]?.values[i] ?? 0)), tipRow(null, tx("bd.form.change"), `${d[i] < 0 ? "−" : "+"}${text(Math.abs(d[i]))}`, { strong: true })); } },
      series: [{ id: "d", type: "bar", barMaxWidth: 30, barCategoryGap: "22%", data: d.map((v) => ({ value: v, itemStyle: { color: v < 0 ? t.other : color, borderRadius: v < 0 ? [0, 0, r4, r4] : [r4, r4, 0, 0] } })), animationDuration: ANIM.enter }],
    };
  }
  if (f.value === "box") {
    const time = isTime(props.recipe.by);
    const side = !time;
    const l = keys.value.map((e, i) => ({ e, s: [...(props.result.samples?.[i] ?? [])].sort((a, b) => a - b) })).filter((x) => time || x.s.length).slice(0, side ? Math.max(2, Math.floor((props.h - 20) / 18)) : 999);
    const box = l.map((x) => (x.s.length ? [0, 0.25, 0.5, 0.75, 1].map((q) => quant(x.s, q)) : []));
    const each = (props.w - 40) / l.length, thin = !side && each < 9;
    const [ax, vx] = [names(l.map((x) => x.e), side, time), values(Math.max(1, ...box.flat()), side)];
    return {
      grid: GRID,
      xAxis: side ? vx : ax,
      yAxis: side ? ax : vx,
      tooltip: { trigger: "item", formatter: (p: any) => { const x = l[p.dataIndex], b = box[p.dataIndex]; return !b?.length ? "" : tip(x.e.icon !== undefined ? tipIconTitle(x.e.name, x.e.icon, x.e.kind) : tipTitle(x.e.long), tipRow(null, tx("bd.median"), text(b[2]), { strong: true }), tipRow(null, tx("bd.middle"), `${text(b[1])} – ${text(b[3])}`), tipRow(null, tx("bd.form.box.all"), `${text(b[0])} – ${text(b[4])}`), tipRow(null, tx("bd.days"), num(x.s.length), { muted: true })); } },
      series: [{ id: "b", type: "boxplot", boxWidth: [2, Math.min(side ? 12 : 22, thin ? each - 1.5 : 99)], data: box.map((v, i) => { const c = side ? cssColor(l[i].e.color) : color; return v.length ? { value: v, e: l[i].e, itemStyle: { color: alpha(c, 0.28), borderColor: c, borderWidth: thin ? 1 : 1.5 } } : { value: [0, 0, 0, 0, 0], itemStyle: { opacity: 0 } }; }), emphasis: { scale: false, itemStyle: { borderWidth: 1.5, shadowBlur: 0, shadowOffsetX: 0, shadowOffsetY: 0 } }, animationDuration: ANIM.enter }],
    };
  }
  if (f.value === "hist") {
    const v = props.result.samples?.[0] ?? [];
    const max = Math.max(1, ...v);
    const most = Math.max(4, Math.min(16, Math.floor(props.w / 30)));
    const step = props.result.count ? ([1, 2, 5, 10, 20, 50, 100, 200, 500].find((s) => max / s <= most) ?? 1000) : (STEPS.find((s) => max / s <= most) ?? 28800);
    const first = Math.floor(Math.min(...v) / step);
    const n = Math.floor(max / step) - first + 1;
    const bins = Array.from({ length: n }, (_, i) => v.filter((x) => Math.floor(x / step) === first + i).length);
    const edge = (i: number) => (props.result.count || !(first + i) ? num((first + i) * step) : durShort((first + i) * step));
    const label = (i: number) => (props.result.count && step === 1 ? edge(i) : `${edge(i)} – ${props.result.count ? num((first + i + 1) * step - 1) : edge(i + 1)}`);
    return {
      grid: GRID,
      xAxis: { ...names([], false, true), data: bins.map((_, i) => edge(i)), axisLabel: { color: t.muted, fontSize: TICK_FS, margin: 6, interval: (i: number) => i % Math.max(1, Math.ceil((n * 38) / props.w)) === 0 } },
      yAxis: valueAxis({ type: "value", minInterval: 1, splitNumber: props.h < 110 ? 2 : 3, axisLabel: { formatter: (x: number) => compactNum(x) } }),
      tooltip: { trigger: "axis", axisPointer: { type: "shadow", shadowStyle: { color: t.cursor, opacity: 1 }, z: 0 }, formatter: (p: any) => tip(tipTitle(label(p[0].dataIndex)), tipRow(series.value[0].color, tx("bd.days"), num(bins[p[0].dataIndex]))) },
      series: [{ id: "h", type: "bar", barCategoryGap: "6%", itemStyle: { color, borderRadius: [r4, r4, 0, 0] }, data: bins, animationDuration: ANIM.enter }],
    };
  }
  if (f.value === "pareto") {
    let sum = 0;
    const cum = list.value.map((x) => ((sum += x.v) / total.value) * 100);
    const ax = names(list.value.map((x) => x.e), false, false);
    const each = (props.w - 60) / list.value.length, ic = Math.min(14, Math.floor(each - 2));
    const icons = { ...ax.axisLabel, width: undefined, margin: 5, hideOverlap: false, formatter: (_: string, i: number) => { const e = list.value[i].e; return e.icon === undefined ? "" : iconRichText(e.icon, e.name, `i${i}`); }, rich: Object.fromEntries(list.value.map((x, i) => [`i${i}`, iconRich(x.e.icon, ic, x.e.kind, x.e.name)])) };
    return {
      grid: { ...GRID, right: 2 },
      xAxis: { ...ax, axisLabel: list.value.some((x) => x.e.icon !== undefined) ? { ...icons, show: ic >= 8 } : { ...ax.axisLabel, show: each > 26 } },
      yAxis: [values(Math.max(...list.value.map((x) => x.v)), false), { ...valueAxis({ type: "value", min: 0, max: 100, interval: 50, axisLabel: { formatter: (v: number) => `${v}%` } }, { position: "right" }), splitLine: { show: false } }],
      tooltip: { trigger: "axis", axisPointer: { type: "shadow", shadowStyle: { color: t.cursor, opacity: 1 }, z: 0 }, formatter: (p: any) => { const i = p[0].dataIndex, x = list.value[i]; return tip(x.e.icon !== undefined ? tipIconTitle(x.e.name, x.e.icon, x.e.kind) : tipTitle(x.e.name), tipRow(x.e.color, tx("common.duration"), text(x.v)), tipRow(null, tx("bd.form.pareto"), `${Math.round(cum[i])}%`)); } },
      series: [
        { id: "v", type: "bar", barMaxWidth: 34, barCategoryGap: "18%", data: list.value.map((x) => ({ value: x.v, itemStyle: { color: cssColor(x.e.color), borderRadius: [r4, r4, 0, 0] } })), animationDuration: ANIM.enter },
        { id: "c", type: "line", yAxisIndex: 1, smooth: false, symbol: "circle", symbolSize: 5, showSymbol: true, lineStyle: { width: 1.5, color: t.muted }, itemStyle: { color: t.muted }, data: cum, z: 3 },
      ],
    };
  }
  // sunburst and sankey: the category in its colour, what is in it lighter
  const nest = props.result.nest ?? [];
  const sum = nest.reduce((a, c) => a + c.value, 0);
  const item = (e: Entry, v: number, of: number) => tip(e.icon !== undefined && !e.id.startsWith("rest") ? tipIconTitle(e.name, e.icon, e.kind) : tipTitle(e.name), tipRow(null, tx("common.duration"), text(v)), tipRow(null, tx("common.share"), share(v, of), { muted: true }));
  if (f.value === "sunburst") {
    const R = Math.min(props.w, props.h) / 2 - 2;
    return {
      tooltip: { trigger: "item", formatter: (p: any) => (p.data?.e ? item(p.data.e, p.value, sum) : "") },
      series: [{
        id: "s", type: "sunburst", radius: [R * 0.26, R], center: ["50%", "50%"], nodeClick: false, sort: undefined,
        itemStyle: { borderColor: t.card, borderWidth: 1.5 }, emphasis: { focus: "ancestor" }, animationDuration: ANIM.enter,
        levels: [{}, { r0: R * 0.26, r: R * 0.6, label: { rotate: "tangential", minAngle: 24 } }, { r0: R * 0.6, r: R, label: { rotate: "radial", minAngle: 9, align: "right", distance: 4 } }],
        label: { show: R > 74, fontSize: TICK_FS, overflow: "truncate", width: R * 0.34 },
        data: nest.map((c) => { const k = cssColor(c.cat.color); return { name: c.cat.name, e: c.cat, itemStyle: { color: k }, label: { color: onColor(k) }, children: c.items.map((x) => { const q = mixColor(k, t.card, 0.42); return { name: x.entry.name, e: x.entry, value: x.value, itemStyle: { color: q }, label: { color: onColor(q) } }; }) }; }),
      }],
    };
  }
  // no more items than have room for their names, the rest of each category together
  const room = Math.max(3, Math.floor(props.h / (small.value ? 9 : 18)) - 1);
  const big = new Set(nest.flatMap((c) => c.items.filter((x) => !x.entry.id.startsWith("rest")).map((x) => ({ k: `${c.cat.id}|${x.entry.id}`, v: x.value }))).sort((a, b) => b.v - a.v).slice(0, room).map((x) => x.k));
  const other = { id: "rest", name: tx("common.other"), long: tx("common.other"), color: t.other } as Entry;
  let others = 0;
  const nodes: object[] = [], links: object[] = [];
  const right = !small.value;
  for (const c of nest) {
    const k = cssColor(c.cat.color);
    nodes.push({ name: `c${c.cat.id}`, e: c.cat, itemStyle: { color: k }, label: { position: "right" } });
    const own = c.items.filter((x) => big.has(`${c.cat.id}|${x.entry.id}`));
    const rest = c.value - own.reduce((a, x) => a + x.value, 0);
    if (rest > c.value * 1e-6) {
      others += rest;
      links.push({ source: `c${c.cat.id}`, target: "rest", value: rest, e: { ...other, name: `${c.cat.name} · ${other.name}` }, lineStyle: { color: k, opacity: 0.22 } });
    }
    for (const x of own) {
      nodes.push({ name: `i${c.cat.id}|${x.entry.id}`, e: x.entry, itemStyle: { color: cssColor(x.entry.color) } });
      links.push({ source: `c${c.cat.id}`, target: `i${c.cat.id}|${x.entry.id}`, value: x.value, e: x.entry, lineStyle: { color: k, opacity: 0.22 } });
    }
  }
  if (others) nodes.push({ name: "rest", e: other, itemStyle: { color: t.other } });
  return {
    tooltip: { trigger: "item", formatter: (p: any) => (p.data?.e ? item(p.data.e, p.value, sum) : "") },
    series: [{
      id: "f", type: "sankey", left: 0, top: 2, bottom: 2, right: right ? Math.min(140, props.w * 0.34) : 0, nodeWidth: 8, nodeGap: right ? 10 : 2, draggable: false, layoutIterations: 0,
      label: { show: right, color: t.fg, fontSize: 11, width: Math.min(132, props.w * 0.34 - 6), overflow: "truncate", formatter: (p: any) => p.data.e.name }, emphasis: { focus: "adjacency", lineStyle: { opacity: 0.45 } }, data: nodes, links, animationDuration: ANIM.enter,
    }],
  };
});
function onChart(e: { data: any; dataIndex: number }) {
  go(e.data?.e ?? (f.value === "pareto" ? list.value[e.dataIndex]?.e : undefined));
}

// ------------------------------------------------------------------ parts of a whole
/** A hundred squares, dealt out by the largest remainders. */
const waffle = computed(() => {
  const legend = props.w - props.h > 90;
  const [W, H] = [legend ? props.w - Math.min(150, props.w * 0.45) : props.w, legend ? props.h : Math.max(40, props.h - (props.h > 130 ? 34 : 0))];
  const [c] = [[10, 10], [20, 5], [25, 4], [5, 20]].sort((a, b) => Math.min(W / b[0], H / b[1]) - Math.min(W / a[0], H / a[1]))[0];
  const raw = list.value.map((x, i) => ({ ...x, i, p: (x.v / total.value) * 100 }));
  const n = raw.map((x) => Math.floor(x.p));
  for (const x of [...raw].sort((a, b) => (b.p % 1) - (a.p % 1)).slice(0, 100 - n.reduce((a, b) => a + b, 0))) n[x.i]++;
  const cell = Math.floor(Math.min(W / c, H / (100 / c)));
  return { cols: c, cell, legend, below: !legend && props.h > 130, lines: legend ? Math.floor((props.h + 4) / 20) : 99, cells: raw.flatMap((x) => Array.from({ length: n[x.i] }, () => x)), items: raw };
});
/** Circles side by side: each as near to the middle as it can, measured in the shape of the card. */
const bubbles = computed(() => {
  const out: { e: Entry; v: number; x: number; y: number; r: number }[] = [];
  const ratio = Math.max(0.4, Math.min(2.5, props.w / Math.max(1, props.h)));
  for (const { e, v } of [...list.value].sort((a, b) => b.v - a.v)) {
    const r = Math.sqrt(v);
    if (!out.length) out.push({ e, v, x: 0, y: 0, r });
    else {
      let best = { x: 0, y: 0, d: Infinity };
      const gap = out[0].r * 0.03;
      const free = (x: number, y: number) => out.every((o) => Math.hypot(o.x - x, o.y - y) >= o.r + r + gap - 1e-6);
      const see = (x: number, y: number) => { const d = (x / ratio) ** 2 + y ** 2; if (d < best.d && free(x, y)) best = { x, y, d }; };
      for (let i = 0; i < out.length; i++) {
        const a = out[i];
        for (let k = 0; k < 16; k++) see(a.x + (a.r + r + gap) * Math.cos((k * Math.PI) / 8), a.y + (a.r + r + gap) * Math.sin((k * Math.PI) / 8));
        for (let j = i + 1; j < out.length; j++) {
          const b = out[j], [ra, rb, d] = [a.r + r + gap, b.r + r + gap, Math.hypot(b.x - a.x, b.y - a.y)];
          if (d > ra + rb || !d) continue;
          const p = (ra * ra - rb * rb + d * d) / (2 * d), q = Math.sqrt(Math.max(0, ra * ra - p * p)), [ux, uy] = [(b.x - a.x) / d, (b.y - a.y) / d];
          see(a.x + ux * p - uy * q, a.y + uy * p + ux * q);
          see(a.x + ux * p + uy * q, a.y + uy * p - ux * q);
        }
      }
      out.push({ e, v, x: best.x, y: best.y, r });
    }
  }
  const [x0, x1, y0, y1] = [Math.min(...out.map((o) => o.x - o.r)), Math.max(...out.map((o) => o.x + o.r)), Math.min(...out.map((o) => o.y - o.r)), Math.max(...out.map((o) => o.y + o.r))];
  const k = Math.min(props.w / (x1 - x0), props.h / (y1 - y0));
  const [dx, dy] = [(props.w - (x1 - x0) * k) / 2, (props.h - (y1 - y0) * k) / 2];
  return out.map((o) => ({ e: o.e, v: o.v, r: o.r * k, x: dx + (o.x - x0) * k, y: dy + (o.y - y0) * k }));
});
function sayCat(ev: MouseEvent, c: NonNullable<Result["nest"]>[number]) {
  showTip(ev, tip(tipTitle(c.cat.name), tipRow(c.cat.color, tx("common.duration"), text(c.value), { strong: true }), ...c.items.slice(0, 6).map((x) => tipRow(null, x.entry.name, text(x.value), { icon: x.entry.icon, kind: x.entry.kind }))));
}
/** The categories as areas, what is in them inside. */
const areas = computed(() => {
  const nest = props.result.nest ?? [];
  const sum = nest.reduce((a, c) => a + c.value, 0) || 1;
  const box = { x: 0, y: 0, w: props.w + 6, h: props.h + 6 };
  const out: { c: (typeof nest)[number]; x: number; y: number; w: number; h: number }[] = [];
  let left = nest.map((c) => ({ c, a: (c.value / sum) * box.w * box.h }));
  while (left.length) {
    const wide = box.w >= box.h, len = wide ? box.h : box.w;
    let n = 1;
    const worst = (k: number) => { const s = left.slice(0, k).reduce((a, x) => a + x.a, 0), t = s / len; return Math.max(...left.slice(0, k).map((x) => Math.max(t / (x.a / t), x.a / t / t))); };
    while (n < left.length && worst(n + 1) <= worst(n)) n++;
    const row = left.slice(0, n), s = row.reduce((a, x) => a + x.a, 0), t = s / len;
    let p = 0;
    for (const x of row) {
      const q = x.a / t;
      out.push({ c: x.c, ...(wide ? { x: box.x, y: box.y + p, w: t - 6, h: q - 6 } : { x: box.x + p, y: box.y, w: q - 6, h: t - 6 }) });
      p += q;
    }
    if (wide) (box.x += t), (box.w -= t);
    else (box.y += t), (box.h -= t);
    left = left.slice(n);
  }
  return out.filter((a) => a.w > 3 && a.h > 3).map((a) => ({ ...a, name: a.h > 54 && a.w > 46, one: a.w < 46 || a.h < 24 }));
});

// ------------------------------------------------------------------ lines above each other
const LAB = computed(() => (small.value ? 0 : Math.min(104, props.w * 0.28)));
const TICK = 14;
const stream = computed(() => {
  const { cols, rows } = grid.value;
  const H = props.h - TICK - (legend.value.length ? 18 : 0);
  const sums = cols.map((_, c) => rows.reduce((a, r) => a + r.v[c], 0));
  const m = Math.max(1, ...sums);
  const x = (c: number) => (cols.length < 2 ? props.w / 2 : (c * props.w) / (cols.length - 1));
  const low = sums.map((s) => (H - (s / m) * H) / 2);
  return rows.map((r) => {
    const a = cols.map((_, c): [number, number] => [x(c), low[c]]);
    r.v.forEach((v, c) => (low[c] += (v / m) * H));
    const b = cols.map((_, c): [number, number] => [x(c), low[c]]);
    return { e: r.e, v: r.v, d: `${monotonePath(b)}L${monotonePath(a).slice(1).split("M")[0] && back(a)}Z` };
  });
});
/** The same curve from right to left. */
function back(p: [number, number][]) {
  const f = monotonePath(p).slice(1).split(/[C]/).map((s) => s.split(/[ ,]/).map(Number));
  let d = `${p[p.length - 1][0]},${p[p.length - 1][1]}`;
  if (f.length < 2) return p.slice().reverse().map((q) => q.join(",")).join("L");
  for (let i = f.length - 1; i > 0; i--) {
    const s = f[i], from = f[i - 1].slice(-2);
    d += `C${s[2]},${s[3]} ${s[0]},${s[1]} ${from[0]},${from[1]}`;
  }
  return d;
}
const colAt = (ev: MouseEvent, n: number, w: number, points = true) => { const q = (ev.offsetX - 0) / w; return Math.max(0, Math.min(n - 1, points ? Math.round(q * (n - 1)) : Math.floor(q * n))); };
const ridge = computed(() => {
  const { cols, rows: all } = grid.value;
  const fit = Math.max(2, Math.floor((props.h - TICK) / 18));
  const rows = all.slice(isTime(across(props.recipe) === props.recipe.by ? props.recipe.split : props.recipe.by) ? -fit : 0).slice(0, fit);
  const W = props.w - LAB.value, step = (props.h - TICK) / (rows.length + 0.7), high = step * 1.6;
  return { W, step, rows: rows.map((r, i) => {
    const y = (i + 1.7) * step - 1, m = Math.max(1, ...r.v);
    const p = r.v.map((v, c): [number, number] => [cols.length < 2 ? 0 : (c * W) / (cols.length - 1), y - (v / m) * (high - 3)]);
    const line = monotonePath(p);
    return { ...r, y, line, area: `${line}L${W},${y}L0,${y}Z` };
  }) };
});
/** As many columns as make the small charts largest. */
const multi = computed(() => {
  const n = Math.min(grid.value.rows.length, props.recipe.top || 12);
  const size = (c: number) => { const r = Math.ceil(n / c), w = (props.w - (c - 1) * 12) / c, h = (props.h - (r - 1) * 8) / r; return { c, r, w, h, s: Math.min(w / 1.9, h) }; };
  const all = Array.from({ length: n }, (_, i) => size(i + 1)).filter((x) => x.w >= 34 || x.c === 1);
  const best = all.filter((x) => x.h >= 28).sort((a, b) => b.s - a.s)[0] ?? all[all.length - 1] ?? size(1);
  const fit = best.h < 28 ? Math.max(1, best.c * Math.floor((props.h + 8) / 36)) : n;
  return { ...best, rows: grid.value.rows.slice(0, Math.min(n, fit)), high: Math.max(8, (best.h < 28 ? 28 : best.h) - 16) };
});
const dots = computed(() => {
  const { cols, rows: all } = grid.value;
  const time = isTime(across(props.recipe) === props.recipe.by ? props.recipe.split : props.recipe.by);
  const fit = Math.max(1, time && all.length <= 7 ? 7 : 0, Math.floor((props.h - TICK) / 13));
  const rows = all.slice(time ? -fit : 0).slice(0, fit);
  const lab = small.value ? 0 : Math.min(LAB.value, time ? 40 : 104);
  const sx = (props.w - lab) / cols.length, sy = (props.h - TICK) / rows.length;
  const m = Math.max(1, ...rows.flatMap((r) => r.v));
  return { rows, cols, lab, sx, sy, r: (v: number) => (v > 0 ? Math.max(0.8, Math.sqrt(v / m) * (Math.min(sx, sy) / 2 - 0.5)) : 0), time };
});
/** What the rows are: a time in one colour, all else in its own. */
const rowDim = computed(() => (across(props.recipe) === props.recipe.by ? props.recipe.split : props.recipe.by));
const tint = (e: Entry) => (isTime(rowDim.value) ? main.value : e.color);
const main = computed(() => (["web", "sites", "pages"].includes(props.recipe.data[0].m) ? "var(--web)" : "var(--primary)"));

// ------------------------------------------------------------------ the 24 hours as a clock: area = time
const dial = computed(() => {
  const S = Math.min(props.w, props.h - (legend.value.length ? 20 : 0)), R = S / 2 - (S > 110 ? 14 : 2), r0 = R * 0.24;
  const sums = keys.value.map((_, i) => series.value.filter((s) => !s.dashed).reduce((a, s) => a + s.values[i], 0));
  const m = Math.max(1, ...sums);
  const rad = (v: number) => Math.sqrt(r0 * r0 + (v / m) * (R * R - r0 * r0));
  const pt = (r: number, a: number) => `${(r * Math.sin(a)).toFixed(2)},${(-r * Math.cos(a)).toFixed(2)}`;
  const parts = keys.value.flatMap((k, i) => {
    const [a, b] = [((i + 0.06) / 24) * 2 * Math.PI, ((i + 0.94) / 24) * 2 * Math.PI];
    let v = 0;
    return series.value.filter((s) => !s.dashed && s.values[i] > 0).map((s) => {
      const [p, q] = [rad(v), rad((v += s.values[i]))];
      return { k, s, v: s.values[i], d: `M${pt(p, a)}L${pt(q, a)}A${q},${q} 0 0 1 ${pt(q, b)}L${pt(p, b)}A${p},${p} 0 0 0 ${pt(p, a)}Z` };
    });
  });
  return { R, r0, S, parts, labels: S > 110 ? [0, 6, 12, 18].map((h) => ({ h: hourNum(h), x: (R + 7) * Math.sin((h / 12) * Math.PI), y: -(R + 7) * Math.cos((h / 12) * Math.PI) + 3.5 })) : [] };
});

// ------------------------------------------------------------------ uses with their exact times
const gantt = computed(() => {
  const all = props.result.times ?? [];
  const from = (d: string) => stampOf(d) + dayStart.value * HOUR;
  const ends = all.flatMap((r) => r.uses.flatMap((u) => [(u.start - from(r.day)) / HOUR, (u.end - from(r.day)) / HOUR]));
  let [a, b] = [Math.max(0, Math.floor(Math.min(...ends))), Math.min(24, Math.ceil(Math.max(...ends)))];
  if (b - a < 6) [a, b] = [Math.max(0, Math.min(a, 18)), Math.max(6, b)];
  const fit = Math.max(1, Math.floor((props.h - TICK) / 15));
  const days = across(props.recipe) === "day";
  const rows = days ? all.slice(-fit) : all.slice(0, fit);
  const step = Math.max(1, Math.ceil((b - a) / Math.max(2, Math.floor((props.w - LAB.value) / 46))));
  return { rows: rows.map((r) => ({ ...r, from: from(r.day) + a * HOUR, to: from(r.day) + b * HOUR })), days, high: Math.min(24, (props.h - TICK) / rows.length), thick: Math.min(20, (props.h - TICK) / rows.length - 3), ticks: Array.from({ length: Math.floor((b - a) / step) + 1 }, (_, i) => ({ h: hourNum(a + i * step), at: (i * step) / (b - a) })) };
});
/** Each row in steps of 2 px, in the colour of what was in front longest in that time. */
const strips = computed(() => {
  const W = props.w - (small.value ? 0 : (gantt.value.days ? 34 : LAB.value - 6) + 6), n = Math.max(20, Math.floor(W / 2));
  return gantt.value.rows.map((r) => {
    const step = (r.to - r.from) / n;
    const best: ({ e: Entry; s: number } | undefined)[] = [];
    const secs = new Map<string, number>();
    for (const u of r.uses) {
      const e = props.result.who?.get(u.id);
      if (!e) continue;
      const [a, b] = [(u.start - r.from) / step, (u.end - r.from) / step];
      for (let i = Math.max(0, Math.floor(a)); i < Math.min(n, b); i++) {
        const k = `${i}|${e.id}`, s = (secs.get(k) ?? 0) + Math.min(b, i + 1) - Math.max(a, i);
        secs.set(k, s);
        if (!best[i] || s > best[i]!.s) best[i] = { e, s };
      }
    }
    const out: { e: Entry; x: number; w: number }[] = [];
    for (let i = 0; i < n; i++) {
      const b = best[i], last = out[out.length - 1];
      if (!b) continue;
      if (last?.e.id === b.e.id && last.x + last.w === i) last.w++;
      else out.push({ e: b.e, x: i, w: 1 });
    }
    return { n, out };
  });
});
/** The use under the mouse, or the nearest one within 3 px. */
function useAt(ev: MouseEvent, r: { uses: { id: number; start: number; end: number; used: number }[]; from: number; to: number }) {
  const b = (ev.currentTarget as Element).getBoundingClientRect();
  const at = r.from + ((ev.clientX - b.left) / b.width) * (r.to - r.from), near = (3 / b.width) * (r.to - r.from);
  const off = (u: { start: number; end: number }) => Math.max(u.start - at, at - u.end, 0);
  const u = r.uses.filter((x) => off(x) <= near).sort((x, y) => off(x) - off(y))[0];
  return u && { u, e: props.result.who?.get(u.id) };
}
function sayUse(ev: MouseEvent, r: Parameters<typeof useAt>[1]) {
  const x = useAt(ev, r);
  if (!x?.e) return hideTip();
  showTip(ev, tip(x.e.icon !== undefined ? tipIconTitle(x.e.name, x.e.icon, x.e.kind) : tipTitle(x.e.name), tipRow(null, timeSpan(x.u.start, x.u.end), durShort(x.u.used))));
}

const bump = computed(() => {
  const all = props.result.lanes ?? [];
  const cols = grid.value.cols, named = props.w > 250;
  const n = Math.max(2, Math.min(cols.length, 1 + Math.floor((props.w - 30 - (named ? Math.min(156, Math.max(112, props.w * 0.28)) : 22)) / 24)));
  const top = Math.max(2, Math.min(6, Math.floor((props.h - 23) / 15) - 1));
  const at = cols.length - n;
  const lanes = all.map((l) => ({ id: Number(l.entry.id), name: l.entry.name, icon: l.entry.icon, color: l.entry.color, ranks: l.ranks.slice(at), secs: l.values.slice(at) }))
    .filter((l) => l.ranks.some((r) => r !== null && r <= Math.min(5, top)))
    .sort((a, b) => b.secs.reduce((x, y) => x + y, 0) - a.secs.reduce((x, y) => x + y, 0));
  return { lanes: lanes.slice(0, top + 1), cols: cols.slice(at), top, named };
});

/** A chart of other things starts anew: ECharts would keep the old axis. */
const about = computed(() => [f.value, props.recipe.by, ...props.recipe.data.map((d) => d.m)].join());
const points = computed(() => {
  if (props.recipe.data.length > 1) return keys.value.map((k, i) => ({ id: k.id, name: k.long, x: series.value[0].values[i], y: series.value[1].values[i], color: main.value })).filter((p) => p.x > 0 || p.y > 0);
  return keys.value.map((k, i) => ({ id: k.id, name: k.name, x: props.result.used?.[i] ?? 0, y: (props.result.samples?.[i] ?? []).reduce((a, b) => a + b, 0) / Math.max(1, props.result.used?.[i] ?? 1), size: series.value[0].values[i], color: k.color })).filter((p) => p.x > 0);
});
/** The axes of the points: times as in the other charts, days up to all of them. */
function scale(i: 0 | 1): object {
  const max = Math.max(1, ...points.value.map((p) => (i ? p.y : p.x)));
  const count = props.recipe.data.length > 1 ? series.value[i].count : !i;
  if (!count) return durAxis(max, i ? (props.h < 110 ? 2 : 3) : Math.max(2, Math.floor(props.w / 90)));
  return { scale: false, min: 0, minInterval: 1, splitNumber: i ? (props.h < 110 ? 2 : 3) : Math.max(2, Math.floor(props.w / 80)), axisLabel: { formatter: (v: number) => num(v) } };
}
const legend = computed(() => (props.h > 120 && ["stream", "clock"].includes(f.value) && grid.value.rows.length > 1 && series.value.length > 1 ? series.value : []));
</script>

<template>
  <div class="rm" :class="`f-${f}`" @mouseleave="hideTip">
    <div v-if="(f === 'change' && !isTime(recipe.by)) || f === 'dumbbell'" class="rows">
      <div v-for="x in two" :key="x.e.id" class="row" :class="{ link: x.e.link }" @mousemove="sayTwo($event, x.e, x.v, x.was)" @click="go(x.e)">
        <span class="nm"><AppIcon v-if="x.e.icon !== undefined" :file="x.e.icon || undefined" :name="x.e.name" :size="14" :radius="3" /><i v-else :style="{ background: x.e.color }" /><span class="truncate">{{ x.e.name }}</span></span>
        <span v-if="f === 'change'" class="mid"><b :style="x.d < 0 ? { right: '50%', width: `${x.part * 50}%`, background: 'var(--chart-other)' } : { left: '50%', width: `${x.part * 50}%`, background: x.e.color }" /></span>
        <span v-else class="db"><u :style="{ left: `${Math.min(x.a, x.b) * 100}%`, width: `${Math.abs(x.a - x.b) * 100}%`, background: x.e.color }" /><s :style="{ left: `${x.b * 100}%` }" /><b :style="{ left: `${x.a * 100}%`, background: x.e.color }" /></span>
        <span v-if="w > 200" class="vl tnum">{{ f === "change" ? `${x.d < 0 ? "−" : "+"}${text(Math.abs(x.d))}` : text(x.v) }}</span>
      </div>
    </div>

    <Chart v-else-if="['change', 'box', 'hist', 'pareto', 'sunburst', 'sankey'].includes(f)" :key="about" class="grow" :option="option" height="100%" @click="onChart" />
    <AppBump v-else-if="f === 'bump'" :lanes="bump.lanes" :windows="bump.cols.map((c) => c.long)" :ticks="bump.cols.map((c) => c.name)" :top="bump.top" :names="bump.named" :live="result.open" @select="(id) => go(result.lanes?.find((l) => l.entry.id === String(id))?.entry)" />
    <ScatterChart v-else-if="f === 'scatter'" :key="about" :points="points" :x-label="recipe.data.length > 1 ? series[0].name : tx('bd.used')" :y-label="recipe.data.length > 1 ? series[1].name : tx('bd.perDay')" :x-format="(v: number) => (recipe.data.length > 1 ? text(v, series[0].count) : tn('bd.nDays', Math.round(v)))" :y-format="(v: number) => text(v, recipe.data.length > 1 ? series[1].count : false)" :label-top="recipe.data.length > 1 || w < 170 ? 0 : small ? 3 : 10" :x-axis="scale(0)" :y-axis="scale(1)" height="100%" @select="(id) => go(keys.find((k) => k.id === id))" />
    <RadarChart v-else-if="f === 'radar'" :axes="keys.map((k) => k.name)" :titles="keys.map((k) => k.long)" :series="series.map((s) => ({ key: s.id, name: s.name, values: s.values, color: s.color, dashed: s.dashed }))" :format="(v: number) => text(v)" :max="Math.max(1, ...series.flatMap((s) => s.values)) * 1.02" :radius="small ? '54%' : '74%'" :dots="!small" :legend="series.length > 1 && h > 130" height="100%" />
    <RadialBar v-else-if="f === 'radial'" :items="list.map((x) => ({ id: x.e.id, name: x.e.name, value: x.v, color: x.e.color }))" :max="small ? 3 : 6" :center-label="small ? '' : undefined" :size="Math.floor(Math.min(h, w > 230 && w > h ? w - 158 : w))" :thickness="13" :gap="3" :legend="w > 230 && w > h" :format="(v: number) => text(v)" @select="(id) => go(keys.find((k) => k.id === id))" />

    <div v-else-if="f === 'waffle'" class="wf" :class="{ below: !waffle.legend }">
      <div class="sq" :style="{ gridTemplateColumns: `repeat(${waffle.cols}, ${waffle.cell}px)`, gridAutoRows: `${waffle.cell}px` }"><i v-for="(x, i) in waffle.cells" :key="i" :style="{ background: x.e.color }" @mousemove="say($event, x.e, null, x.v, total)" @click="go(x.e)" /></div>
      <div v-if="waffle.legend || waffle.below" class="ls"><span v-for="x in waffle.items.slice(0, waffle.lines)" :key="x.e.id"><i :style="{ background: x.e.color }" /><span class="truncate">{{ x.e.name }}</span><em class="tnum">{{ Math.round(x.p) }}%</em></span></div>
    </div>

    <div v-else-if="f === 'bubble'" class="abs">
      <span v-for="b in bubbles" :key="b.e.id" class="bb" :class="{ link: b.e.link }" :style="{ left: `${b.x - b.r}px`, top: `${b.y - b.r}px`, width: `${b.r * 2}px`, height: `${b.r * 2}px`, '--c': b.e.color }" @mousemove="say($event, b.e, null, b.v, total)" @click="go(b.e)">
        <AppIcon v-if="b.e.icon !== undefined && b.r > 8" :file="b.e.icon || undefined" :name="b.e.name" :size="Math.round(Math.min(34, b.r * (b.r > 30 ? 0.62 : 1)))" :radius="4" />
        <template v-if="b.r > 30"><span class="truncate">{{ b.e.name }}</span><em class="tnum">{{ text(b.v) }}</em></template>
      </span>
    </div>

    <div v-else-if="f === 'tree'" class="abs">
      <div v-for="a in areas" :key="a.c.cat.id" class="ar" :class="{ one: a.one }" :style="{ left: `${a.x}px`, top: `${a.y}px`, width: `${a.w}px`, height: `${a.h}px`, '--c': a.c.cat.color }" @mousemove="a.one && sayCat($event, a.c)">
        <span v-if="a.name"><i :style="{ background: a.c.cat.color }" /><span class="truncate">{{ a.c.cat.name }}</span><em v-if="a.w > 110" class="tnum">{{ text(a.c.value) }}</em></span>
        <AppIcon v-if="a.one && a.w >= 20 && a.h >= 20 && a.c.items[0].entry.icon !== undefined" :file="a.c.items[0].entry.icon || undefined" :name="a.c.items[0].entry.name" :size="16" :radius="4" />
        <TreemapChart v-else-if="!a.one" class="grow" :items="a.c.items.map((x) => ({ id: x.entry.id, name: x.entry.name, value: x.value, color: x.entry.color, icon: x.entry.id.startsWith('rest') ? undefined : x.entry.icon, kind: x.entry.kind, label: text(x.value) }))" thin height="auto" @select="(id) => go(a.c.items.find((x) => x.entry.id === id)?.entry)" />
      </div>
    </div>

    <template v-else-if="f === 'stream' || f === 'ridge' || f === 'dots'">
      <svg v-if="f === 'stream'" class="grow" :viewBox="`0 0 ${w} ${h - (legend.length ? 16 : 0)}`" preserveAspectRatio="none">
        <path v-for="s in stream" :key="s.e.id" :d="s.d" :style="{ fill: s.e.color }" class="st" @mousemove="(ev) => { const c = colAt(ev, grid.cols.length, w); say(ev, s.e, grid.cols[c], s.v[c]); }" @click="go(s.e)" />
      </svg>
      <svg v-else-if="f === 'ridge'" class="grow">
        <g v-for="r in ridge.rows" :key="r.e.id" :transform="`translate(${LAB} 0)`" :style="{ color: tint(r.e) }" @mousemove="(ev) => { const c = Math.max(0, Math.min(grid.cols.length - 1, Math.round(((ev.offsetX - LAB) / ridge.W) * (grid.cols.length - 1)))); say(ev, r.e, grid.cols[c], r.v[c]); }" @click="go(r.e)">
          <path :d="r.area" class="ra" /><path :d="r.line" class="rl" />
        </g>
      </svg>
      <svg v-else class="grow">
        <template v-for="(r, i) in dots.rows" :key="r.e.id">
          <circle v-for="(v, c) in r.v" v-show="v > 0" :key="c" :cx="dots.lab + (c + 0.5) * dots.sx" :cy="(i + 0.5) * dots.sy" :r="dots.r(v)" :style="{ fill: tint(r.e) }" @mousemove="say($event, r.e, dots.cols[c], v)" @click="go(r.e)" />
        </template>
      </svg>
      <template v-if="f !== 'stream' && !small">
        <span v-for="(r, i) in f === 'ridge' ? ridge.rows : dots.rows" :key="'n' + r.e.id" class="side" :class="{ time: r.e.icon === undefined && isTime(rowDim) }" :style="{ top: `${f === 'ridge' ? (i + 1.7) * ridge.step - 16 : (i + 0.5) * dots.sy - 8}px`, width: `${(f === 'ridge' ? LAB : dots.lab) - 6}px` }"><AppIcon v-if="r.e.icon !== undefined" :file="r.e.icon || undefined" :name="r.e.name" :size="13" :radius="3" /><span class="truncate">{{ r.e.name }}</span></span>
      </template>
      <span class="ticks" :style="{ left: `${f === 'stream' ? 0 : f === 'ridge' ? LAB : dots.lab}px`, bottom: legend.length ? '16px' : 0 }"><span v-for="(c, i) in grid.cols" v-show="at(grid.cols.length, i)" :key="c.id" :style="{ left: `${f === 'dots' ? ((i + 0.5) / grid.cols.length) * 100 : grid.cols.length < 2 ? 0 : (i / (grid.cols.length - 1)) * 100}%` }" :class="{ first: i === 0 && (f !== 'dots' || dots.sx < 28) }">{{ c.name }}</span></span>
    </template>

    <div v-else-if="f === 'multi'" class="mu" :style="{ gridTemplateColumns: `repeat(${multi.c}, minmax(0, 1fr))` }">
      <div v-for="r in multi.rows" :key="r.e.id" :class="{ link: r.e.link }" @click="go(r.e)">
        <span class="nm"><AppIcon v-if="r.e.icon !== undefined" :file="r.e.icon || undefined" :name="r.e.name" :size="12" :radius="3" /><i v-else-if="!isTime(rowDim)" :style="{ background: r.e.color }" /><span class="truncate">{{ r.e.name }}</span></span>
        <svg :height="multi.high" width="100%" :viewBox="`0 0 ${r.v.length} 100`" preserveAspectRatio="none" @mousemove="(ev) => { const c = Math.max(0, Math.min(r.v.length - 1, Math.floor((ev.offsetX / multi.w) * r.v.length))); say(ev, r.e, grid.cols[c], r.v[c]); }">
          <rect x="0" y="0" :width="r.v.length" height="100" fill="transparent" />
          <rect v-for="(v, c) in r.v" :key="c" :x="c + 0.1" width="0.8" :y="100 - (v / top) * 100" :height="(v / top) * 100" :style="{ fill: tint(r.e) }" />
          <line x1="0" :x2="r.v.length" y1="100" y2="100" class="base" />
        </svg>
      </div>
    </div>

    <svg v-else-if="f === 'clock'" class="grow" :viewBox="`${-w / 2} ${-(h - (legend.length ? 16 : 0)) / 2} ${w} ${h - (legend.length ? 16 : 0)}`">
      <circle :r="dial.R" class="face" /><circle :r="dial.r0" class="hub" />
      <path v-for="(p, i) in dial.parts" :key="i" :d="p.d" :style="{ fill: series.length > 1 ? p.s.color : main }" @mousemove="say($event, series.length > 1 ? p.s : p.k, series.length > 1 ? p.k : null, p.v)" />
      <text v-for="l in dial.labels" :key="l.h" :x="l.x" :y="l.y" text-anchor="middle">{{ l.h }}</text>
    </svg>

    <div v-else-if="f === 'gantt'" class="ga">
      <div v-if="!gantt.rows.length" class="none">{{ tx("common.noRecords") }}</div>
      <div v-for="(r, i) in gantt.rows" :key="r.entry.id" class="gr" :style="{ height: `${gantt.high}px` }">
        <span v-if="!small" class="nm" :class="{ time: gantt.days }" :style="{ width: `${gantt.days ? 34 : LAB - 6}px` }"><AppIcon v-if="r.entry.icon !== undefined" :file="r.entry.icon || undefined" :name="r.entry.name" :size="13" :radius="3" /><span class="truncate">{{ r.entry.name }}</span></span>
        <svg class="grow strip" :height="gantt.thick" :viewBox="`0 0 ${strips[i].n} 1`" preserveAspectRatio="none" @mousemove="sayUse($event, r)" @click="go(useAt($event, r)?.e)"><rect v-for="p in strips[i].out" :key="p.x" :x="p.x" y="0" :width="p.w" height="1" :style="{ '--c': p.e.color }" /></svg>
      </div>
      <span class="ticks" :style="{ left: `${small ? 0 : gantt.days ? 40 : LAB}px`, bottom: 0 }"><span v-for="t in gantt.ticks" :key="t.at" :style="{ left: `${t.at * 100}%` }" :class="{ first: !t.at, last: t.at > 0.97 }">{{ t.h }}</span></span>
    </div>

    <div v-if="legend.length" class="kl"><span v-for="s in legend" :key="s.id"><AppIcon v-if="s.icon !== undefined" :file="s.icon || undefined" :name="s.name" :size="12" :radius="3" /><i v-else :style="{ background: s.color }" />{{ s.name }}</span></div>
  </div>
</template>

<style scoped>
.rm {
  position: relative;
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  font-size: 11px;
}
.grow {
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
}
svg {
  display: block;
  width: 100%;
  overflow: visible;
}
.link {
  cursor: pointer;
}
i {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
}
em {
  font-style: normal;
  color: var(--muted-foreground);
}
.nm {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}
.none {
  flex: 1;
  display: grid;
  place-items: center;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.rows {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 20px;
}
.row .nm {
  width: 32%;
  max-width: 130px;
}
.vl {
  width: 52px;
  text-align: right;
}
.mid,
.db {
  position: relative;
  flex: 1;
  height: 100%;
}
.mid::before {
  content: "";
  position: absolute;
  left: 50%;
  top: -2px;
  bottom: -2px;
  width: 1px;
  background: var(--border);
}
.mid b {
  position: absolute;
  top: 3px;
  bottom: 3px;
  border-radius: 3px;
}
.db {
  margin: 0 5px;
}
.db::before {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  top: 50%;
  height: 1px;
  background: var(--border);
}
.db u {
  position: absolute;
  top: calc(50% - 1.5px);
  height: 3px;
  opacity: 0.35;
}
.db b,
.db s {
  position: absolute;
  top: calc(50% - 5px);
  width: 10px;
  height: 10px;
  margin-left: -5px;
  box-sizing: border-box;
  border-radius: 50%;
}
.db s {
  background: var(--card);
  border: 2px solid color-mix(in oklab, var(--muted-foreground) 60%, var(--card));
}
.wf {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 14px;
}
.wf.below {
  flex-direction: column;
  gap: 8px;
}
.sq {
  display: grid;
  flex: none;
}
.sq i {
  width: auto;
  height: auto;
  margin: 1px;
}
.ls {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  max-height: 100%;
  overflow: hidden;
}
.below .ls {
  flex-flow: row wrap;
  gap: 2px 10px;
  max-height: 32px;
  justify-content: center;
}
.ls > span {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}
.abs {
  position: absolute;
  inset: 0;
}
.bb {
  position: absolute;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: color-mix(in oklab, var(--c) 18%, var(--card));
  overflow: hidden;
  line-height: 14px;
}
.bb:hover {
  background: color-mix(in oklab, var(--c) 30%, var(--card));
}
.bb .truncate {
  max-width: 82%;
  margin-top: 2px;
  font-weight: 500;
}
.ar {
  position: absolute;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.ar.one {
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  background: color-mix(in oklab, var(--c) 22%, var(--card));
}
.ar > span {
  flex: none;
  display: flex;
  align-items: center;
  gap: 5px;
  height: 15px;
  min-width: 0;
}
.st {
  stroke: var(--card);
  stroke-width: 1;
}
.ra {
  fill: color-mix(in oklab, currentColor 30%, var(--card));
}
.rl {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.5;
}
.side {
  position: absolute;
  left: 0;
  display: flex;
  align-items: center;
  gap: 5px;
  height: 16px;
  white-space: nowrap;
}
.side.time,
.gr > .time {
  font-size: 10px;
  color: var(--muted-foreground);
}
.ticks {
  position: absolute;
  right: 0;
  height: 12px;
  font-size: 10px;
  line-height: 12px;
  color: var(--muted-foreground);
  pointer-events: none;
}
.ticks span {
  position: absolute;
  transform: translateX(-50%);
  white-space: nowrap;
}
.ticks .first {
  transform: none;
}
.ticks .last {
  transform: translateX(-100%);
}
.f-ridge > svg,
.f-dots > svg,
.f-stream > svg {
  flex: 1 1 0;
}
.mu {
  flex: 1;
  display: grid;
  gap: 8px 12px;
  align-content: start;
  overflow: hidden;
}
.mu .nm {
  height: 15px;
  font-size: 10.5px;
}
.base {
  stroke: var(--border);
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
.face {
  fill: color-mix(in oklab, var(--foreground) 4%, transparent);
}
.hub {
  fill: var(--card);
}
text {
  font-size: 10px;
  fill: var(--muted-foreground);
}
.ga {
  position: relative;
  flex: 1;
  display: flex;
  flex-direction: column;
}
.gr {
  display: flex;
  align-items: center;
  gap: 6px;
}
.strip {
  border-radius: 3px;
  background: color-mix(in oklab, var(--foreground) 4%, transparent);
  overflow: hidden;
}
.strip rect {
  fill: color-mix(in oklab, var(--c) 72%, var(--card));
}
.rm :deep(.rb) {
  justify-content: center;
}
.rm :deep(.rb-lg) {
  max-width: 220px;
}
.kl {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  gap: 4px 10px;
  height: 14px;
  margin-top: 2px;
  overflow: hidden;
  font-size: 10px;
  line-height: 14px;
  color: var(--muted-foreground);
  white-space: nowrap;
}
.kl span {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
</style>
