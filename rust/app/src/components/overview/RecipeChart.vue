<script setup lang="ts">
// Draws the result of a recipe (recipe.ts) in the form the user chose, as much of it as the size of the card allows.
import { computed } from "vue";
import { t as tx } from "../../i18n";
import { compactNum, num } from "../../i18n/fmt";
import { cssColor, durAxis, sparseInterval, tip, tipRow, tipTitle, tokens, valueAxis, ANIM, TICK_FS } from "../../lib/charts";
import { corner } from "../../lib/corners";
import { dur } from "../../lib/time";
import AppIcon from "../AppIcon.vue";
import Chart from "../Chart.vue";
import { AreaChart, BarList, BigNumber, CalendarHeatmap, DonutChart, HeatGrid, Sparkline, TreemapChart } from "../charts";
import DeltaBadge from "./DeltaBadge.vue";
import { sd, weekStartOf } from "./data";
import { deltaOf } from "./fmt";
import { across, isNest, isTime, measureName, type Form, type Recipe, type Result, type Series } from "./recipe";
import RecipeMore from "./RecipeMore.vue";

const props = defineProps<{ recipe: Recipe; result: Result; w: number; h: number }>();
const emit = defineEmits<{ open: [to: string] }>();

const MORE: Form[] = ["stream", "ridge", "multi", "bump", "radial", "waffle", "bubble", "sunburst", "sankey", "pareto", "change", "dumbbell", "scatter", "box", "hist", "radar", "clock", "dots", "gantt"];
/** A radar needs three sides, a line two points. */
const f = computed<Form>(() => {
  const { recipe, result } = props;
  const lines = ["line", "area", "cumul"].includes(recipe.form);
  const n = lines || across(recipe) === recipe.by ? result.keys.length : result.series.length;
  const least = recipe.form === "radar" ? 3 : lines || ["stream", "ridge", "bump"].includes(recipe.form) ? 2 : 0;
  return n >= least ? recipe.form : isTime(recipe.by) && isTime(recipe.split) ? "heat" : result.count && recipe.split !== "none" ? "group" : "bars";
});
/** A chart of other things starts anew: ECharts would keep the old axis. */
const about = computed(() => props.recipe.data.map((d) => d.m).join());
/** In the tooltips, where it is not 时长. */
const what = computed(() => (props.result.count ? measureName(props.recipe.data[0].m) : undefined));
const isMore = computed(() => MORE.includes(f.value) || (f.value === "tree" && isNest(props.recipe)));
const isBars = computed(() => ["bars", "group", "combo", "share"].includes(f.value));
const barsAcross = computed(() => f.value === "bars" && !isTime(props.recipe.by) && (props.result.keys.length > props.w / 64 || props.w <= props.h * 1.35));
/** Lying bars: as many as have room for their names. */
const keys = computed(() => (barsAcross.value ? props.result.keys.slice(0, Math.max(2, Math.floor((props.h - 24) / 15))) : props.result.keys));
const series = computed(() => props.result.series);
const text = (v: number, count: boolean) => (count ? num(Math.round(v)) : dur(v, true));
const val = (v: number) => text(v, props.result.count);
const none = computed(() => tx("common.noRecords"));
const go = (id: string | number) => {
  const link = [...keys.value, ...series.value].find((k) => k.id === String(id))?.link;
  if (link) emit("open", link);
};
/** Hours, categories and apps can have the same ids. */
const goBar = (i: number, part?: string) => {
  const link = keys.value[i]?.link ?? series.value.find((s) => s.id === part)?.link;
  if (link) emit("open", link);
};

// ------------------------------------------------------------------ one value per entry
const list = computed(() => keys.value.map((k, i) => ({ id: k.id, name: k.name, value: series.value[0]?.values[i] ?? 0, color: k.color, icon: k.icon, kind: k.kind })).filter((x) => x.value > 0));
const rows = computed(() => {
  const fit = Math.max(1, Math.floor((props.h + 4) / 26));
  return list.value.slice(0, props.recipe.top ? Math.min(fit, props.recipe.top) : fit);
});
const delta = computed(() => {
  const { total, before, count } = props.result;
  return props.recipe.prev ? deltaOf(total, before, `${tx("bd.before")} ${val(before)}`, count ? 1 : 120) : null;
});
const big = computed(() => Math.max(18, Math.min(40, props.h * (props.h > 90 ? 0.34 : 0.62), props.w / 6)));

