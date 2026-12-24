<script setup lang="ts">
// The column chart of 1.x (Charts, type Column), drawn with its numbers.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { t } from "../../i18n";
import type { Series } from "../data";
import { dur } from "../text";
import Empty from "./Empty.vue";
import Img from "./Img.vue";
import { LINE, textWidth } from "./measure";

const props = withDefaults(
  defineProps<{
    /** null: still being read. */
    series: Series[] | null;
    /** Names below the columns. */
    names: string[];
    height: number;
    /** Highest value of the axis; 0 = the highest column. */
    max?: number;
    stack?: boolean;
    legend?: boolean;
    total?: boolean;
    pick?: boolean;
  }>(),
  { max: 0 },
);
const chosen = defineModel<number>("chosen", { default: -1 });

const area = ref<HTMLElement>();
const size = ref({ w: 0, h: 0 });
let look: ResizeObserver | undefined;
function measure() {
  const r = area.value?.getBoundingClientRect();
  if (r?.width) size.value = { w: r.width, h: r.height };
}
onMounted(() => {
  measure();
  look = new ResizeObserver(measure);
  look.observe(area.value!);
});
onBeforeUnmount(() => look?.disconnect());

const [NAME, TOP] = [30, 5];
const list = computed(() => props.series ?? []);
const n = computed(() => props.names.length);
const sums = computed(() => props.names.map((_, i) => list.value.reduce((a, s) => a + (s.values[i] ?? 0), 0)));
const top = computed(() => props.max || (props.stack ? Math.max(0, ...sums.value) : Math.max(0, ...list.value.flatMap((s) => s.values))) || 10);
const plot = computed(() => Math.max(0, size.value.h - NAME - TOP));
const step = computed(() => size.value.w / n.value);
const gap = computed(() => (n.value <= 7 ? 25 : n.value <= 12 ? 15 : n.value >= 20 ? 2 : 5));
const bars = computed(() => {
  const out: { x: number; y: number; w: number; h: number; c: string }[] = [];
  const [w, bottom] = [Math.max(1, step.value - gap.value * 2), size.value.h - NAME];
  for (let i = 0; i < n.value; i++) {
    const col = list.value.filter((s) => s.values[i] > 0).map((s) => ({ h: (s.values[i] / top.value) * plot.value, c: s.color || "var(--o-theme)" }));
    if (!props.stack) col.sort((a, b) => b.h - a.h);
    let up = 0;
    for (const b of col) {
      out.push({ x: i * step.value + gap.value, y: bottom - up - b.h, w, h: b.h, c: b.c });
      if (props.stack) up += b.h;
    }
  }
  return out;
});
/** Highest, half and mean: a dashed line and its value at the right. */
const lines = computed(() => {
  const avg = sums.value.reduce((a, b) => a + b, 0) / Math.max(1, n.value);
  const up = (avg / top.value) * plot.value;
  const row = (v: number, line: number, y: number, tip: string, mean = false) => {
    const text = dur(v);
    return { text, tip, mean, line, y, x2: size.value.w - TOP - textWidth(text) };
  };
  const half = plot.value / 2 + TOP;
  return [
    row(top.value, TOP, TOP - LINE / 2, t("simple.axis.max")),
    row(top.value / 2, half, half - LINE / 2, t("simple.axis.mid")),
    row(avg, plot.value - up + TOP + 1, size.value.h - (up + NAME - LINE / 2) - LINE, t("simple.axis.avg"), true),
  ];
});
const labels = computed(() => list.value.map((s) => ({ ...s, sum: s.values.reduce((a, b) => a + b, 0) })).sort((a, b) => b.sum - a.sum));

const over = ref(-1);
const pop = ref<HTMLElement>();
const rows = computed(() => (over.value < 0 ? [] : list.value.map((s) => ({ s, v: s.values[over.value] })).filter((r) => r.v > 0).sort((a, b) => b.v - a.v)));
const at = ref<{ left: number; top: number } | null>(null);
function enter(e: MouseEvent, i: number) {
  over.value = i;
  at.value = null;
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  requestAnimationFrame(() => {
    const b = pop.value;
    if (b) at.value = { left: Math.max(4, Math.min(r.left - 17.5 + r.width / 2, innerWidth - b.offsetWidth - 4)), top: Math.max(4, r.top - b.offsetHeight) };
  });
}
</script>

