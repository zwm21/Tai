<script setup lang="ts">
// 统计 of 极简 = the one of Tai 1.x: three numbers, the columns in three views (a click lists what is in one), and below them
// the categories and what was used most.
import { computed, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import { num } from "../i18n/fmt";
import { api, type Summary, type WebSummary } from "../lib/api";
import { catalogRange, type CatalogItem } from "../lib/catalog";
import { catInfos } from "../lib/categories";
import type { CalloutContent } from "../lib/charts";
import { vsPrev } from "../lib/period";
import { fail } from "../lib/store";
import { dur, hourKey, parseYmd, selToQuery, spanDays, rangeOf, type Sel } from "../lib/time";
import AppIcon from "../components/AppIcon.vue";
import CatIcon from "../components/categories/CatIcon.vue";
import DonutChart from "../components/charts/DonutChart.vue";
import RadarChart from "../components/charts/RadarChart.vue";
import { catBars, slotRows, slotTitle, unitFor, type CatUnit } from "../components/overview/catBars";
import { sum } from "../components/overview/data";
import DeltaBadge from "../components/overview/DeltaBadge.vue";
import { deltaOf } from "../components/overview/fmt";
import ScreenChart from "../components/overview/ScreenChart.vue";
import PeriodNav from "../components/PeriodNav.vue";
import { avatarName } from "../components/web/webUtil";
import { IconButton, Segmented } from "../components/ui";
import KindSwitch from "./KindSwitch.vue";
import SHead from "./SHead.vue";
import SList from "./SList.vue";
import { PERIODS, isLive, loadItems, openItem, shown, usageItems, used, useData, useKind, useSel } from "./use";

const router = useRouter();
const { period, anchor, end, sel } = useSel("p", "day");
const kind = useKind("tab");

/** A year has its twelve months, like in Tai 1.x. */
function unitOf(s: Sel): CatUnit {
  if (s.period === "year") return "month";
  const n = spanDays(rangeOf(s.period, s.anchor, s.end));
  return n === 1 ? "hour" : unitFor(n);
}
const { data, busy, reload } = useData(
  () => [kind.value, sel.value],
  async () => {
    const k = kind.value;
    const s = sel.value;
    const r = catalogRange(s);
    const unit = unitOf(s);
    const app = k === "app";
    const [items, buckets, all, late] = await Promise.all([
      loadItems(k, s),
      app ? api.categorySeries(unit === "hour" ? "hour" : "day", r.start, r.end) : api.webCategorySeries(r.start, r.end),
      (app ? api.appSummary : api.webSummary)(r.start, r.end, r.prevStart, r.prevEnd) as Promise<Summary | WebSummary>,
      // a running period is compared with the same part of the one before: without the later hours of its last day
      r.prevCutHour === null ? [] : (app ? api.appSeries : api.webSeries)("hour", r.prevEnd, r.prevEnd),
    ]);
    const prev = all.prevTotalSeconds - sum(late.slice(r.prevCutHour ?? 24).map((b) => b.seconds));
    return { kind: k, sel: s, live: r.live, unit, items, buckets, all, prev };
  },
  () => isLive(sel.value),
);

// ------------------------------------------------------------------ numbers
const count = (n: number, was: number) => {
  const d = n - was;
  return { dir: d > 0 ? ("up" as const) : d < 0 ? ("down" as const) : ("flat" as const), text: d ? `${d > 0 ? "+" : "−"}${num(Math.abs(d))}` : t("ui.delta.same") };
};
const top = computed(() => shown(data.value?.items ?? []));
const stats = computed(() => {
  const d = data.value;
  if (!d) return [];
  const app = d.kind === "app";
  const list = used(d.items);
  const prev = d.items.filter((i) => i.prev > 0).length;
  const total = { label: t(app ? "simple.total" : "simple.browsed"), value: dur(d.all.totalSeconds), delta: deltaOf(d.all.totalSeconds, d.prev) };
  const n = { label: t(app ? "simple.nApps" : "simple.nSites"), value: num(list.length), delta: prev ? count(list.length, prev) : null };
  if (app) return [total, n];
  const w = d.all as WebSummary;
  // how many pages it was by this time of the day before is not known
  return [total, n, { label: t("simple.nPages"), value: num(w.pages), delta: d.live || !w.prevPages ? null : count(w.pages, w.prevPages) }];
});
const vs = computed(() => (data.value ? vsPrev(data.value.sel) : ""));
const open = (i: CatalogItem) => openItem(router, kind.value, i, sel.value);

// ------------------------------------------------------------------ columns
type View = "stack" | "sum" | "side";
const view = ref<View>("stack");
const views = computed(() => (["stack", "sum", "side"] as const).map((v) => ({ value: v, label: t(`simple.view.${v}`) })));
const bars = computed(() => (data.value ? catBars(data.value.kind, data.value.buckets, data.value.unit) : null));
const layers = computed(() => {
  const b = bars.value;
  if (!b) return [];
  return view.value === "sum" ? [{ id: 0, name: t("simple.total"), color: kind.value === "app" ? "var(--primary)" : "var(--web)", values: b.slots.map((s) => s.total) }] : b.layers;
});
/** Of the bars that are over and have something in them. */
const avg = computed(() => {
  const b = bars.value;
  if (!b || b.unit === "hour") return 0;
  const now = catalogRange(sel.value).dataEnd;
  const v = b.slots.filter((s) => s.total > 0 && !(data.value?.live && s.s <= now && now <= s.e)).map((s) => s.total);
  return v.length > 1 ? sum(v) / v.length : 0;
});
function callout(i: number): CalloutContent | null {
  const b = bars.value;
  if (!b?.slots[i]?.total) return null;
  return { value: dur(b.slots[i].total), label: slotTitle(b, i), rows: view.value === "sum" ? [] : slotRows(b, i, 8) };
}

/** The column that is listed below. */
const picked = ref<number | null>(null);
const inside = shallowRef<CatalogItem[] | null>(null);
watch([kind, sel], () => (picked.value = null));
watch([picked, bars], async ([i, b], [was]) => {
  if (i !== was) inside.value = null;
  const s = i === null ? null : b?.slots[i];
  if (!b || !s || i === null) return;
  const app = kind.value === "app";
  try {
    const rows = await (b.unit === "hour" ? (app ? api.appUsageInHour : api.siteUsageInHour)(hourKey(parseYmd(s.s), i)) : (app ? api.appUsage : api.siteUsage)(s.s, s.e));
    if (picked.value === i && bars.value === b) inside.value = usageItems(kind.value, rows);
  } catch (e) {
    fail(e);
  }
});
/** The period that the pages of the listed items open with. */
const pickSel = computed<Sel>(() => {
  const b = bars.value;
  const s = picked.value === null ? null : b?.slots[picked.value];
  return !s || b!.unit === "hour" ? sel.value : { period: b!.unit as "day" | "week" | "month", anchor: parseYmd(s.s), end: null };
});
const pickTitle = computed(() => {
  const b = bars.value;
  if (!b || picked.value === null || !b.slots[picked.value]) return "";
  return `${slotTitle(b, picked.value)} · ${dur(b.slots[picked.value].total)}`;
});

// ------------------------------------------------------------------ categories
const shares = computed(() => {
  const b = bars.value;
  if (!b) return [];
  const infos = new Map(catInfos(data.value!.kind).map((c) => [c.id, c]));
  return b.layers.map((l) => ({ key: l.id, label: l.name, value: l.total, color: l.color, icon: infos.get(l.id)?.iconFile ?? "" })).sort((x, y) => y.value - x.value);
});
const radar = computed(() => kind.value === "app" && shares.value.length >= 3);
function toData() {
  void router.push({ path: "/data", query: { ...selToQuery(sel.value, "p", "day"), tab: `${kind.value}s` } });
}
</script>

<template>
  <div class="sp">
    <SHead :title="t('nav.stats')">
      <KindSwitch v-model="kind" />
      <template #right><PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" :periods="PERIODS" hotkeys /></template>
    </SHead>

    <div v-if="data" class="three" :class="{ 's-busy': busy }">
      <section v-for="s in stats" :key="s.label" class="s-card st">
        <span class="l">{{ s.label }}</span>
        <span class="v tnum">{{ s.value }}</span>
        <span class="vs">
          <template v-if="s.delta">{{ vs }}<DeltaBadge v-bind="s.delta" /></template>
        </span>
      </section>
      <component :is="top[0] ? 'button' : 'section'" v-if="data.kind === 'app'" class="s-card st" :class="{ go: top[0] }" @click="top[0] && open(top[0])">
        <span class="l">{{ t("simple.longest") }}</span>
        <span class="v tnum">{{ dur(top[0]?.period ?? 0) }}</span>
        <span v-if="top[0]" class="vs"><AppIcon :file="top[0].iconFile || undefined" :name="top[0].site ? avatarName(top[0].key) : top[0].name" :size="16" /><span class="truncate">{{ top[0].name }}</span></span>
      </component>
    </div>

    <section v-if="data && bars" class="s-card" :class="{ 's-busy': busy }">
      <div class="s-ch">
        <Segmented v-model="view" :options="views" size="sm" />
        <span v-if="avg" class="m">{{ t(`simple.avg.${bars.unit as "day" | "week" | "month"}`, { dur: dur(avg) }) }}</span>
        <span v-if="picked === null && data.all.totalSeconds" class="r m">{{ t("simple.pickHint") }}</span>
      </div>
      <ScreenChart
        class="ch"
        :hourly="bars.unit === 'hour'"
        :labels="bars.labels"
        :layers="layers"
        :grouped="view === 'side'"
        :shade="bars.shade"
        :callout="callout"
        :selected="picked"
        :height="240"
        @pick="(i: number) => (picked = picked === i || !bars?.slots[i]?.total ? null : i)"
      />
      <div v-if="view !== 'sum' && bars.layers.length" class="lg">
        <span v-for="s in shares" :key="s.key">
          <i :style="{ background: s.color }" /><CatIcon v-if="s.icon" :id="s.key" :icon-file="s.icon" :size="14" />{{ s.label }}<em class="tnum">{{ dur(s.value) }}</em>
        </span>
      </div>
      <div v-if="picked !== null" class="in">
        <div class="s-ch">
          <h2>{{ pickTitle }}</h2>
          <IconButton class="r" icon="close" size="sm" :title="t('common.close')" @click="picked = null" />
        </div>
        <SList class="s-rows" :kind="kind" :items="inside ?? []" :sel="pickSel" :max="8" :loading="!inside" more @changed="reload" />
      </div>
    </section>

    <div v-if="data && data.all.totalSeconds" class="half" :class="{ 's-busy': busy }">
      <section class="s-card">
        <div class="s-ch"><h2>{{ t("simple.shares") }}</h2></div>
        <RadarChart v-if="radar" :axes="shares.map((s) => s.label)" :series="[{ name: t('simple.total'), values: shares.map((s) => s.value), color: 'var(--primary)' }]" :format="dur" :height="252" />
        <DonutChart v-else :data="shares" pie legend="right" legend-value="both" :format="dur" :height="252" />
      </section>
      <section class="s-card">
        <div class="s-ch">
          <h2>{{ t("simple.frequent") }}</h2>
          <button type="button" class="s-link r" @click="toData">{{ t("simple.showAll", { n: used(data.items).length }) }}</button>
        </div>
        <SList class="s-rows" :kind="kind" :items="top" :sel="sel" :max="5" @changed="reload" />
      </section>
    </div>
  </div>
</template>

<style scoped>
.three {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
}
.st {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  text-align: left;
}
.go:hover {
  background: color-mix(in oklab, var(--foreground) 3%, var(--card));
}
.l {
  font-size: 12px;
  color: var(--muted-foreground);
}
.v {
  margin: 4px 0 6px;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: var(--fw-num);
  line-height: 28px;
  letter-spacing: -0.01em;
}
.vs {
  display: flex;
  align-items: center;
  gap: 6px;
  max-width: 100%;
  height: 18px;
  font-size: 11.5px;
  color: var(--muted-foreground);
  white-space: nowrap;
}
.ch {
  margin-top: 10px;
}
.lg {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 16px;
  margin-top: 10px;
  font-size: 12px;
}
.lg span {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.lg i {
  width: 8px;
  height: 8px;
  border-radius: 2px;
}
.lg em {
  font-style: normal;
  color: var(--muted-foreground);
}
.in {
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.half {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}
</style>
