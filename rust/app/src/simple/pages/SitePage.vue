<script setup lang="ts">
// 网站 (Views/WebSiteDetailPage): what it is, its time in a period, and the pages that were open.
import { computed, ref, shallowRef, watch } from "vue";
import { t, tn } from "../../i18n";
import SortedBy from "../../components/SortedBy.vue";
import { api, type PageVisit, type WebSite } from "../../lib/api";
import { fail } from "../../lib/store";
import { addDays, parseYmd, sameDay, today, ymd } from "../../lib/time";
import { copyText } from "../../lib/ui";
import { catsOf, latest, onOutside, own, siteRow, type Series } from "../data";
import { categoryItems, editAlias, setIgnored } from "../menus";
import { ask, done, openMenu } from "../msg";
import { onF5 } from "../page";
import { usePeriod } from "../period";
import { dayText, dur, hourText } from "../text";
import Columns from "../ui/Columns.vue";
import DateRow from "../ui/DateRow.vue";
import Empty from "../ui/Empty.vue";
import Ico from "../ui/Ico.vue";
import Img from "../ui/Img.vue";
import Pick from "../ui/Pick.vue";
import Scroll from "../ui/Scroll.vue";
import Tabs from "../ui/Tabs.vue";

const props = defineProps<{ id: string }>();
const id = Number(props.id);
/** undefined: being read, null: there is none. */
const site = shallowRef<WebSite | null>();
const ignore = ref({ ignored: false, byRegex: false });
const [readSite, readTime] = [latest(), latest()];
const loadSite = () =>
  void readSite(
    async () => {
      const s = await api.site(id);
      return { s, ig: s && (await api.urlIgnoreState(s.domain)) };
    },
    ({ s, ig }) => {
      site.value = s;
      if (ig) ignore.value = ig;
    },
  );
const period = usePeriod();
const d = shallowRef<{ names: string[]; series: Series[]; pages: PageVisit[] } | null>(null);
/** Rows of 浏览详情 that exist; more of them come while it is scrolled. */
const some = ref(60);
async function load() {
  const { start, end } = period.range.value;
  const [a, b, step, names] = [ymd(start), ymd(end), period.step.value, period.names.value];
  await readTime(
    () => Promise.all([api.webSeries(step, a, b, id), api.pageVisits(a, b, id)]),
    ([l, pages]) => {
      some.value = 60;
      d.value = { names, series: [{ name: "", color: "", values: l.map((x) => x.seconds) }], pages: pages.sort((x, y) => y.id - x.id) };
    },
  );
}
loadSite();
void load();
watch(period.at, () => void load());
onF5(() => void load());
onOutside(() => {
  loadSite();
  void load();
});
const scroll = ref<InstanceType<typeof Scroll>>();
function look() {
  const v = scroll.value?.view;
  if (v && v.scrollTop + v.clientHeight > v.scrollHeight - 2000 && some.value < (d.value?.pages.length ?? 0)) some.value += 60;
}

const cats = computed(() => catsOf("site").map((c) => ({ value: c.id, label: c.name, icon: c.iconFile })));
const hasCat = computed(() => cats.value.some((c) => c.value === site.value?.categoryId));
const run = (f: () => Promise<unknown>) => () => void f().catch(fail);
const setCat = (c: number) =>
  run(async () => {
    await own(() => api.setSiteCategory([id], c));
    site.value = { ...site.value!, categoryId: c };
  })();
async function clearAll() {
  if (!(await ask(t("simple.clear.title"), t("simple.clear.site")))) return;
  await own(() => api.clearSite([id], { kind: "all" }));
  await load();
  done(t("simple.did"));
}
function menu(e: MouseEvent) {
  const s = site.value;
  if (!s) return;
  const { ignored, byRegex } = ignore.value;
  openMenu(e, [
    { label: t("simple.menu.openSite"), run: run(() => api.openUrl(s.domain)) },
    { label: t("set.srv.refresh"), run: () => void load() },
    "-",
    { label: t("simple.menu.category"), off: !cats.value.length, sub: categoryItems("site", s.categoryId, setCat) },
    { label: t("simple.menu.alias"), run: run(async () => (await editAlias(siteRow(s))) && (site.value = { ...s })) },
    "-",
    {
      label: t(ignored ? "simple.site.unignore" : "menu.ignoreSite"),
      off: byRegex,
      run: run(async () => {
        await setIgnored(siteRow(s), !ignored);
        ignore.value = { ignored: !ignored, byRegex };
        done(t("simple.site.did"));
      }),
    },
    { label: t("menu.clear"), run: run(clearAll) },
  ]);
}
const pageMenu = (e: MouseEvent, v: PageVisit) =>
  openMenu(e, [
    { label: t("apps.page.open"), run: run(() => api.openUrl(v.url)) },
    "-",
    { label: t("detail.pages.copyLink"), run: run(() => copyText(v.url)) },
    { label: t("apps.page.copyTitle"), run: run(() => copyText(v.title)) },
  ]);
