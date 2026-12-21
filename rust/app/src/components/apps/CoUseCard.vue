<script setup lang="ts">
// 常一起用的 (design 14 §4, mock fgen.py arcs()): the 8 items with the most qualifying clock hours on a baseline
// (icon + their hours below), arcs between pairs = clock hours where both had ≥ 5 min (sites ≥ 3 min). Width 1.6–8 px
// on a √ scale; only the top 3 arcs carry a label (halo, collision skip); pairs < 15 % of the strongest are not drawn
// (max 10). Heights scale so the tallest apex sits ~16 px under the header. 日/周: arcs whose pair was also together in
// the period take the left node's icon colour, others ink 20 %; 月/年: the top 3 are coloured.
// Weak data (strongest < 12 h or < 3 drawable pairs): no arcs, the top 5 pairs as a plain list.
// Window §7.4: 日/周/自定义 ≤ 31 天 → 30 days (sites 60) to the period end; 月/年/长自定义 → the period.
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import AppIcon from "../AppIcon.vue";
import ChartShell from "./ChartShell.vue";
import { api, type CatalogKind } from "../../lib/api";
import { chartWindow, CO_USE_MIN_SECS } from "../../lib/catalog";
import { hideTip, showTip, tip, tipRow, tipTitle } from "../../lib/charts";
import { itemColor, MONO } from "../../lib/iconColor";
import type { Sel } from "../../lib/time";
import { ITEM_WORD, metaOf, openItem, periodFacts, textW, useChartData, windowWord, type Item } from "./chartData";

const props = withDefaults(
  defineProps<{
    kind: CatalogKind;
    sel: Sel;
    /** ⋯ 显示后台程序 / 显示本机地址. */
    showBackground?: boolean;
  }>(),
  { showBackground: false },
);
const router = useRouter();

const pf = computed(() => periodFacts(props.sel));
const winDays = computed(() => (props.kind === "site" ? 60 : 30));
const win = computed(() => chartWindow(props.sel, winDays.value));
const winWord = computed(() => windowWord(pf.value, winDays.value));
const minM = computed(() => Math.round(CO_USE_MIN_SECS[props.kind] / 60));

interface Node { item: Item; hours: number }
interface Pair { i: number; j: number; n: number; nin: number }
interface Data { nodes: Node[]; pairs: Pair[] }

const { data, loading } = useChartData<Data>(
  () => [props.kind, win.value.start, win.value.end, pf.value.start, pf.value.end, props.showBackground].join("|"),
  async () => {
    const w = win.value;
    const r = await api.coUse(props.kind, w.start, w.end, pf.value.start, pf.value.end, CO_USE_MIN_SECS[props.kind], 8, props.showBackground);
    const idx = new Map(r.nodes.map((n, i) => [n.id, i]));
    return {
      nodes: r.nodes.map((n) => ({ item: metaOf(props.kind, n.id, n.app, n.site), hours: n.hours })),
      pairs: r.pairs
        .map((p) => ({ i: idx.get(p.a) ?? -1, j: idx.get(p.b) ?? -1, n: p.hours, nin: p.hoursIn }))
        .filter((p) => p.i >= 0 && p.j >= 0)
        .map((p) => (p.i < p.j ? p : { ...p, i: p.j, j: p.i })),
    };
  },
  () => pf.value.live,
);

const pairsTop = computed(() => {
  const ps = data.value?.pairs ?? [];
  if (!ps.length) return [];
  const pmx = ps[0].n;
  return ps.filter((p) => p.n >= Math.max(2, pmx * 0.15)).slice(0, 10);
});
const weak = computed(() => {
  const ps = data.value?.pairs ?? [];
  return ps.length > 0 && (ps[0].n < 12 || pairsTop.value.length < 3);
});
const nameOf = (i: number) => data.value?.nodes[i]?.item.short ?? "";

const desc = computed(() => {
  const base = `${winWord.value}同一小时都开着（各 ≥${minM.value}m）`;
  if (weak.value || !data.value?.pairs.length) return base;
  return `${base} · ${pf.value.long ? "线越粗越常一起" : `彩色 = ${pf.value.word}也一起开着`}`;
});