// ------------------------------------------------------------------ bars, also with lines on a second axis
const bars = computed(() => {
  const t = tokens();
  const ser = series.value;
  const mixed = ser.some((s) => s.count) && ser.some((s) => !s.count);
  const share = f.value === "share";
  const stacked = f.value !== "group" && (share || props.recipe.split !== "none");
  const line = (s: Series) => (f.value === "combo" ? s !== ser[0] : mixed && s.count !== ser[0].count);
  const sums = keys.value.map((_, i) => ser.reduce((a, s) => a + s.values[i], 0));
  const side = barsAcross.value;
  const max = (l: Series[]) => (stacked ? Math.max(0, ...sums) : Math.max(0, ...l.flatMap((s) => s.values)));
  const axis = (count: boolean, right = false) => {
    const own = ser.filter((s) => s.count === count);
    const base = share
      ? { type: "value", min: 0, max: 100, interval: 50, axisLabel: { formatter: (v: number) => `${v}%` } }
      : count
        ? { type: "value", minInterval: 1, splitNumber: 3, axisLabel: { formatter: (v: number) => compactNum(v) } }
        : durAxis(Math.max(60, max(own)), side ? Math.max(2, Math.floor(props.w / 110)) : props.h < 110 ? 2 : 3);
    const a = valueAxis(base as object, { position: right ? "right" : "left" });
    return side ? { ...a, position: "bottom" } : right ? { ...a, splitLine: { show: false } } : a;
  };
  const r = corner(keys.value.length > 40 ? 2 : 4);
  const names = {
    type: "category",
    data: keys.value.map((k) => k.name),
    inverse: side,
    axisLine: { show: false },
    axisTick: { show: false },
    axisLabel: { color: t.muted, fontSize: TICK_FS, margin: 6, hideOverlap: true, ...(side ? { width: Math.min(110, props.w * 0.32), overflow: "truncate", interval: 0 } : { show: isTime(props.recipe.by) || props.w / keys.value.length > 26, interval: isTime(props.recipe.by) ? sparseInterval(keys.value.length, props.recipe.by === "hour" ? "hour" : "auto", Math.max(2, Math.floor(props.w / 44))) : 0, width: props.w / keys.value.length - 4, overflow: isTime(props.recipe.by) ? "none" : "truncate" }) },
  };
  const values = mixed ? [axis(ser[0].count), axis(!ser[0].count, true)] : [axis(ser[0]?.count ?? false)];
  return {
    grid: { left: 2, right: mixed ? 2 : 6, top: 8, bottom: 2, outerBoundsMode: "same", outerBoundsContain: "axisLabel" },
    xAxis: side ? values : names,
    yAxis: side ? names : values,
    tooltip: {
      show: true,
      trigger: "axis",
      axisPointer: { type: "shadow", shadowStyle: { color: t.cursor, opacity: 1 }, z: 0 },
      formatter: (ps: any) => {
        const i = ps[0]?.dataIndex ?? -1;
        if (!keys.value[i]) return "";
        const parts = ser.filter((s) => s.values[i] > 0).sort((a, b) => (stacked ? b.values[i] - a.values[i] : 0));
        const lines = parts.slice(0, 8).map((s) => tipRow(s.color, s.name, text(s.values[i], s.count) + (share ? ` · ${Math.round((s.values[i] / sums[i]) * 100)}%` : ""), { icon: s.icon, kind: s.kind }));
        return tip(tipTitle(keys.value[i].long), ...lines, stacked && parts.length > 1 ? tipRow(null, tx("common.total"), val(sums[i]), { strong: true }) : "");
      },
    },
    series: ser.map((s, k) =>
      line(s)
        ? { id: s.id, name: s.name, type: "line", yAxisIndex: mixed && s.count !== ser[0].count ? 1 : 0, smooth: true, smoothMonotone: "x", showSymbol: false, symbolSize: 5, lineStyle: { width: 2, color: cssColor(s.color) }, itemStyle: { color: cssColor(s.color) }, data: s.values, z: 3 }
        : {
            id: s.id,
            name: s.name,
            type: "bar",
            ...(stacked ? { stack: "all" } : {}),
            barMaxWidth: stacked || ser.length === 1 ? 30 : 16,
            barCategoryGap: "22%",
            itemStyle: { color: cssColor(s.color), opacity: s.dashed ? 0.45 : 1, borderRadius: stacked && k < ser.length - 1 ? 0 : side ? [0, r, r, 0] : [r, r, 0, 0] },
            data: s.values.slice(0, keys.value.length).map((v, i) => {
              const value = share ? (sums[i] ? (v / sums[i]) * 100 : 0) : v;
              return ser.length === 1 && !isTime(props.recipe.by) ? { value, itemStyle: { color: cssColor(keys.value[i].color) } } : value;
            }),
            animationDuration: ANIM.enter,
          },
    ),
  };
});
const legend = computed(() => (isBars.value && series.value.length > 1 && props.h > 84 ? series.value : []));

