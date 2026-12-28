<script setup lang="ts">
// N 应用走势 · 近 8 周 (design/13 §8.3 N): a rank (bump) chart. 8 windows, one lane per app that reached the top 5 in
// any window (≤ 7 lanes), y = rank 1…6 with a muted "6+" floor band, 2px lines in icon colours, point size ∝ that
// window's hours (quiet). Right end: icon · name · hours of the last window; left end: rank numbers. Hovering a lane
// brings it to full strength and fades the rest to 30%. Pure SVG + HTML labels (icons), so it re-themes via CSS vars.
import { computed, ref } from "vue";
import { t as tx } from "../../i18n";
import AppIcon from "../AppIcon.vue";
import { hideTip, showTip, tip, tipIconTitle, tipRow, tipSub } from "../../lib/charts";
import { corner } from "../../lib/corners";
import { durShort } from "./fmt";
import { useSize } from "./useSize";

export interface BumpLane {
  id: number;
  name: string;
  /** undefined = a category: its colour */
  icon?: string;
  color: string;
  /** rank per window (1-based; > 6 lands on the floor band; null = not used) */
  ranks: (number | null)[];
  /** seconds per window */
  secs: number[];
}
const props = withDefaults(defineProps<{
  lanes: BumpLane[];
  /** window labels for the tooltip ("12/8–12/14") */
  windows: string[];
  /** x tick labels */
  ticks: string[];
  /** last window still running (hollow last point, "进行中") */
  live?: boolean;
  emptyText?: string;
  /** Ranks with a line of their own. */
  top?: number;
  /** Names and hours at the right end, else only the icons. */
  names?: boolean;
}>(), { top: 6, names: true });
const emit = defineEmits<{ select: [id: number] }>();

const box = ref<HTMLElement>();
const { w: W, h: H } = useSize(box);
const LEFT = 18;
const RIGHT = computed(() => (props.names ? Math.min(156, Math.max(112, W.value * 0.28)) : 22));
const TOP = 7;
const BOTTOM = 16;
const ROWS = computed(() => props.top + 1); // ranks 1..6 + floor
const n = computed(() => props.windows.length);
const x = (i: number) => LEFT + 6 + (i * (W.value - LEFT - RIGHT.value - 12)) / Math.max(1, n.value - 1);
/** In a narrow card only every second or third tick has its label, counted from the last one. */
const every = computed(() => Math.max(1, Math.ceil(33 / Math.max(1, x(1) - x(0)))));
const rowH = computed(() => (H.value - TOP - BOTTOM) / ROWS.value);
const yOf = (rank: number) => TOP + (Math.min(rank, ROWS.value) - 0.5) * rowH.value;
const peakSec = computed(() => Math.max(1, ...props.lanes.flatMap((l) => l.secs)));
const rad = (s: number) => 2 + 3 * Math.sqrt(s / peakSec.value);

const hov = ref<number | null>(null);
const paths = computed(() =>
  props.lanes.map((l) => {
    let d = "";
    let pen = false;
    l.ranks.forEach((r, i) => {
      if (r == null) {
        pen = false;
        return;
      }
      d += `${pen ? "L" : "M"}${x(i).toFixed(1)},${yOf(r).toFixed(1)}`;
      pen = true;
    });
    return d;
  }),
);
/** right-end labels: at the last rank, nudged apart so they never overlap; in a low card they are closer and smaller and
 *  may go down to the line of the ticks */
const gapOf = (n: number) => Math.min(16, Math.max(rowH.value, Math.min(13, (H.value - 12) / Math.max(1, n - 1))));
const small = computed(() => gapOf(ends.value.length) < 13);
const ends = computed(() => {
  const last = n.value - 1;
  const items = props.lanes
    .map((l, k) => ({ k, l, y: l.ranks[last] != null ? yOf(l.ranks[last]!) : null }))
    .filter((e): e is { k: number; l: BumpLane; y: number } => e.y != null)
    .sort((a, b) => a.y - b.y);
  const minGap = gapOf(items.length);
  for (let i = 1; i < items.length; i++) if (items[i].y - items[i - 1].y < minGap) items[i].y = items[i - 1].y + minGap;
  // too far down: back up, but only the ones that are in the way
  const low = (items.length - 1) * minGap > H.value - BOTTOM - 12 ? H.value - 6 : H.value - BOTTOM - 6;
  for (let i = items.length - 1, y = low; i >= 0 && items[i].y > y; i--, y -= minGap) items[i].y = y;
  return items;
});
/** lanes that left the chart before the last window: a 12px icon just after their last drawn point (no colour-only lane) */
const tails = computed(() => {
  const last = n.value - 1;
  const out: { k: number; l: BumpLane; i: number; x: number; y: number }[] = [];
  props.lanes.forEach((l, k) => {
    if (l.ranks[last] != null) return;
    let i = last;
    while (i >= 0 && l.ranks[i] == null) i--;
    if (i < 0) return;
    out.push({ k, l, i, x: x(i) + rad(l.secs[i] ?? 0) + 3, y: yOf(l.ranks[i]!) });
  });
  return out;
});
const opacity = (k: number) => (hov.value == null || hov.value === k ? 1 : 0.3);

