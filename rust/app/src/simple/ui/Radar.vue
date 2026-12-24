<script setup lang="ts">
// The radar of 1.x (ChartsItemTypeRadar): one corner for each category, starting at the top with the smallest.
import { computed } from "vue";
import { dur } from "../text";
import Empty from "./Empty.vue";
import { LINE, textWidth } from "./measure";

const props = defineProps<{ items: { name: string; value: number }[]; size: number }>();
const list = computed(() => [...props.items].sort((a, b) => a.value - b.value));
const step = computed(() => (Math.PI * 2) / list.value.length);
const R = computed(() => props.size / 2);
const xy = (i: number, r: number) => [R.value + r * Math.sin(step.value * i), R.value - r * Math.cos(step.value * i)];
const poly = (r: number) => list.value.map((_, i) => xy(i, r).join()).join(" ");
const rings = computed(() => [0, 1, 2].map((k) => poly(Math.max(0, (R.value / list.value.length - 5 * k) * (list.value.length - k)))));
const max = computed(() => Math.max(...list.value.map((i) => i.value)));
const dots = computed(() => list.value.map((it, i) => xy(i, R.value * (it.value === max.value ? 0.97 : it.value / max.value))));
/** 1.x cuts a name after four characters. Latin letters are narrower: as many as fit in the width of four Chinese ones (12 px each). */
function short(name: string) {
  const l = [...name];
  const room = 48;
  if (l.length <= 4 || textWidth(name) <= room) return name;
  if (/[\u2e80-\u9fff\uac00-\ud7af]/.test(l.slice(0, 4).join(""))) return l.slice(0, 4).join("");
  while (l.length > 4 && textWidth(l.join("") + "…") > room) l.pop();
  return l.join("") + "…";
}
/** Beside the corner; the cases are those of 1.x, which turns the drawing by a quarter. */
const labels = computed(() =>
  list.value.map((it, i) => {
    const text = short(it.name);
    const [h, w, a] = [LINE, textWidth(text), step.value * i];
    const near = (from: number, to: number) => a > from && a < to;
    let [out, side] = [h * 1.5, -w / 2];
    if ((a > 0 && a <= Math.PI / 2) || near(2.09, 2.1) || near(2.51, 2.52) || near(2.69, 2.7)) [out, side] = [h / 2, h / 2];
    else if (near(1.79, 1.8)) [out, side] = [h / 2, w / 2];
    else if (a > Math.PI / 2 && a <= Math.PI + 1e-9) [out, side] = [-h / 2, -w / 2];
    else if (a > Math.PI && a <= (Math.PI * 3) / 2 + 1e-9) [out, side] = [6, -(w + h / 2)];
    else if (a > (Math.PI * 3) / 2) [out, side] = [h / 2, -(w + h / 2)];
    const [x, y] = xy(i, R.value);
    return { text, tip: `${it.name} ${dur(it.value)}`, style: { left: `${x + side}px`, top: `${y - out}px` } };
  }),
);
</script>

<template>
  <Empty v-if="list.length < 3" />
  <div v-else class="o-radar" data-c="Charts" :style="{ width: `${size}px`, height: `${size}px` }">
    <svg :width="size" :height="size">
      <polygon v-for="(p, i) in rings" :key="i" :points="p" class="ring" />
      <line v-for="(_, i) in list" :key="i" :x1="R" :y1="R" :x2="xy(i, R)[0]" :y2="xy(i, R)[1]" />
      <circle :cx="R" :cy="R" r="7" class="mid" />
      <circle v-for="(d, i) in dots" :key="i" :cx="d[0]" :cy="d[1]" r="2.5" class="dot" />
      <polygon :points="dots.join(' ')" class="area" />
    </svg>
    <span v-for="(l, i) in labels" :key="i" :title="l.tip" :style="l.style">{{ l.text }}</span>
    <i />
  </div>
</template>

<style scoped>
.o-radar {
  position: relative;
}
svg {
  display: block;
  overflow: visible;
}
.ring {
  fill: none;
  stroke: #eeeef2;
}
line {
  stroke: #dedede;
  stroke-width: 0.5;
}
.mid {
  fill: #ffffff;
  stroke: #dedede;
}
.dot {
  fill: var(--o-theme);
}
.area {
  fill: rgb(from var(--o-theme) r g b / 0.3);
  stroke: var(--o-theme);
}
span {
  position: absolute;
  white-space: nowrap;
  color: #7f7f7f;
}
i {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 60px;
  height: 60px;
  margin: -30px;
  background: linear-gradient(105deg, #ffffff -200%, #ff305b 200%);
  filter: blur(35px);
  pointer-events: none;
}
</style>