// ------------------------------------------------------------------ heat map: the hours or the longer side go across
const heat = computed(() => {
  const s = series.value;
  const turn = props.recipe.by === "hour" || (props.recipe.split !== "hour" && isTime(props.recipe.by));
  const [r, c] = turn ? [s, keys.value] : [keys.value, s];
  const fit = Math.max(1, r.length <= 7 ? 7 : 0, Math.floor((props.h - 16) / 13));
  const at = r.map((_, i) => i).slice(isTime(turn ? props.recipe.split : props.recipe.by) ? -fit : 0).slice(0, fit);
  // no wider than a third of the card
  const wide = (c: string) => (c.codePointAt(0)! >= 0x2e80 ? 10.5 : 6);
  const most = props.w * 0.32;
  const cut = (s: string) => {
    let n = 0;
    const all = [...s], at = all.findIndex((c) => (n += wide(c)) > most);
    return at < 0 ? s : all.slice(0, Math.max(1, at - 1)).join("").trimEnd() + "…";
  };
  return {
    // low rows: every other name
    rows: at.map((i, k) => (k % Math.ceil(12 / Math.max(3, (props.h - 16) / at.length)) ? "" : cut(r[i].name))),
    titles: at.map((i) => r[i].long),
    cols: c.map((x) => x.name),
    long: c.map((x) => x.long),
    ticks: c.map((_, i) => i).filter((i) => i % (c.length === 24 ? 6 : Math.max(1, Math.ceil(c.length / Math.max(2, Math.floor(props.w / 60))))) === 0),
    values: at.map((i) => c.map((_, k) => (turn ? s[i].values[k] : s[k].values[i]))),
  };
});
const table = computed(() => {
  const cols = series.value;
  const at = keys.value.map((_, i) => i).filter((i) => series.value.some((s) => s.values[i] > 0));
  return { cols, rows: isTime(props.recipe.by) && props.recipe.by !== "hour" && props.recipe.by !== "weekday" ? at.reverse() : at };
});
/** The weeks of the calendar in as many rows as make the days largest. */
const year = computed(() => {
  const days = props.result.days;
  const all = Math.ceil(days.length / 7) + 1;
  const foot = props.h > 130 ? 15 : 0;
  const cell = (n: number) => Math.min((props.w - 14) / Math.ceil(all / n) - 2, ((props.h - foot) / n - 15) / 7 - 2);
  const n = [1, 2, 3, 4].reduce((a, b) => (cell(b) > cell(a) + 0.5 && cell(b) >= 5 ? b : a));
  const weeks = Math.min(Math.ceil(all / n), Math.max(6, Math.floor((props.w - 14) / 7)));
  const last = days[days.length - 1];
  return Array.from({ length: n }, (_, i) => ({ weeks, end: i === n - 1 ? last : sd(weekStartOf(last), -7 * weeks * (n - 1 - i) + 6), legend: i === n - 1 && !!foot }));
});
/** Each value with all before it. */
const sofar = computed(() => (f.value === "cumul" ? series.value.map((s) => { let sum = 0; return { ...s, values: s.values.map((v) => (sum += v)) }; }) : series.value));
/** In the middle of the ring: from 100 hours on without minutes. */
const middle = computed(() => {
  const sum = list.value.reduce((a, x) => a + x.value, 0);
  return props.result.count ? num(sum) : dur(sum >= 360000 ? Math.round(sum / 3600) * 3600 : sum, true);
});
const empty = computed(() => !series.value.some((s) => s.values.some((v) => v > 0)));
</script>

