<script setup lang="ts">
// Tiny SVG trend line (11 shadcn: 2px monotone line, FLAT light area fill, no gradient); the small last point is
// "now". No ECharts, no events. `fill` = height 100% of the parent (give the parent a definite height, e.g. a
// `flex: 1; min-height: 0` box; the svg is re-drawn at the measured size). `compare` = optional dashed muted series on the same scale (e.g. previous period). `smooth` (default true) uses monotone-x cubic interpolation. Colours are CSS
// expressions (default var(--primary)) so a palette re-roll re-themes it for free.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { monotonePath } from "../../lib/charts";

const props = withDefaults(
  defineProps<{
    values: number[];
    width?: number | string;
    height?: number;
    color?: string;
    area?: boolean;
    dot?: boolean;
    strokeWidth?: number;
    smooth?: boolean;
    /** Flat area fill opacity (default 0.2). */
    areaOpacity?: number;
    /** Fill the parent's height (ignores `height` once measured). */
    fill?: boolean;
    /** Dashed muted comparison series (same scale). */
    compare?: number[];
  }>(),
  { width: "100%", height: 30, color: "var(--primary)", area: true, dot: true, strokeWidth: 2, smooth: true, areaOpacity: 0.2, fill: false },
);

const root = ref<HTMLSpanElement>();
const measured = ref(0);
let ro: ResizeObserver | undefined;
onMounted(() => {
  const el = root.value;
  if (!props.fill || !el) return;
  ro = new ResizeObserver(() => (measured.value = Math.floor(el.clientHeight)));
  ro.observe(el);
  measured.value = Math.floor(el.clientHeight);
});
onBeforeUnmount(() => ro?.disconnect());
const H = computed(() => Math.max(4, props.fill && measured.value > 4 ? measured.value : props.height));
const flat = computed(() => props.values.length === 0 || props.values.every((v) => !(v > 0)));

const clean = (a: number[]) => a.map((x) => (Number.isFinite(x) ? Math.max(0, x) : 0));
const peak = computed(() => Math.max(...clean(props.values), ...(props.compare ? clean(props.compare) : [])) || 1);
function toPts(vals: number[]): number[][] {
  const v = clean(vals);
  const h = H.value;
  const y = (x: number) => 2 + (1 - x / peak.value) * (h - 4);
  if (v.length === 1) return [[0, y(v[0])], [100, y(v[0])]];
  return v.map((x, i) => [(i / (v.length - 1)) * 100, y(x)]);
}
const pts = computed(() => toPts(props.values));
const cmpLine = computed(() => (props.compare?.length ? monotonePath(toPts(props.compare) as [number, number][]) : ""));
const line = computed(() =>
  props.smooth
    ? monotonePath(pts.value as [number, number][])
    : pts.value.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(2)},${y.toFixed(2)}`).join(""),
);
const fillPath = computed(() => {
  const p = pts.value;
  if (!p.length) return "";
  return `${line.value}L${p[p.length - 1][0].toFixed(2)},${H.value}L${p[0][0].toFixed(2)},${H.value}Z`;
});
const last = computed(() => pts.value[pts.value.length - 1]);
const w = computed(() => (typeof props.width === "number" ? props.width + "px" : props.width));
</script>

<template>
  <span ref="root" class="spark" :class="{ fill }" :style="{ width: w, height: fill ? '100%' : H + 'px' }">
    <svg :viewBox="`0 0 100 ${H}`" preserveAspectRatio="none" :width="'100%'" :height="H" aria-hidden="true">
      <template v-if="flat">
        <line x1="0" x2="100" :y1="H - 0.5" :y2="H - 0.5" class="base" vector-effect="non-scaling-stroke" />
      </template>
      <template v-else>
        <path
          v-if="cmpLine"
          :d="cmpLine"
          class="cmp"
          fill="none"
          stroke-dasharray="3 3"
          vector-effect="non-scaling-stroke"
        />
        <path v-if="area" :d="fillPath" :style="{ fill: color, fillOpacity: areaOpacity }" stroke="none" />
        <path
          :d="line"
          :style="{ stroke: color, strokeWidth: Math.min(2.5, strokeWidth) }"
          fill="none"
          stroke-linejoin="round"
          stroke-linecap="round"
          vector-effect="non-scaling-stroke"
        />
      </template>
    </svg>
    <span
      v-if="dot && !flat && last"
      class="dot"
      :style="{ left: last[0] + '%', top: last[1] + 'px', background: color }"
    />
  </span>
</template>

<style scoped>
.spark {
  position: relative;
  display: block;
  min-width: 0;
  animation: spark-in 320ms ease-out both;
}
.spark.fill {
  min-height: 8px;
  overflow: hidden;
}
.spark svg {
  display: block;
  overflow: visible;
}
.cmp {
  stroke: var(--muted-foreground);
  stroke-width: 1.25;
  opacity: 0.6;
}
.base {
  stroke: var(--chart-grid);
  stroke-width: 1;
  stroke-dasharray: 3 3;
}
.dot {
  position: absolute;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  box-shadow: 0 0 0 1.5px var(--card);
  transform: translate(-50%, -50%);
  pointer-events: none;
}
@keyframes spark-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}
@media (prefers-reduced-motion: reduce) {
  .spark {
    animation: none;
  }
}
</style>
