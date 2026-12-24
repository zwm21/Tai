<script setup lang="ts">
// 时长统计 and 月度总览 of one app or website in 极简. The columns follow the period of the page, the month is picked here.
import { computed, ref, watch } from "vue";
import { t } from "../i18n";
import { dateText, weekdays } from "../i18n/fmt";
import { api, type App, type WebSite } from "../lib/api";
import { clearAppData, clearSiteData } from "../lib/actions";
import { catalogRange } from "../lib/catalog";
import { cssColor, onColor, quantileLevels, themeTick, type CalloutContent } from "../lib/charts";
import { vsPrev } from "../lib/period";
import { canShift, dur, parseYmd, rangeOf, shift, spanDays, today, ymd, type Period, type Sel } from "../lib/time";
import { catBars, slotTitle, unitFor } from "../components/overview/catBars";
import { sum } from "../components/overview/data";
import DeltaBadge from "../components/overview/DeltaBadge.vue";
import { deltaOf, pctOf } from "../components/overview/fmt";
import ScreenChart from "../components/overview/ScreenChart.vue";
import { IconButton } from "../components/ui";
import { isLive, useData } from "./use";

const props = defineProps<{ app?: App; site?: WebSite; sel: Sel; color: string }>();
const emit = defineEmits<{ go: [s: Sel]; cleared: [] }>();

const kind = props.app ? "app" : "site";
const id = (props.app ?? props.site)!.id;
const series = props.app ? api.appSeries : api.webSeries;
const summary = (props.app ? api.appSummary : api.webSummary) as (a: string, b: string, c: string, d: string) => Promise<{ totalSeconds: number }>;

// ------------------------------------------------------------------ columns
const { data, busy, reload } = useData(
  () => props.sel,
  async () => {
    const s = props.sel;
    const r = catalogRange(s);
    const days = spanDays(rangeOf(s.period, s.anchor, s.end));
    const unit = s.period === "year" ? "month" : days === 1 ? "hour" : unitFor(days);
    const step = unit === "hour" ? "hour" : "day";
    const [now, before, late] = await Promise.all([
      series(step, r.start, r.end, id),
      series("day", r.prevStart, r.prevEnd, id),
      // a running period is compared with the same part of the one before
      r.prevCutHour === null ? [] : series("hour", r.prevEnd, r.prevEnd, id),
    ]);
    const add = (b: { seconds: number }[]) => sum(b.map((x) => x.seconds));
    const bars = catBars(kind, now.map((b) => ({ time: b.time, values: b.seconds ? [[0, b.seconds]] : [] })), unit);
    return { sel: s, bars, total: add(now), prev: add(before) - add(late.slice(r.prevCutHour ?? 24)) };
  },
  () => isLive(props.sel),
);
const layers = computed(() => [{ id: 0, name: "", color: props.color, values: data.value?.bars.slots.map((s) => s.total) ?? [] }]);
const delta = computed(() => (data.value ? deltaOf(data.value.total, data.value.prev) : null));
function callout(i: number): CalloutContent | null {
  const b = data.value?.bars;
  return b?.slots[i]?.total ? { value: dur(b.slots[i].total), label: slotTitle(b, i) } : null;
}
function pick(i: number) {
  const b = data.value?.bars;
  if (b?.slots[i]?.total && b.unit !== "hour") emit("go", { period: b.unit as Period, anchor: parseYmd(b.slots[i].s), end: null });
}

// ------------------------------------------------------------------ month
const month = ref(props.sel.anchor);
watch(
  () => props.sel.anchor,
  (a) => (month.value = a),
);
const monthSel = computed<Sel>(() => ({ period: "month", anchor: month.value, end: null }));
const { data: m, reload: reloadMonth } = useData(
  () => rangeOf("month", month.value).start.getTime(),
  async () => {
    const r = rangeOf("month", month.value);
    const [a, b] = [ymd(r.start), ymd(r.end)];
    const [days, all] = await Promise.all([series("day", a, b, id), summary(a, b, a, b)]);
    return { days: days.map((d) => ({ day: d.time.slice(0, 10), seconds: d.seconds })), all: all.totalSeconds };
  },
  () => isLive(monthSel.value),
);
const total = computed(() => sum(m.value?.days.map((d) => d.seconds) ?? []));
const most = computed(() => (m.value?.days ?? []).reduce((a, d) => (d.seconds > a.seconds ? d : a), { day: "", seconds: 0 }));
const level = computed(() => quantileLevels(m.value?.days.map((d) => d.seconds) ?? []));
/** Empty cells before the 1st: a week begins on Monday. */
const lead = computed(() => (m.value?.days.length ? (parseYmd(m.value.days[0].day).getDay() + 6) % 7 : 0));
const heat = computed(() => {
  void themeTick.value;
  return [0, 1, 2, 3, 4].map((l) => {
    const bg = cssColor(`var(${kind === "app" ? "--heat-" : "--heat-web-"}${l})`);
    return { background: bg, color: l ? onColor(bg) : undefined };
  });
});
const move = (n: number) => (month.value = shift("month", month.value, n));