<template>
  <div class="rc" :class="`f-${f}`">
    <div v-if="empty" class="none">{{ none }}</div>

    <template v-else-if="f === 'number'">
      <div class="nb">
        <BigNumber :value="result.total" :format="result.count ? 'int' : 'duration'" :size="big" />
        <DeltaBadge v-if="delta" v-bind="delta" />
      </div>
      <div v-if="h > 90 && result.trend.length > 1" class="sp"><Sparkline fill :values="result.trend" :color="series[0].color" :dot="false" /></div>
    </template>

    <RecipeMore v-else-if="isMore" :recipe="recipe" :result="result" :w="w" :h="h" @open="(to: string) => emit('open', to)" />

    <BarList v-else-if="f === 'rank'" :items="rows" :max="0" :total="result.total" :value-label="what" use-item-color fill="soft" :row-height="22" :gap="4" :icons="recipe.by === 'item'" :format="val" @select="(x: any) => go(x?.id ?? x)" />

    <template v-else-if="isBars">
      <Chart :key="about" class="grow" :option="bars" height="100%" @click="(e) => goBar(e.dataIndex, e.seriesId)" />
      <div v-if="legend.length" class="lg">
        <span v-for="s in legend" :key="s.id"><AppIcon v-if="s.icon !== undefined" :file="s.icon || undefined" :name="s.name" :size="12" :radius="3" /><i v-else :style="{ background: s.color, opacity: s.dashed ? 0.45 : 1 }" />{{ s.name }}</span>
      </div>
    </template>

    <AreaChart
      v-else-if="f === 'line' || f === 'area' || f === 'cumul'"
      :key="about"
      :labels="keys.map((k) => k.name)"
      :titles="keys.map((k) => k.long)"
      :series="sofar.map((s) => ({ key: s.id, name: s.name, values: s.values, color: s.color, dashed: s.dashed, icon: s.icon, kind: s.kind }))"
      :variant="f === 'line' || (f === 'cumul' && series.length > 1) ? 'line' : 'area'"
      :stacked="f === 'area' && series.length > 1 && !series.some((s) => s.dashed)"
      :unit="result.count ? 'count' : 'duration'"
      :legend="series.length > 1 && h > 84"
      :max-ticks="Math.max(2, Math.floor(w / 60))"
      height="100%"
    />

    <DonutChart v-else-if="f === 'donut'" :data="list.map((x) => ({ key: x.id, label: x.name, value: x.value, color: x.color }))" :legend="w - h > 150 ? 'right' : h > 170 ? 'bottom' : 'none'" :legend-value="w - h > 190 || w - h <= 150 ? 'both' : 'value'" :center-value="Math.min(w, h) < 96 ? '' : middle" height="100%" @select="go" />
    <TreemapChart v-else-if="f === 'tree'" :items="list.map((x) => ({ ...x, label: val(x.value) }))" height="100%" @select="go" />
    <HeatGrid
      v-else-if="f === 'heat'"
      :rows="heat.rows"
      :row-titles="heat.titles"
      :cols="heat.cols"
      :col-ticks="heat.ticks"
      :col-title="(c: number) => heat.long[c]"
      :values="heat.values"
      :color="recipe.data[0].m === 'app' || recipe.data[0].m === 'apps' ? 'var(--primary)' : 'var(--web)'"
      :format="val"
      :value-label="what"
    />
    <template v-else-if="f === 'year'">
      <CalendarHeatmap
        v-for="y in year"
        :key="y.end"
        class="grow"
        :style="{ flexGrow: h / year.length + (y.legend ? 15 : 0) }"
        :data="keys.map((k, i) => ({ date: k.id, value: series[0].values[i] }))"
        :levels="series[0].values"
        :end="y.end"
        :mark-end="y.end === result.days[result.days.length - 1]"
        :weeks="y.weeks"
        :color="recipe.data[0].m === 'app' || recipe.data[0].m === 'apps' ? 'var(--primary)' : 'var(--web)'"
        :format="val"
        :value-label="what"
        empty-text=""
        :legend="y.legend"
        :max-cell="28"
        height="auto"
      />
    </template>
    <div v-else class="tb">
      <table>
        <thead v-if="table.cols.length > 1"><tr><th /><th v-for="c in table.cols" :key="c.id" :title="c.long">{{ c.name }}</th></tr></thead>
        <tbody>
          <tr v-for="i in table.rows" :key="keys[i].id" :class="{ link: keys[i].link }" @click="go(keys[i].id)">
            <td class="nm"><span><AppIcon v-if="keys[i].icon !== undefined" :file="keys[i].icon || undefined" :name="keys[i].name" :size="14" :radius="3" /><i v-else-if="recipe.by === 'cat'" :style="{ background: keys[i].color }" /><span class="truncate">{{ isTime(recipe.by) ? keys[i].long : keys[i].name }}</span></span></td>
            <td v-for="c in table.cols" :key="c.id" class="tnum">{{ c.values[i] ? text(c.values[i], c.count) : "–" }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.rc {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.grow {
  flex: 1 1 0;
  min-height: 0;
}
.none {
  flex: 1;
  display: grid;
  place-items: center;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.f-number {
  justify-content: center;
}
.nb {
  display: flex;
  align-items: center;
  gap: 10px;
  white-space: nowrap;
}
.sp {
  flex: 1 1 0;
  min-height: 0;
  margin-top: 8px;
}
.lg {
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
.lg span {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
i {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
}
.tb {
  flex: 1;
  min-height: 0;
  overflow: auto;
}
table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11.5px;
}
th {
  position: sticky;
  z-index: 1;
  top: 0;
  background: var(--card);
  font-weight: 500;
  color: var(--muted-foreground);
  text-align: right;
}
th,
td {
  height: 24px;
  padding: 0 0 0 10px;
  white-space: nowrap;
}
td {
  text-align: right;
  border-top: 1px solid var(--border);
}
tbody tr:first-child td {
  border-top: 0;
}
/* the names stay while the columns scroll */
th:first-child,
.nm {
  position: sticky;
  left: 0;
  background: var(--card);
}
th:first-child {
  z-index: 2;
}
.nm {
  width: 99%;
  min-width: 96px;
  max-width: 96px;
  padding: 0;
  text-align: left;
}
.nm > span {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.link {
  cursor: pointer;
}
.link:hover td {
  background: var(--muted);
}
</style>