/** 今天 10点 */
function when(v: PageVisit) {
  const day = parseYmd(v.logTime.slice(0, 10));
  const text = sameDay(day, today()) ? t("date.today") : sameDay(day, addDays(today(), -1)) ? t("date.yesterday") : dayText(day);
  return hourText(text, +v.logTime.slice(11, 13));
}
</script>

<template>
  <div class="o-p">
    <div class="o-h1 h">{{ t("common.site") }}</div>
    <Empty v-if="site === null" />
    <template v-else-if="site">
      <div class="who" @contextmenu.stop.prevent="menu">
        <Img class="im" :file="site.iconFile" :size="25" />
        <div class="tx">
          <span v-if="ignore.ignored || ignore.byRegex" class="off" :title="t('simple.site.offTip')"><Ico n="StatusCircleBlock" :size="12" />{{ t("simple.app.off") }}</span>
          <template v-if="site.alias">
            <div class="n" :title="t('simple.app.alias')">{{ site.alias }}</div>
            <div class="g al"><span :title="t('simple.site.domain')">{{ site.domain }}</span> ( <span :title="t('simple.site.name')">{{ site.title }}</span> )</div>
          </template>
          <template v-else>
            <div class="n" :title="t('simple.site.name')">{{ site.title || site.domain }}</div>
            <div class="g"><span :title="t('simple.site.domain')">{{ site.domain }}</span></div>
          </template>
          <Pick v-if="hasCat" class="cat" pad="0 10px" :height="30" :options="cats" :model-value="site.categoryId" :title="t('remind.kind.siteCategory')" :label="t('remind.kind.siteCategory')" @pick="setCat" />
          <SortedBy kind="site" :id="site.id" :category="site.categoryId" />
        </div>
      </div>
      <Tabs v-model="period.at.tab" class="tabs" :width="180" :items="[t('simple.by.day'), t('simple.by.week'), t('simple.by.month'), t('simple.by.year')]" />
      <DateRow :of="period" />
      <div class="o-wrap two">
        <div class="part">
          <div class="cap">{{ t("simple.time") }}</div>
          <div class="o-card cd"><Columns total :series="d?.series ?? null" :names="d?.names ?? []" :height="305" /></div>
        </div>
        <div class="part">
          <div class="cap">{{ t("simple.visits") }}</div>
          <div class="o-card cd">
            <div class="cnt">{{ tn("common.nPages", d?.pages.length ?? 0) }}</div>
            <Scroll v-if="d?.pages.length" ref="scroll" class="all" items @look="look">
              <div>
                <div v-for="(v, i) in d.pages.slice(0, some)" :key="i" class="vis" data-c="Page" @contextmenu.stop.prevent="pageMenu($event, v)">
                  <div class="in">
                    <Img :file="site.iconFile" />
                    <div class="tx">
                      <div class="pt">{{ v.title }}</div>
                      <div class="pu">{{ v.url }}</div>
                      <div class="o-row tg"><span :title="t('simple.site.when')">{{ when(v) }}</span><span class="th" :title="t('simple.site.long')">{{ dur(v.seconds) }}</span></div>
                    </div>
                  </div>
                </div>
              </div>
            </Scroll>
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
  display: flex;
  align-items: center;
  padding: 20px;
  border-radius: 12px;
  background: var(--o-panel);
}
.im {
  margin: 0 20px;
}
.tx {
  flex: 1;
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
  color: gray;
  overflow-wrap: anywhere;
}
.al {
  margin-top: 5px;
}
.t1 .cat {
  display: flex;
  width: max-content;
  margin-top: 10px;
}
.tabs {
  margin: 15px 0 5px;
}
.two {
  gap: 0 10px;
  margin: 0 -10px -10px 0;
}
.part {
  width: 680px;
  margin-bottom: 10px;
}
.cap {
  margin: 20px 0 10px;
  font-size: 14px;
  color: #5c5c5c;
}
.cd {
  padding: 20px;
}
.cnt {
  font-size: 14px;
}
.all {
  max-height: 800px;
  margin-top: 20px;
}
.vis {
  border: 2px solid transparent;
  border-radius: 21px;
  background-clip: padding-box;
}
.vis:hover {
  background-color: var(--o-hover);
}
.in {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 5px;
  border-bottom: 0.5px solid var(--o-split);
}
.pt {
  font-size: 14px;
  color: var(--o-default);
  overflow-wrap: anywhere;
}
.pu {
  margin-top: 2px;
  color: var(--o-sub);
  overflow-wrap: anywhere;
}
.tg {
  gap: 5px;
  margin-top: 10px;
}
.tg span {
  padding: 5px 10px;
  border-radius: 6px;
  background: color-mix(in srgb, var(--o-hover) 50%, transparent);
  color: var(--o-sub);
}
.tg .th {
  background: rgb(from var(--o-theme) r g b / 0.2);
  color: var(--o-theme);
}
</style>