<template>
  <div class="o-chart" data-c="Charts" :style="{ height: `${height}px` }">
    <div v-if="total" class="total">
      <span>{{ t("simple.total") }}</span>
      <b>{{ dur(sums.reduce((a, b) => a + b, 0)) }}</b>
    </div>
    <div class="plot">
      <div ref="area" class="area">
        <Empty v-if="series && !series.length" />
        <template v-else-if="series">
          <svg :width="size.w" :height="size.h">
            <rect v-for="(b, i) in bars" :key="i" :x="b.x" :y="b.y" :width="b.w" :height="b.h" :rx="stack ? 0 : Math.min(4, b.h / 2)" :style="{ fill: b.c }" />
          </svg>
          <span v-for="(s, i) in names" :key="i" class="name" :style="{ left: `${i * step}px`, width: `${step}px` }">{{ s }}</span>
          <div
            v-for="(_, i) in names"
            :key="`c${i}`"
            class="col"
            :class="{ on: pick && i === chosen, hot: i === over }"
            :style="{ left: `${i * step}px`, width: `${step}px`, height: `${plot}px` }"
            @mouseenter="enter($event, i)"
            @mouseleave="over = -1"
            @mousedown.left="pick && (chosen = i)"
          />
          <svg class="lines" :width="size.w" :height="size.h"><line v-for="l in lines" :key="l.tip" x1="5" :x2="l.x2" :y1="l.line" :y2="l.line" stroke-dasharray="2 5" :class="{ mean: l.mean }" /></svg>
          <span v-for="l in lines" :key="`t${l.tip}`" class="axis" :class="{ mean: l.mean }" :title="l.tip" :style="{ top: `${l.y}px` }">{{ l.text }}</span>
        </template>
      </div>
    </div>
    <div v-if="legend && list.length" class="legend">
      <span v-for="(s, i) in labels" :key="i"><i :style="{ background: s.color || 'transparent' }" /><Img :file="s.icon" /><b>{{ s.name }}</b><em>{{ dur(s.sum) }}</em></span>
    </div>
    <Teleport defer to="#t1-pop">
      <div v-if="rows.length" ref="pop" class="o-tip" :style="at ? { left: `${at.left}px`, top: `${at.top}px` } : { visibility: 'hidden' }">
        <div v-for="(r, i) in rows" :key="i"><i v-if="r.s.color" :style="{ background: r.s.color }" /><b v-if="r.s.name">{{ r.s.name }}</b><em>{{ dur(r.v) }}</em></div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.o-chart {
  display: flex;
  flex-direction: column;
}
.total {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 14px;
  color: var(--o-sub);
}
.total b {
  font-size: 20px;
  font-weight: 400;
  color: var(--o-default);
}
.plot {
  flex: 1;
  min-height: 0;
  margin-top: 20px;
  border: solid var(--o-axis);
  border-width: 0 0 1px 1px;
}
.area {
  position: relative;
  height: 100%;
}
svg {
  position: absolute;
  inset: 0;
  overflow: visible;
}
.lines {
  pointer-events: none;
}
line {
  stroke: #cccccc;
}
line.mean {
  stroke: var(--o-theme);
}
.name {
  position: absolute;
  bottom: 5px;
  text-align: center;
  white-space: nowrap;
  color: #8a8a8a;
}
.col {
  position: absolute;
  top: 5px;
}
.col.hot {
  background: rgb(from var(--o-theme) r g b / 0.05);
}
.col.on {
  background: rgb(from var(--o-theme) r g b / 0.1);
}
.axis {
  position: absolute;
  right: 0;
  white-space: nowrap;
  color: #cccccc;
}
.axis.mean {
  color: var(--o-theme);
}
.legend {
  display: flex;
  flex-wrap: wrap;
  flex: none;
  margin-top: 5px;
}
.legend > span {
  display: flex;
  align-items: center;
  margin-right: 14px;
  padding: 2px;
}
.legend > span > i {
  width: 12px;
  height: 12px;
  margin-right: 5px;
  border-radius: 4px;
}
.legend b {
  margin: 0 5px;
  font-size: 14px;
  font-weight: 400;
  color: var(--o-default);
}
em {
  font-style: normal;
  color: var(--o-sub);
}
.o-tip {
  position: fixed;
  z-index: 40;
  padding: 10px;
  border-radius: 12px;
  background: var(--o-pop);
  box-shadow: 0 0 10px rgb(128 128 128 / 0.1);
  pointer-events: none;
}
.o-tip::after {
  content: "";
  position: absolute;
  left: 10px;
  bottom: -7px;
  border: 7.5px solid transparent;
  border-bottom: 0;
  border-top: 7.5px solid var(--o-pop);
}
.o-tip div {
  display: flex;
  align-items: center;
  padding: 2px;
  white-space: nowrap;
}
.o-tip i {
  width: 10px;
  height: 10px;
  margin-right: 5px;
  border-radius: 4px;
}
.o-tip em {
  margin-left: 5px;
}
.o-tip b {
  font-weight: 400;
  color: var(--o-default);
}
</style>