defineExpose({
  reload: () => Promise.all([reload(), reloadMonth()]),
});
async function clear() {
  if (await (props.app ? clearAppData(props.app, monthSel.value) : clearSiteData(props.site!, { sel: monthSel.value }))) emit("cleared");
}
</script>

<template>
  <section class="s-card" :class="{ 's-busy': busy }">
    <div class="s-ch">
      <h2>{{ t("simple.time") }}</h2>
      <template v-if="data">
        <span class="sum tnum">{{ dur(data.total) }}</span>
        <span v-if="delta" class="m vs">{{ vsPrev(data.sel) }}<DeltaBadge v-bind="delta" /></span>
      </template>
    </div>
    <ScreenChart v-if="data" class="ch" :hourly="data.bars.unit === 'hour'" :labels="data.bars.labels" :layers="layers" :shade="data.bars.shade" :callout="callout" :height="200" @pick="pick" />
    <div v-else class="ch wait" />
  </section>

  <section class="s-card">
    <div class="s-ch">
      <h2>{{ t("simple.month") }}</h2>
      <span class="nav">
        <IconButton icon="left" size="sm" :title="t('simple.month.prev')" :disabled="!canShift('month', month, -1)" @click="move(-1)" />
        <span class="tnum">{{ dateText("date.ym", month) }}</span>
        <IconButton icon="right" size="sm" :title="t('simple.month.next')" :disabled="!canShift('month', month, 1)" @click="move(1)" />
      </span>
      <button v-if="total" type="button" class="s-link r" @click="clear">{{ t("simple.month.clear") }}</button>
    </div>
    <div v-if="m" class="mo">
      <div class="cal">
        <span v-for="w in weekdays('narrow')" :key="w" class="w">{{ w }}</span>
        <button
          v-for="(d, i) in m.days"
          :key="d.day"
          type="button"
          class="d tnum"
          :class="{ no: !d.seconds }"
          :disabled="parseYmd(d.day) > today()"
          :style="[heat[level(d.seconds)], { gridColumnStart: i ? undefined : lead + 1 }]"
          :title="`${dateText('date.mdw', d.day)} · ${d.seconds ? dur(d.seconds) : t('chart.noneDay')}`"
          @click="emit('go', { period: 'day', anchor: parseYmd(d.day), end: null })"
        >
          {{ i + 1 }}
        </button>
      </div>
      <dl>
        <div>
          <dt>{{ t("simple.month.total") }}</dt>
          <dd class="tnum">{{ dur(total) }}</dd>
        </div>
        <div v-if="most.seconds">
          <dt>{{ t("simple.month.most") }}</dt>
          <dd class="tnum">{{ dur(most.seconds) }}<small>{{ dateText("date.mdw", most.day) }}</small></dd>
        </div>
        <div v-if="total && m.all">
          <dt>{{ t(kind === "app" ? "simple.month.share.app" : "simple.month.share.site") }}</dt>
          <dd class="tnum">{{ pctOf(total, m.all) || "<1" }}%</dd>
        </div>
      </dl>
    </div>
  </section>
</template>

<style scoped>
.sum {
  font-size: 13px;
  font-weight: var(--fw-medium);
}
.vs {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.ch {
  margin-top: 10px;
}
.wait {
  height: 200px;
}
.nav {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-size: 12px;
}
.mo {
  display: flex;
  align-items: center;
  gap: 32px;
  margin-top: 12px;
}
.cal {
  flex: 0 1 420px;
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 4px;
}
.w {
  font-size: 10.5px;
  text-align: center;
  color: var(--muted-foreground);
}
.d {
  height: 30px;
  border-radius: 5px;
  font-size: 11px;
}
.d.no {
  color: var(--muted-foreground);
}
.d:disabled {
  background: transparent !important;
  opacity: 0.5;
}
.d:not(:disabled):hover {
  box-shadow: 0 0 0 1px var(--ring);
}
dl {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
dt {
  font-size: 12px;
  color: var(--muted-foreground);
}
dd {
  margin: 2px 0 0;
  font-size: 18px;
  font-weight: var(--fw-semibold);
  line-height: 24px;
}
dd small {
  margin-left: 8px;
  font-size: 12px;
  font-weight: var(--fw-normal, 400);
  color: var(--muted-foreground);
}
</style>