const foot = computed(() => {
  const ps = data.value?.pairs ?? [];
  if (!ps.length) return "";
  const [a0, b0] = [nameOf(ps[0].i), nameOf(ps[0].j)];
  if (weak.value) return `最多：${a0} + ${b0}，${ps[0].n} 小时`;
  if (pf.value.long) return `${a0} 和 ${b0} 一起开了 ${ps[0].n} 小时`;
  const pp = ps.reduce((m, p) => (p.nin > m.nin ? p : m), ps[0]);
  return pp.nin > 0
    ? `${pf.value.word}最多：${nameOf(pp.i)} + ${nameOf(pp.j)}，${pp.nin} 小时`
    : `${pf.value.word}还没有一起开着的；平时最多：${a0} + ${b0}`;
});

const hoverNode = ref<number | null>(null);

function layout(pw: number, ph: number) {
  const d = data.value!;
  const nodes = d.nodes;
  const nn = nodes.length;
  const by = ph - 30;
  const sx = nn > 1 ? (pw - 20) / (nn - 1) : 0;
  const xn = (i: number) => (nn > 1 ? 10 + i * sx : pw / 2);
  const prs = pairsTop.value;
  const pmx = prs[0]?.n ?? 1;
  const hraw = (i: number, j: number) => Math.min(by - 22, ((xn(j) - xn(i)) / 2) * 0.95);
  const HMAX = by - 11 - 18;
  const HK = Math.max(1, Math.min(1.8, HMAX / Math.max(1e-6, ...prs.map((p) => hraw(p.i, p.j)))));
  const harc = (i: number, j: number) => Math.min(HMAX, hraw(i, j) * HK);
  const ranks = prs.map((p) => p.n).sort((a, b) => b - a);
  const third = ranks[Math.min(2, ranks.length - 1)] ?? 0;
  const colors = nodes.map((n, i) => itemColor(n.item.iconFile, n.item.cat, i, n.item.name));
  const arcs = [...prs]
    .sort((a, b) => a.n - b.n)
    .map((p) => {
      const xa = xn(p.i);
      const xb = xn(p.j);
      const h = harc(p.i, p.j);
      const on = pf.value.long ? p.n >= third : p.nin > 0;
      const y0 = by - 11;
      return {
        p,
        d: `M${xa.toFixed(1)},${y0.toFixed(1)} C${xa.toFixed(1)},${(y0 - h * 1.33).toFixed(1)} ${xb.toFixed(1)},${(y0 - h * 1.33).toFixed(1)} ${xb.toFixed(1)},${y0.toFixed(1)}`,
        sw: 1.6 + 6.4 * Math.sqrt(p.n / pmx),
        c: on ? colors[p.i] : MONO,
        op: on ? 0.72 : 0.2,
      };
    });
  const labels: { x: number; y: number; t: string }[] = [];
  const boxes: [number, number, number, number][] = [];
  for (const p of [...prs].sort((a, b) => b.n - a.n).slice(0, 3)) {
    const lx = (xn(p.i) + xn(p.j)) / 2;
    const ly = by - 11 - harc(p.i, p.j) - 5;
    const t = `${p.n}h`;
    const wv = textW(t, 10.5) + 4;
    const b: [number, number, number, number] = [lx - wv / 2, ly - 10, lx + wv / 2, ly + 2];
    if (boxes.some((o) => !(b[2] < o[0] || b[0] > o[2] || b[3] < o[1] || b[1] > o[3]))) continue;
    boxes.push(b);
    labels.push({ x: lx, y: ly, t });
  }
  return { by, xn, arcs, labels, nodes };
}

function arcTip(ev: MouseEvent, p: Pair) {
  const extra = pf.value.long ? null : `${pf.value.word} ${p.nin} 小时`;
  showTip(
    ev,
    tip(
      tipTitle(`${nameOf(p.i)} + ${nameOf(p.j)}`),
      tipRow(null, `一起开了（${winWord.value}）`, `${p.n} 小时`, { strong: true }),
      extra && tipRow(null, pf.value.word, `${p.nin} 小时`, { muted: true }),
    ),
  );
}
function nodeTip(ev: MouseEvent, i: number) {
  const n = data.value!.nodes[i];
  hoverNode.value = i;
  showTip(ev, tip(tipTitle(n.item.name), tipRow(null, `开着的小时（${winWord.value}）`, `${n.hours} 小时`, { strong: true })));
}
function nodeLeave() {
  hoverNode.value = null;
  hideTip();
}

/** Weak-data list: as many of the top 5 pairs as fit (28 px rows + the note). */
function listRows(ph: number) {
  const ps = data.value?.pairs ?? [];
  const fit = Math.max(1, Math.floor((ph - 6 - 24) / 30));
  return ps.slice(0, Math.min(5, fit));
}
const open = (it: Item) => openItem(router, it.kind, it.id, props.sel);
</script>

