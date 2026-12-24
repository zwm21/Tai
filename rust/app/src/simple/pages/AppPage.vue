<script setup lang="ts">
// 应用 (Views/DetailPage): what it is, its time in a period, and month by month.
import { computed, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { dateText } from "../../i18n/fmt";
import SortedBy from "../../components/SortedBy.vue";
import { api, type App } from "../../lib/api";
import { fail, state } from "../../lib/store";
import { rangeOf, today, ymd } from "../../lib/time";
import { copyText } from "../../lib/ui";
import { appRow, catsOf, latest, onOutside, own, type Series } from "../data";
import { categoryItems, editAlias, openFolder, setIgnored, setWhite } from "../menus";
import { ask, done, openMenu, say, wrong } from "../msg";
import { onF5 } from "../page";
import { untilToday, usePeriod } from "../period";
import { askDays, dur } from "../text";
import Btn from "../ui/Btn.vue";
import Columns from "../ui/Columns.vue";
import DateRow from "../ui/DateRow.vue";
import Empty from "../ui/Empty.vue";
import Ico from "../ui/Ico.vue";
import Img from "../ui/Img.vue";
import MonthBar from "../ui/MonthBar.vue";
import MonthGrid from "../ui/MonthGrid.vue";
import Pick from "../ui/Pick.vue";
import Tabs from "../ui/Tabs.vue";

const props = defineProps<{ id: string }>();
const router = useRouter();
const id = Number(props.id);
/** undefined: being read, null: there is none. */
const app = shallowRef<App | null>();
const linked = shallowRef<App[]>([]);
/** An expression in 忽略应用 matches it: nothing to switch here. */
const regex = ref(false);
const [readApp, readChart, readMonth] = [latest(), latest(), latest()];
function loadApp() {
  void readApp(
    async () => {
      const a = await api.app(id);
      const l = a && state.config!.Links.find((l) => l.ProcessList.includes(a.name));
      const [ig, all] = await Promise.all([a ? api.appIgnoreState(a.name, a.file) : null, l ? api.allApps() : []]);
      return { a, ig, linked: all.filter((x) => l!.ProcessList.includes(x.name) && x.id !== id) };
    },
    (r) => {
      app.value = r.a;
      regex.value = !!r.ig?.byRegex;
      linked.value = r.linked;
    },
  );
}
const period = usePeriod();
const chart = shallowRef<{ names: string[]; series: Series[]; max: number } | null>(null);
function loadChart() {
  const { start, end } = period.range.value;
  const [step, names, max] = [period.step.value, period.names.value, period.at.tab ? 0 : 3600];
  void readChart(
    () => api.appSeries(step, ymd(start), ymd(end), id),
    (l) => (chart.value = { names, max, series: [{ name: "", color: "", values: l.map((x) => x.seconds) }] }),
  );
}
const month = ref(today());
untilToday(month);
const days = shallowRef<{ month: Date; by: Map<string, number>; sum: number; all: number; back: number; best: { day: string; secs: number } | null } | null>(null);
async function loadMonth() {
  const m = month.value;
  const r = rangeOf("month", m);
  const [a, b] = [ymd(r.start), ymd(r.end)];
  await readMonth(
    () => Promise.all([api.appSeries("day", a, b, id), api.appSeries("day", a, b), api.backgroundDays(a, b)]),
    ([own, all, back]) => {
      const sum = (l: { seconds: number }[]) => l.reduce((s, x) => s + x.seconds, 0);
      const used = own.filter((x) => x.seconds > 0);
      const top = used.reduce<(typeof used)[number] | null>((p, x) => (p && p.seconds >= x.seconds ? p : x), null);
      days.value = { month: m, by: new Map(used.map((x) => [x.time.slice(0, 10), x.seconds])), sum: sum(own), all: sum(all), back: sum(back.days.filter((x) => x.id === id)), best: top && { day: top.time.slice(8, 10), secs: top.seconds } };
    },
  );
}
const load = () => Promise.all([loadChart(), loadMonth()]);
loadApp();
void load();
watch(period.at, loadChart);
watch(month, () => void loadMonth());
onF5(() => void load());
onOutside(() => {
  loadApp();
  void load();
});

const cats = computed(() => catsOf("app").map((c) => ({ value: c.id, label: c.name, icon: c.iconFile })));
const hasCat = computed(() => cats.value.some((c) => c.value === app.value?.categoryId));
const ignored = computed(() => !!app.value && state.config!.Behavior.IgnoreProcessList.includes(app.value.name));
const run = (f: () => Promise<unknown>) => () => void f().catch(fail);
const setCat = (c: number) =>
  run(async () => {
    await own(() => api.setAppCategory([id], c));
    app.value = { ...app.value!, categoryId: c };
  })();
const block = (on: boolean) =>
  run(async () => {
    await setIgnored(appRow(app.value!), on);
    done(t(on ? "simple.app.nowIgnored" : "simple.app.nowNot"));
  })();
async function start(file: string) {
  if (!file || !(await api.fileExists(file))) return wrong(t("simple.app.gone"));
  await api.openPath(file);
}
async function clearAll() {
  if (!(await ask(t("simple.clear.title"), t("simple.clear.app")))) return;
  await own(() => api.clearApp(id, { kind: "all" }));
  await load();
  done(t("simple.did"));
}
async function clearMonth() {
  const m = month.value;
  if (!(await ask(t("simple.clear.title"), askDays(t("simple.clear.month", { month: dateText("date.ym", m) }))))) return;
  say(t("simple.clear.busy"), "info", "Accept");
  const r = rangeOf("month", m);
  await own(() => api.clearApp(id, { kind: "range", start: ymd(r.start), end: ymd(r.end) }));
  await loadMonth();
  say(t("common.cleared"), "info", "Accept");
}
const refresh = { label: t("set.srv.refresh"), run: () => void load() };
function menu(e: MouseEvent) {
  const a = app.value;
  if (!a) return;
  const white = state.config!.Behavior.ProcessWhiteList.includes(a.name);
  openMenu(e, [
    { label: t("menu.launch"), run: run(() => start(a.file)) },
    "-",
    refresh,
    "-",
    { label: t("simple.menu.category"), off: !cats.value.length, sub: categoryItems("app", a.categoryId, setCat) },
    { label: t("simple.menu.alias"), run: run(async () => (await editAlias(appRow(a))) && (app.value = { ...a })) },
    "-",
    { label: t("simple.app.copyName"), run: run(() => copyText(a.name)) },
    { label: t("simple.app.copyFile"), run: run(() => copyText(a.file)) },
    { label: t("menu.appFolder"), run: run(() => openFolder(a.file)) },
    "-",
    { label: t("menu.clear"), run: run(clearAll) },
    {
      label: t(white ? "simple.menu.whiteRemove" : "simple.menu.whiteAdd"),
      run: run(async () => {
        await setWhite(a.name, !white);
        done(t(white ? "simple.white.removed" : "simple.white.added", { name: a.description || a.name }));
      }),
    },
  ]);
}
</script>

<template>
  <div class="o-p" @contextmenu.prevent="openMenu($event, [refresh])">
    <div class="o-h1 h">{{ t("common.app") }}</div>
    <Empty v-if="app === null" />
    <template v-else-if="app">
      <div class="who" @contextmenu.stop.prevent="menu">
        <Img class="im" :file="app.iconFile" :size="25" />
        <div class="tx">
          <span v-if="regex || ignored" class="off" :title="t('simple.app.offTip')"><Ico n="StatusCircleBlock" :size="12" />{{ t(regex ? "simple.app.offRegex" : "simple.app.off") }}</span>
          <template v-if="app.alias">
            <div class="n" :title="t('simple.app.alias')">{{ app.alias }}</div>
            <div class="g"><span :title="t('simple.app.process')">{{ app.name }}</span> ( <span :title="t('simple.app.about')">{{ app.description }}</span> )</div>
          </template>
          <template v-else>
            <div class="n" :title="t('simple.app.about')">{{ app.description || app.name }}</div>
            <div class="g"><span :title="t('simple.app.process')">{{ app.name }}</span></div>
          </template>
          <div class="g" :title="t('simple.app.file')">{{ app.file }}</div>
          <Pick v-if="hasCat" class="cat" pad="0 10px" :height="30" :options="cats" :model-value="app.categoryId" :title="t('nav.categories')" :label="t('nav.categories')" @pick="setCat" />
          <SortedBy kind="app" :id="app.id" :category="app.categoryId" />
        </div>
        <div class="rt">
          <Btn v-if="!regex" class="bl" :width="120" :icon="ignored ? 'Remove' : 'StatusCircleBlock'" @click="block(!ignored)">{{ t(ignored ? "menu.unignore" : "menu.ignoreApp") }}</Btn>
          <div v-if="linked.length" class="ln" :title="t('set.sec.links')"><Img v-for="a in linked" :key="a.id" :file="a.iconFile" :size="20" :title="a.description || a.name" @click="router.push(`/app/${a.id}`)" /></div>
        </div>
      </div>
      <div class="o-wrap two">
        <div class="part">
          <div class="cap">{{ t("simple.time") }}</div>
          <div class="o-card c1">
            <Tabs v-model="period.at.tab" class="tabs" :width="180" :items="[t('simple.by.day'), t('simple.by.week'), t('simple.by.month'), t('simple.by.year')]" />
            <DateRow :of="period" />
            <Columns class="chart" total :series="chart?.series ?? null" :names="chart?.names ?? []" :max="chart?.max" :height="305" />
          </div>
        </div>
        <div class="part end">
          <div class="cap">{{ t("simple.month") }}</div>
          <div class="o-card c2">
            <MonthBar v-model="month" />
            <Btn class="clr" kind="danger" icon="Delete" :width="120" :title="t('simple.clear.monthTip')" @click="run(clearMonth)()">{{ t("simple.clear.monthBtn") }}</Btn>
            <div class="mo">
              <MonthGrid :month="days?.month ?? month" :days="days?.by ?? new Map()" />
              <div>
                <div class="bx">
                  <div class="l1">{{ t("simple.month.sum") }} <b>{{ dur(days?.sum ?? 0) }}</b></div>
                  <div class="l2">{{ days?.best ? t("simple.month.longest", { d: days.best.day, dur: dur(days.best.secs) }) : t("common.noData") }}</div>
                  <div v-if="days?.back" class="l2">{{ t("simple.month.back", { dur: dur(days.back) }) }}</div>
                  <Ico n="DateTimeMirrored" :size="30" />
                </div>
                <div class="bx b2">
                  <div class="l1">{{ t("simple.month.share") }}</div>
                  <div class="big">{{ days?.all ? `${((days.sum / days.all) * 100).toFixed(2)}%` : t("common.noData") }}</div>
                  <Ico n="ReportDocument" :size="30" />
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.h {
  margin-bottom: 20px;
}
.who {
  display: grid;
  grid-template-columns: 100px 9fr 3fr;
  align-items: center;
  padding: 20px 0;
  border-radius: 12px;
  background: var(--o-panel);
}
.im {
  justify-self: center;
}
.tx {
  min-width: 0;
}
.off {
  display: flex;
  align-items: center;
  gap: 5px;
  width: fit-content;
  margin-bottom: 5px;
  padding: 4px 10px;
  border-radius: 4px;
  background: var(--o-danger);
  color: #ffffff;
}
.n {
  font-size: 18px;
  overflow-wrap: anywhere;
}
.g {
  margin-top: 5px;
  color: gray;
  overflow-wrap: anywhere;
}
.t1 .cat {
  display: flex;
  width: max-content;
  margin-top: 10px;
}
.rt {
  position: relative;
  align-self: stretch;
}
.bl {
  margin: 0 20px 0 auto;
}
.ln {
  position: absolute;
  right: 10px;
  bottom: 0;
  display: flex;
}
.ln > * {
  margin: 0 2px;
}
.two {
  gap: 0 10px;
  margin: 0 -10px -10px 0;
}
.part {
  width: 680px;
}
.end {
  align-self: flex-end;
}
.cap {
  margin: 20px 0 10px;
  font-size: 14px;
  color: #5c5c5c;
}
.c1 {
  padding: 20px;
}
.tabs {
  margin-top: -10px;
}
.chart {
  margin-top: 20px;
}
.c2 {
  position: relative;
  padding: 20px;
  border-radius: 12px;
}
.clr {
  position: absolute;
  right: 20px;
  top: 20px;
}
.mo {
  display: grid;
  grid-template-columns: 256px 1fr;
  margin-top: 20px;
}
.bx {
  position: relative;
  padding: 15px;
  border-radius: 10px;
  background: rgb(from var(--o-theme) r g b / 0.08);
  font-size: 14px;
}
.bx .o-ic {
  position: absolute;
  right: 15px;
  bottom: 15px;
  color: var(--o-theme);
  opacity: 0.5;
}
.l1 {
  color: var(--o-sub);
}
b {
  font-size: 16px;
  font-weight: 400;
  color: var(--o-default);
}
.l2 {
  margin-top: 5px;
}
.b2 {
  margin-top: 10px;
}
.big {
  margin-top: 10px;
  font-size: 24px;
  color: var(--o-default);
}
</style>
