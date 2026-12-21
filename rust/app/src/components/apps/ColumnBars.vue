<script setup lang="ts">
// Column bar adapter for the 应用 / 应用详情 pages over the theme's shadcn BarChart (11-shadcn-bento: flat fills,
// rounded tops, dashed grid, muted ticks, card tooltip, square legend). Keeps the pages' simple `values + labels`
// shape: `highlight` = shadcn "Active" bar (dashed outline), `now` = later bars empty, `avg` = dashed
// 平均 line, `compare` = "Bar Chart – Multiple" (compare series first, lighter colour). Colours are CSS vars.
import { computed } from "vue";
import BarChart from "../charts/BarChart.vue";
import type { ChartRow, ChartSeries } from "../../lib/charts";

const props = withDefaults(
  defineProps<{
    values: number[];
    labels: string[];
    titles?: string[];
    color?: string;
    name?: string;
    height?: number;
    highlight?: number | null;
    now?: number | null;
    /** "hour" → 0/6/12/18 ticks */
    unit?: "hour" | "auto";
    /** value tick labels on the left */
    yAxis?: boolean;
    /** max x labels */
    xLabels?: number;
    /** dashed 平均 line */
    avg?: number;
    format?: (v: number) => string;
    emptyText?: string;
    /** second series drawn before the main one (grouped bars) */
    compare?: number[] | null;
    compareName?: string;
    compareColor?: string;
  }>(),
  {
    color: "var(--chart-1)",
    name: "使用",
    height: 110,
    highlight: null,
    now: null,
    unit: "auto",
    yAxis: true,
    xLabels: 7,
    compareName: "对比",
    compareColor: "var(--chart-2)",
    emptyText: "这段时间没有记录",
  },
);
const emit = defineEmits<{ pick: [index: number] }>();

const grouped = computed(() => !!props.compare && props.compare.length > 0);
const data = computed<ChartRow[]>(() =>
  props.labels.map((l, i) => {
    const row: ChartRow = { x: l, v: props.values[i] ?? 0 };
    if (grouped.value) row.c = props.compare![i] ?? 0;
    return row;
  }),
);
const config = computed<ChartSeries[]>(() =>
  grouped.value
    ? [
        { key: "c", label: props.compareName, color: props.compareColor },
        { key: "v", label: props.name, color: props.color },
      ]
    : [{ key: "v", label: props.name, color: props.color }],
);
const ticks = computed<"hour" | number>(() => {
  if (props.unit === "hour" || props.labels.length === 24) return "hour";
  const n = props.labels.length;
  return n <= props.xLabels ? 1 : Math.ceil(n / props.xLabels);
});
</script>

<template>
  <BarChart
    :data="data"
    index="x"
    :config="config"
    :titles="titles"
    :active="highlight != null && highlight >= 0 ? highlight : null"
    :future="now ?? undefined"
    :avg="avg"
    :value-axis="yAxis"
    :ticks="ticks"
    :format="format"
    :legend="grouped"
    :bar-size="labels.length > 14 ? 24 : 40"
    :height="height"
    :empty-text="emptyText"
    @select="(i: number) => emit('pick', i)"
  />
</template>
