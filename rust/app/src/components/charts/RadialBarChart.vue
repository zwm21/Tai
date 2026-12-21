<script setup lang="ts">
/**
 * RadialBarChart: shadcn "Radial Chart" (11-shadcn-bento, ref `design/ref/shadcn-radial.jpg`; dense per 12 §3).
 * Concentric flat arcs on muted tracks with rounded caps; "Text" variant = one arc + bold centre numeral (≤ 20px) +
 * muted caption. A SHARE chart (value / total), never a goal ring. Wrapper over RadialBar with the shadcn data shape.
 * Single-share shortcut: `percent` (0–100) + `color` + `centerLabel` draws one arc of that share (e.g. 网页覆盖 34%).
 *
 * Props:
 *   data: { key, label, value, color? }[]   first = outermost (color default var(--chart-N))
 *   total?: number               denominator (default sum of values; pass e.g. 100 for a single % arc)
 *   percent?: number             shortcut: one arc of this share (0–100), ignores `data`; label = centerLabel
 *   color?: string               arc colour for `percent` (default var(--chart-1))
 *   relative?: boolean           largest = full sweep
 *   sweep?: number               degrees (default 360; 180 = shadcn "Stacked" half gauge, 270 = open)
 *   thickness?: number           arc width at 160px (default 12)
 *   centerValue?: string; centerLabel?: string
 *   legend?: boolean             square legend with % to the right
 *   format?: (v: number) => string
 *   size?: number                px (default fit)
 *   active?: string | number | null
 * Emits: select(key)  hover(key | null)
 */
import { computed } from "vue";
import RadialBar from "./RadialBar.vue";

export interface RadialDatum {
  key: string | number;
  label: string;
  value: number;
  color?: string;
}

const props = withDefaults(
  defineProps<{
    data?: RadialDatum[];
    total?: number;
    percent?: number;
    color?: string;
    relative?: boolean;
    sweep?: number;
    thickness?: number;
    centerValue?: string;
    centerLabel?: string;
    legend?: boolean;
    format?: (v: number) => string;
    size?: number;
    active?: string | number | null;
  }>(),
  { data: () => [], relative: false, sweep: 360, thickness: 12, legend: false, active: null },
);
const emit = defineEmits<{ select: [key: string | number]; hover: [key: string | number | null] }>();
const items = computed(() =>
  props.percent != null
    ? [{ id: "p", name: props.centerLabel ?? "", value: Math.max(0, Math.min(100, props.percent)), color: props.color || "var(--chart-1)" }]
    : props.data.map((d, i) => ({ id: d.key, name: d.label, value: d.value, color: d.color || `var(--chart-${(i % 8) + 1})` })),
);
const tot = computed(() => (props.percent != null ? 100 : props.total));
const cVal = computed(() => props.centerValue ?? (props.percent != null ? `${Math.round(props.percent)}%` : undefined));
</script>

<template>
  <RadialBar
    :items="items"
    :total="tot"
    :relative="relative"
    :max="8"
    :sweep="sweep"
    :thickness="thickness"
    :gap="3"
    :center-value="cVal"
    :center-label="centerLabel"
    :legend="legend"
    :format="format ?? (percent != null ? (v: number) => `${Math.round(v)}%` : undefined)"
    :size="size"
    :selected="active"
    @select="(k: string | number) => emit('select', k)"
    @hover="(k: string | number | null) => emit('hover', k)"
  >
    <template v-if="$slots.center" #center><slot name="center" /></template>
  </RadialBar>
</template>