function onPoint(ev: MouseEvent, l: BumpLane, i: number) {
  const r = l.ranks[i];
  showTip(
    ev,
    tip(
      tipIconTitle(l.name, l.icon),
      tipSub(`${props.windows[i]}${props.live && i === n.value - 1 ? ` · ${tx("ov.trend.now")}` : ""}`),
      tipRow(null, tx("ov.trend.rank"), r == null ? tx("ov.notUsed") : r > 6 ? tx("ov.trend.rank.below6") : tx("ov.trend.rank.n", { n: r })),
      tipRow(null, tx("common.duration"), durShort(l.secs[i] ?? 0)),
    ),
  );
}
function leave() {
  hov.value = null;
  hideTip();
}
</script>

<template>
  <div ref="box" class="bump" @mouseleave="leave">
    <svg v-if="W > 40 && H > 40 && lanes.length" :width="W" :height="H" class="svg">
      <!-- 6+ floor band -->
      <rect :x="LEFT" :y="TOP + top * rowH" :width="W - LEFT - RIGHT" :height="rowH" :rx="corner(3)" class="floor" />
      <text v-for="r in top" :key="r" :x="LEFT - 6" :y="yOf(r) + 3.5" class="rk" text-anchor="end">{{ r }}</text>
      <text :x="LEFT - 4" :y="yOf(ROWS) + 3.5" class="rk" text-anchor="end">{{ top }}+</text>
      <template v-for="(t, i) in ticks" :key="'t' + i">
        <text v-if="(ticks.length - 1 - i) % every === 0" :x="x(i) + (small && i === ticks.length - 1 ? 4 : 0)" :y="H - 3" class="tk" :text-anchor="small && i === ticks.length - 1 ? 'end' : 'middle'">{{ t }}</text>
      </template>
      <g v-for="(l, k) in lanes" :key="l.id" :style="{ opacity: opacity(k), color: l.color }" class="lane" @mouseenter="hov = k" @click="emit('select', l.id)">
        <path :d="paths[k]" class="ln" />
        <path :d="paths[k]" class="hit" />
        <template v-for="(r, i) in l.ranks" :key="i">
          <circle
            v-if="r != null"
            :cx="x(i)"
            :cy="yOf(r)"
            :r="rad(l.secs[i] ?? 0)"
            :class="['pt', { hollow: live && i === n - 1 }]"
            @mousemove="onPoint($event, l, i)"
          />
        </template>
      </g>
    </svg>
    <span
      v-for="t in tails"
      :key="'x' + t.l.id"
      class="tail"
      :style="{ left: t.x + 'px', top: t.y - 6 + 'px', opacity: opacity(t.k) }"
      @mouseenter="hov = t.k"
      @mousemove="onPoint($event, t.l, t.i)"
      @click="emit('select', t.l.id)"
    >
      <AppIcon v-if="t.l.icon !== undefined" :file="t.l.icon || undefined" :name="t.l.name" :size="12" :radius="3" />
      <i v-else :style="{ background: t.l.color }" />
    </span>
    <div v-for="e in ends" :key="e.l.id" class="end" :class="{ small }" :style="{ top: e.y - 8 + 'px', left: W - RIGHT + 6 + 'px', width: RIGHT - 6 + 'px', opacity: opacity(e.k) }" @mouseenter="hov = e.k" @click="emit('select', e.l.id)">
      <AppIcon v-if="e.l.icon !== undefined" :file="e.l.icon || undefined" :name="e.l.name" :size="small ? 11 : 13" :radius="3" />
      <i v-else :style="{ background: e.l.color }" />
      <template v-if="names">
        <span class="en">{{ e.l.name }}</span>
        <span class="ev tnum">{{ durShort(e.l.secs[n - 1] ?? 0) }}</span>
      </template>
    </div>
    <div v-if="!lanes.length" class="none">{{ emptyText ?? tx("ov.trend.none") }}</div>
  </div>
</template>

<style scoped>
.bump {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
}
.svg {
  position: absolute;
  inset: 0;
  overflow: visible;
}
.floor {
  fill: color-mix(in oklab, var(--muted) 70%, transparent);
}
.rk,
.tk {
  font-size: 10px;
  fill: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.lane {
  cursor: pointer;
  transition: opacity 150ms;
}
.ln {
  fill: none;
  stroke: currentColor;
  stroke-width: 2;
  stroke-linejoin: round;
  stroke-linecap: round;
}
.hit {
  fill: none;
  stroke: transparent;
  stroke-width: 10;
}
.pt {
  fill: currentColor;
  stroke: var(--card);
  stroke-width: 1;
}
.pt.hollow {
  fill: var(--card);
  stroke: currentColor;
  stroke-width: 1.5;
}
.end {
  position: absolute;
  height: 16px;
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  cursor: pointer;
  transition: opacity 150ms;
  white-space: nowrap;
}
.end.small {
  font-size: 10px;
}
.tail {
  position: absolute;
  width: 12px;
  height: 12px;
  display: grid;
  cursor: pointer;
  transition: opacity 150ms;
  border-radius: 3px;
  box-shadow: 0 0 0 1.5px var(--card);
}
i {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  place-self: center;
}
.en {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--foreground);
}
.ev {
  margin-left: auto;
  padding-left: 4px;
  color: var(--muted-foreground);
  font-size: 10px;
}
.none {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
}
</style>
