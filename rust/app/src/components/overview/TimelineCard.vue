<script setup lang="ts">
// T 时间线 (#243): one day as a line over the whole width, from its first to its last used hour, and next to the title
// the apps in it (pointing at one leaves only its pieces). A week or a longer range shows its last day, ‹ › go through
// the others.
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { t as tx } from "../../i18n";
import { dateText, hourNum } from "../../i18n/fmt";
import { displayName } from "../../lib/actions";
import { api, type App, type AppTime } from "../../lib/api";
import { dayStart } from "../../lib/dayStart";
import { state } from "../../lib/store";
import { HOUR, stampOf } from "../../lib/timeline";
import AppIcon from "../AppIcon.vue";
import { useChartData } from "../apps/chartData";
import { IconButton, Skeleton } from "../ui";
import BCard from "./BCard.vue";
import { sd, type CRange } from "./data";
import TimeStrip from "./TimeStrip.vue";

const props = defineProps<{ r: CRange; color: (a: App) => string }>();
const router = useRouter();
const open = (id: number) => router.push(`/app/${id}`);

const picked = ref("");
watch(
  () => `${props.r.start} ${props.r.end}`,
  () => (picked.value = ""),
);
const day = computed(() => (picked.value && picked.value <= props.r.refDay ? picked.value : props.r.refDay));
const step = (n: number) => (picked.value = sd(day.value, n));

interface Line { day: string; times: AppTime[]; apps: Map<number, App> }
const { data } = useChartData<Line>(
  () => JSON.stringify([day.value, state.config?.General.HideIgnoredInStats, state.config?.Behavior.IgnoreProcessList]),
  async () => {
    const d = day.value;
    // the apps that count in the statistics: the line leaves the others out like every card here
    const [times, used] = await Promise.all([api.appTimes(d), api.appUsage(d, d)]);
    const apps = new Map(used.map((a) => [a.app.id, a.app]));
    return { day: d, times: times.filter((t) => apps.has(t.id)), apps };
  },
  () => day.value === props.r.today,
);

/** A line of one or two hours would be all width and no day. */
const MIN_HOURS = 6;
const span = computed(() => {
  const v = data.value;
  if (!v?.times.length) return null;
  const from = stampOf(v.day) + dayStart.value * HOUR;
  const last = Math.ceil((Math.max(...v.times.map((t) => t.end)) - from) / HOUR);
  const first = Math.max(0, Math.floor((v.times[0].start - from) / HOUR));
  const b = Math.min(24, Math.max(last, first + MIN_HOURS));
  const a = Math.max(0, Math.min(first, b - MIN_HOURS));
  return { from: from + a * HOUR, to: from + b * HOUR, hours: Array.from({ length: b - a + 1 }, (_, i) => ({ h: a + i, at: (100 * i) / (b - a) })) };
});
const item = (id: number) => {
  const a = data.value?.apps.get(id);
  return a && { name: displayName(a), iconFile: a.iconFile ?? "", color: props.color(a) };
};
/** Most time first; what has no room next to the title is not shown (BCard). */
const legend = computed(() => {
  const secs = new Map<number, number>();
  for (const t of data.value?.times ?? []) secs.set(t.id, (secs.get(t.id) ?? 0) + t.used);
  return [...secs].sort((p, q) => q[1] - p[1]).slice(0, 12).map(([id]) => ({ id, ...item(id)! }));
});
const only = ref<number>();
const off = computed(() => state.config?.Behavior.IsTimelineEnabled === false);
</script>

<template>
  <BCard :title="tx('ov.line.title')">
    <template #meta>
      <button v-for="a in legend" :key="a.id" type="button" class="lg" @mouseenter="only = a.id" @mouseleave="only = undefined" @click="open(a.id)">
        <AppIcon :file="a.iconFile" :name="a.name" :size="14" :radius="3" /><span class="truncate">{{ a.name }}</span>
      </button>
    </template>
    <template v-if="r.mode !== 'day'" #right>
      <span class="nav">
        <IconButton icon="left" size="sm" :title="tx('period.goPrev')" :disabled="day <= r.start" @click="step(-1)" />
        <span class="dl tnum">{{ dateText("date.mdw", day) }}</span>
        <IconButton icon="right" size="sm" :title="tx('period.goNext')" :disabled="day >= r.refDay" @click="step(1)" />
      </span>
    </template>
    <Skeleton v-if="!data" height="100%" :radius="4" />
    <template v-else-if="span">
      <TimeStrip class="track" :times="data.times" :from="span.from" :to="span.to" :icon="16" :item="item" :only="only" @open="open" />
      <div class="ax tnum"><span v-for="x in span.hours" :key="x.h" :style="{ left: x.at + '%' }">{{ hourNum(x.h) }}</span></div>
    </template>
    <div v-else class="none">
      <template v-if="off">{{ tx("ov.line.off") }}<button type="button" class="link" @click="router.push('/settings#timeline')">{{ tx("ov.line.turnOn") }}</button></template>
      <template v-else>{{ tx(data.apps.size ? "ov.line.none" : "common.noRecords") }}</template>
    </div>
  </BCard>
</template>

<style scoped>
.lg {
  all: unset;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  max-width: 128px;
  height: 18px;
  font-size: 11px;
  color: var(--muted-foreground);
  cursor: pointer;
}
.lg:first-of-type {
  margin-left: 6px;
}
.lg:hover,
.lg:focus-visible {
  color: var(--foreground);
}
/* the buttons are higher than the line of the title and must not move what is below it */
.nav {
  display: flex;
  align-items: center;
  gap: 2px;
  height: 18px;
}
.dl {
  min-width: 84px;
  font-size: 11px;
  text-align: center;
  white-space: nowrap;
}
.track {
  flex: 1;
  min-height: 0;
}
.ax {
  position: relative;
  flex: none;
  height: 12px;
  margin-top: 2px;
  font-size: 10px;
  line-height: 12px;
  color: var(--muted-foreground);
}
.ax span {
  position: absolute;
  transform: translateX(-50%);
}
.none {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.link {
  all: unset;
  color: var(--primary-text);
  cursor: pointer;
}
.link:hover,
.link:focus-visible {
  text-decoration: underline;
}
</style>
