<script setup lang="ts">
// 统计 (Views/ChartPage).
import { computed, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { api, type CategoryTotal, type Summary, type WebSummary } from "../../lib/api";
import { addDays, addMonths, hourKey, rangeOf, today, ymd, type Range } from "../../lib/time";
import { byMonth, catSeries, catsOf, latest, onOutside, usage, usageInHour, type Kind, type Row, type Series } from "../data";
import { rowMenu } from "../menus";
import { onF5 } from "../page";
import { usePeriod } from "../period";
import { dayText, hoursText, hourText, monthText } from "../text";
import Columns from "../ui/Columns.vue";
import DateRow from "../ui/DateRow.vue";
import Diff from "../ui/Diff.vue";
import Empty from "../ui/Empty.vue";
import Figure from "../ui/Figure.vue";
import Img from "../ui/Img.vue";
import List from "../ui/List.vue";
import Pick from "../ui/Pick.vue";
import Pie from "../ui/Pie.vue";
import Radar from "../ui/Radar.vue";
import Tabs from "../ui/Tabs.vue";
import When from "../ui/When.vue";

const router = useRouter();
const kind = ref<Kind>("app");
const period = usePeriod();
const at = period.at;
const mode = ref<"stack" | "sum" | "side">("stack");

/** What it is compared with. The week always with the last one, also when that is on show, as in 1.x. */
const last = computed<Range>(() => {
  if (at.tab === 1) return rangeOf("week", addDays(today(), -7));
  if (at.tab === 2) return rangeOf("month", addMonths(at.month, -1));
  return at.tab === 3 ? rangeOf("year", addMonths(at.year, -12)) : rangeOf("day", addDays(at.day, -1));
});

interface Read {
  tab: number;
  names: string[];
  apps: Series[];
  all: number[];
  sum: Summary;
  sites: Series[];
  web: WebSummary;
  pie: CategoryTotal[];
}
const d = shallowRef<Read | null>(null);
const [top, topSites] = [shallowRef<Row[] | null>(null), shallowRef<Row[] | null>(null)];
const read = latest();
const col = ref(-1);
const webCol = ref(-1);
function load() {
  col.value = webCol.value = -1;
  const now = period.range.value;
  const [a, b, pa, pb] = [now.start, now.end, last.value.start, last.value.end].map(ymd);
  const [tab, step, names] = [at.tab, period.step.value, period.names.value];
  void read(
    () =>
      Promise.all([
        api.categorySeries(step, a, b),
        api.appSeries(step, a, b),
        api.appSummary(a, b, pa, pb),
        api.webCategorySeries(a, b),
        api.webSummary(a, b, pa, pb),
        api.webCategoryTotals(a, b),
        usage("app", now, 5),
        usage("site", now, 10),
      ]),
    ([cats, all, sum, webCats, web, pie, l, s]) => {
      d.value = { tab, names, apps: catSeries("app", cats), all: all.map((x) => x.seconds), sum, sites: catSeries("site", tab === 3 ? byMonth(webCats) : webCats), web, pie };
      [top.value, topSites.value] = [l, s];
    },
  );
}
load();
watch([at, mode], load);
onF5(load);
onOutside(load);

const total = computed(() => d.value?.all.reduce((a, b) => a + b, 0) ?? 0);
const series = computed<Series[] | null>(() => {
  if (!d.value) return null;
  return mode.value === "sum" ? [{ name: "", color: "", values: d.value.all }] : d.value.apps;
});
const radar = computed(() => (d.value?.apps ?? []).map((s) => ({ name: s.name, value: s.values.reduce((a, b) => a + b, 0) })));
const pie = computed(() =>
  (d.value?.pie ?? []).map((p) => {
    const c = catsOf("site").find((c) => c.id === p.categoryId);
    return { name: c?.name ?? t("cat.uncategorized"), color: c?.color ?? "#cccccc", value: p.seconds };
  }),
);

// ---- what was used in the chosen column
const [inCol, inWebCol] = [shallowRef<Row[] | null>(null), shallowRef<Row[] | null>(null)];
function pickCol(k: Kind, i: number, into: typeof inCol, run: ReturnType<typeof latest>) {
  into.value = null;
  if (i < 0) return;
  const { start } = period.range.value;
  const one = at.tab === 3 ? rangeOf("month", new Date(start.getFullYear(), i, 1)) : rangeOf("day", addDays(start, i));
  void run(
    () => (at.tab ? usage(k, one) : usageInHour(k, hourKey(start, i))),
    (l) => (into.value = l),
  );
}
const [readCol, readWebCol] = [latest(), latest()];
watch(col, (i) => pickCol("app", i, inCol, readCol));
watch(webCol, (i) => pickCol("site", i, inWebCol, readWebCol));
function when(i: number) {
  const { start } = period.range.value;
  if (!at.tab) return hourText(dayText(start), i);
  return at.tab === 3 ? monthText(new Date(start.getFullYear(), i, 1)) : dayText(addDays(start, i));
}

const kinds = computed(() => [
  { value: "app" as Kind, label: t("common.apps") },
  { value: "site" as Kind, label: t("common.sites") },
]);
const modes = computed(() => (["stack", "sum", "side"] as const).map((v) => ({ value: v, label: t(`simple.view.${v}`) })));
const open = (r: Row) => void router.push(`/${r.app ? "app" : "site"}/${r.id}`);
const menu = (e: MouseEvent, r: Row) => rowMenu(e, r, top, topSites, inCol, inWebCol);
</script>

<template>
  <div class="o-p">
    <div class="o-head">
      <span class="o-h1">{{ t("nav.stats") }}</span>
      <Pick v-model="kind" pad="5px 10px" :options="kinds" :label="t('nav.stats')" />
    </div>
    <Tabs v-model="at.tab" :width="180" :items="[t('simple.by.day'), t('simple.by.week'), t('simple.by.month'), t('simple.by.year')]" />
    <DateRow :of="period" class="date" />

    <template v-if="kind === 'app'">
      <div class="figs">
        <Figure icon="ScreenTime" :value="hoursText(total)" :unit="t('simple.unit.hours')" :label="t('simple.total')"><Diff v-if="d" :now="total" :last="d.sum.prevTotalSeconds" /></Figure>
        <Figure icon="Apps" :value="d?.sum.appCount ?? 0" :unit="t('simple.unit.count')" :label="t('simple.nApps')"><Diff v-if="d" count :now="d.sum.appCount" :last="d.sum.prevAppCount" /></Figure>
        <Figure icon="StockUp" :value="hoursText(d?.sum.top?.seconds ?? 0)" :unit="t('simple.unit.hours')" :label="t('simple.longest')" :title="d?.sum.top?.app.description">
          <Img v-if="d?.sum.top" :file="d.sum.top.app.iconFile" />
        </Figure>
      </div>
      <div class="o-wrap">
        <div class="o-card chart top">
          <Pick v-model="mode" pad="0" :height="30" tone="default" :options="modes" :label="t('nav.stats')" />
          <Columns v-model:chosen="col" pick legend :stack="mode === 'stack'" :series="series" :names="d?.names ?? []" :max="d && !d.tab ? 3600 : 0" :height="310" />
          <template v-if="col >= 0">
            <When class="when">{{ when(col) }}</When>
            <Empty v-if="inCol && !inCol.length" />
            <List v-else search class="sel" :rows="inCol ?? []" @open="open" @menu="menu" />
          </template>
        </div>
        <div class="half l">
          <div class="cap">{{ t("nav.categories") }}</div>
          <div class="o-card in radar"><Radar v-if="d" :items="radar" :size="230" /></div>
        </div>
        <div class="half r">
          <div class="cap">{{ t("simple.frequent") }}</div>
          <div class="o-card in"><List flat :rows="top" @open="open" @menu="menu" /></div>
        </div>
      </div>
    </template>

    <template v-else>
      <div class="figs">
        <Figure icon="Stopwatch" :value="hoursText(d?.web.totalSeconds ?? 0)" :unit="t('simple.unit.hours')" :label="t('simple.browsed')"><Diff v-if="d" :now="d.web.totalSeconds" :last="d.web.prevTotalSeconds" /></Figure>
        <Figure icon="WebSearch" :value="d?.web.sites ?? 0" :unit="t('simple.unit.count')" :label="t('simple.nSites')"><Diff v-if="d" count :now="d.web.sites" :last="d.web.prevSites" /></Figure>
        <Figure icon="Website" :value="d?.web.pages ?? 0" :unit="t('simple.unit.count')" :label="t('simple.nPages')"><Diff v-if="d" count :now="d.web.pages" :last="d.web.prevPages" /></Figure>
      </div>
      <div class="o-wrap web">
        <div class="o-card chart">
          <Columns v-model:chosen="webCol" pick legend stack :series="d?.sites ?? null" :names="d?.names ?? []" :height="305" />
          <template v-if="webCol >= 0">
            <When class="when w">{{ when(webCol) }}</When>
            <Empty v-if="inWebCol && !inWebCol.length" />
            <List v-else search class="sel" :icon="18" :rows="inWebCol ?? []" @open="open" @menu="menu" />
          </template>
        </div>
        <div class="o-card box l">
          <div class="h">{{ t("simple.shares") }}</div>
          <Pie v-if="d" class="pie" :items="pie" :size="100" />
        </div>
        <div class="o-card box r">
          <div class="h">{{ t("simple.frequent") }}</div>
          <List class="ten" :icon="18" :rows="topSites" @open="open" @menu="menu" />
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.date {
  margin-top: 15px;
}
.figs {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  width: 680px;
  margin-top: 22px;
}
.figs > :not(:first-child) {
  margin-left: 20px;
}
.o-wrap {
  gap: 0 10px;
  margin: 0 -10px -10px 0;
}
.web {
  gap: 10px;
  margin: 10px -10px 0 0;
}
.chart {
  width: 680px;
  padding: 20px;
}
.chart.top {
  margin-top: 10px;
}
.when {
  margin: 10px 0 5px;
}
.when.w {
  margin: 10px 0;
}
.sel {
  height: 300px;
}
.half {
  width: 350px;
  height: 400px;
  margin-bottom: 10px;
}
.half.r {
  width: 320px;
}
.cap {
  margin: 20px 0 10px;
  font-size: 15px;
  color: #5c5c5c;
}
.in {
  height: 350.05px;
  padding: 20px;
}
.radar {
  display: grid;
  place-items: center;
  padding: 40px 30px 30px;
}
.box {
  display: flex;
  flex-direction: column;
  width: 350px;
  height: 300px;
  padding: 20px;
}
.box.r {
  width: 320px;
}
.h {
  font-size: 14px;
  color: var(--o-default);
}
.pie {
  flex: 1;
  min-height: 0;
  margin-top: 20px;
}
.ten {
  flex: 1;
  margin-top: 10px;
}
</style>
