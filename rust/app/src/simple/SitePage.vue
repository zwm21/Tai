<script setup lang="ts">
// 网站详情 of 极简: what it is, its time in the period and month by month, and every page that was viewed.
import { computed, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { t, tn } from "../i18n";
import { dateText } from "../i18n/fmt";
import { api, type PageVisit } from "../lib/api";
import { catalogRange } from "../lib/catalog";
import { catInfos } from "../lib/categories";
import { useIconColor } from "../lib/iconColor";
import { fail, toast } from "../lib/store";
import { dur } from "../lib/time";
import { copyText, openMenu } from "../lib/ui";
import VirtualList from "../components/categories/VirtualList.vue";
import PeriodNav from "../components/PeriodNav.vue";
import SiteIdentity from "../components/sitedetail/SiteIdentity.vue";
import { Button, EmptyState } from "../components/ui";
import SHead from "./SHead.vue";
import SNone from "./SNone.vue";
import STime from "./STime.vue";
import { PERIODS, goBack, isLive, useData, useSel } from "./use";

const router = useRouter();
const id = Number(useRoute().params.id);
const { period, anchor, end, sel, set } = useSel("p", "week");

const { data, reload } = useData(
  () => id,
  async () => {
    const site = await api.site(id);
    return { site, ig: site && (await api.urlIgnoreState(site.domain).catch(() => null)) };
  },
);
const site = computed(() => data.value?.site ?? null);
const color = useIconColor(
  computed(() => site.value?.iconFile),
  computed(() => catInfos("site").find((c) => c.id && c.id === site.value?.categoryId)?.color ?? "var(--web)"),
);
const time = ref<InstanceType<typeof STime>>();
const back = () => goBack(router, "site", sel.value);

const { data: visits, busy, reload: reloadVisits } = useData(
  () => sel.value,
  async () => {
    const r = catalogRange(sel.value);
    return (await api.pageVisits(r.start, r.end, id)).map((v, key) => ({ ...v, key }));
  },
  () => isLive(sel.value),
);
const cleared = () => Promise.all([time.value?.reload(), reloadVisits()]);
/** Records are kept by the hour. */
const when = (v: PageVisit) => `${dateText("date.mdw", v.logTime.slice(0, 10))} ${v.logTime.slice(11, 13)}:00`;
const openPage = (v: PageVisit) => void api.openUrl(v.url).catch(fail);
function menu(ev: MouseEvent, v: PageVisit) {
  const copy = (s: string) => copyText(s).then(() => toast(t("common.copied")), fail);
  openMenu(ev, [
    { label: t("apps.page.open"), icon: "external", run: () => openPage(v) },
    { label: t("detail.pages.copyLink"), icon: "copy", run: () => copy(v.url) },
    { label: t("apps.page.copyTitle"), icon: "copy", disabled: !v.title, run: () => copy(v.title) },
  ]);
}
</script>

<template>
  <EmptyState v-if="data && !site" class="gone" icon="globe" :title="t('detail.missing.site')" :description="t('detail.missing.siteNote')">
    <template #action><Button size="sm" icon="left" @click="router.push('/data?tab=sites')">{{ t("detail.toList") }}</Button></template>
  </EmptyState>
  <div v-else class="sp">
    <SHead :title="t('simple.sitePage')" :back="t('simple.back')" @back="back">
      <template #right><PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" :periods="PERIODS" hotkeys /></template>
    </SHead>
    <template v-if="data && site">
      <SiteIdentity bar :site="site" :ig="data.ig" :domain="site.domain" :group="[id]" :sel="sel" @changed="reload" @cleared="cleared" />
      <STime ref="time" :site="site" :sel="sel" :color="color" @go="set" @cleared="cleared" />
      <section class="s-card" :class="{ 's-busy': busy }">
        <div class="s-ch"><h2>{{ t("simple.visits") }}</h2><span v-if="visits?.length" class="m tnum">{{ tn("simple.nVisits", visits.length) }}</span></div>
        <VirtualList v-if="visits?.length" class="vs" :style="{ height: `${Math.min(visits.length, 10) * 46}px` }" :items="visits" :row-height="46" :item-key="(v) => v.key">
          <template #default="{ item: v }">
            <button type="button" class="v" :title="`${v.title}\n${v.url}`" @click="openPage(v)" @contextmenu.prevent="menu($event, v)">
              <span class="tx"><span class="truncate">{{ v.title || v.url }}</span><span class="u truncate">{{ v.url }}</span></span>
              <span class="w tnum">{{ when(v) }}</span>
              <span class="s tnum">{{ dur(v.seconds) }}</span>
            </button>
          </template>
        </VirtualList>
        <SNone v-else-if="visits" kind="app" />
      </section>
    </template>
  </div>
</template>

<style scoped>
.gone {
  padding-top: 60px;
}
.vs {
  margin: 8px -8px -6px;
}
.v {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 0 10px;
  border-radius: 6px;
  text-align: left;
  font-size: 12.5px;
}
.v:hover {
  background: var(--hover);
}
.tx {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.u,
.w {
  font-size: 11px;
  color: var(--muted-foreground);
}
.w,
.s {
  flex: none;
  white-space: nowrap;
}
.s {
  min-width: 64px;
  text-align: right;
}
</style>