<template>
  <ChartShell title="常一起用的" :desc="desc" :foot="foot" :busy="loading">
    <template #default="{ w, h }">
      <template v-if="data">
        <div v-if="!data.pairs.length" class="empty">{{ winWord }}没有同时开着的{{ ITEM_WORD[kind] }}</div>
        <div v-else-if="weak" class="prs">
          <div v-for="p in listRows(h)" :key="p.i + '-' + p.j" class="pr">
            <button type="button" class="pn" @click="open(data.nodes[p.i].item)">
              <AppIcon :file="data.nodes[p.i].item.iconFile" :name="data.nodes[p.i].item.name" :size="16" :radius="kind === 'site' ? 8 : 3" />
              <span class="t">{{ data.nodes[p.i].item.short }}</span>
            </button>
            <span class="pl">+</span>
            <button type="button" class="pn" @click="open(data.nodes[p.j].item)">
              <AppIcon :file="data.nodes[p.j].item.iconFile" :name="data.nodes[p.j].item.name" :size="16" :radius="kind === 'site' ? 8 : 3" />
              <span class="t">{{ data.nodes[p.j].item.short }}</span>
            </button>
            <span class="sp" />
            <b>{{ p.n }}h</b>
          </div>
          <div class="prn">{{ ITEM_WORD[kind] }}之间很少同时开着，所以这里只列出来，不画弧线</div>
        </div>
        <template v-else>
          <template v-for="L in [layout(w, h)]" :key="'l'">
            <svg class="ar" :width="w" :height="h">
              <path
                v-for="a in L.arcs"
                :key="a.p.i + '-' + a.p.j"
                :d="a.d"
                fill="none"
                :stroke="a.c"
                :stroke-width="a.sw"
                :opacity="hoverNode === null ? a.op : hoverNode === a.p.i || hoverNode === a.p.j ? Math.max(a.op, 0.85) : 0.08"
                stroke-linecap="round"
                class="arc"
                @mousemove="arcTip($event, a.p)"
                @mouseleave="hideTip"
              />
              <text v-for="l in L.labels" :key="l.t + l.x" class="val halo" :x="l.x" :y="l.y" text-anchor="middle">{{ l.t }}</text>
              <text v-for="(n, i) in L.nodes" :key="'h' + n.item.id" class="val m" :x="L.xn(i)" :y="L.by + 22" text-anchor="middle">{{ n.hours }}h</text>
            </svg>
            <button
              v-for="(n, i) in L.nodes"
              :key="'n' + n.item.id"
              type="button"
              class="node"
              :style="{ left: L.xn(i) - 10 + 'px', top: L.by - 10 + 'px' }"
              @mousemove="nodeTip($event, i)"
              @mouseleave="nodeLeave"
              @click="open(n.item)"
            >
              <AppIcon :file="n.item.iconFile" :name="n.item.name" :size="16" :radius="kind === 'site' ? 8 : 3" />
            </button>
          </template>
        </template>
      </template>
    </template>
  </ChartShell>
</template>

<style scoped>
.ar {
  display: block;
  overflow: visible;
}
.arc {
  cursor: default;
  transition: opacity 120ms;
}
.node {
  position: absolute;
  width: 20px;
  height: 20px;
  display: grid;
  place-items: center;
  border-radius: 5px;
  cursor: pointer;
}
.node:hover {
  background: var(--hover);
}
.empty {
  height: 100%;
  display: grid;
  place-items: center;
  font-size: 12px;
  color: var(--muted-foreground);
}
text {
  font-family: var(--font);
}
.val {
  font-size: 10.5px;
  fill: var(--foreground);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  pointer-events: none;
}
.val.m {
  fill: var(--muted-foreground);
  font-weight: 500;
}
.halo {
  paint-order: stroke;
  stroke: var(--card);
  stroke-width: 3px;
  stroke-linejoin: round;
}
.prs {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-top: 6px;
}
.pr {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  font-size: 12px;
  border-bottom: 1px solid var(--border-soft);
  min-width: 0;
}
.pn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  cursor: pointer;
  color: var(--foreground);
}
.pn .t {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pn:hover .t {
  text-decoration: underline;
  text-underline-offset: 3px;
  text-decoration-color: color-mix(in oklab, var(--foreground) 60%, transparent);
}
.pl {
  color: var(--subtle-foreground);
}
.sp {
  flex: 1;
}
.pr b {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.prn {
  font-size: 11px;
  color: var(--subtle-foreground);
  margin-top: 8px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
