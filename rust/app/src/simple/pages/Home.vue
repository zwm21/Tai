<script setup lang="ts">
// 概览 (Views/IndexPage).
import { computed, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { state } from "../../lib/store";
import { rangeOf, today } from "../../lib/time";
import { latest, onOutside, shuffled, usage, type Kind, type Row } from "../data";
import { rowMenu } from "../menus";
import { openMenu } from "../msg";
import { onF5 } from "../page";
import Cards from "../ui/Cards.vue";
import Ico from "../ui/Ico.vue";
import List from "../ui/List.vue";
import Pick from "../ui/Pick.vue";
import Tabs from "../ui/Tabs.vue";
import Tag from "../ui/Tag.vue";

const router = useRouter();
const tab = ref(0);
const more = ref<Kind>("app");
const [apps, sites, moreApps, moreSites] = [0, 0, 0, 0].map(() => shallowRef<Row[] | null>(null));
const read = latest();
function load() {
  const g = state.config!.General;
  const [first, rest] = [g.IndexPageFrequentUseNum + 1, g.IndexPageMoreNum + 1];
  const r = rangeOf(tab.value ? "week" : "day", today());
  for (const l of [apps, sites, moreApps, moreSites]) l.value = null;
  void read(
    () => Promise.all([usage("app", r, first), usage("site", r, first), usage("app", r, rest, first), usage("site", r, rest, first)]),
    ([a, s, ma, ms]) => {
      [apps.value, sites.value] = [a, s];
      [moreApps.value, moreSites.value] = [shuffled(ma), shuffled(ms)];
    },
  );
}
load();
watch(tab, load);
onF5(load);
onOutside(load);
const kinds = computed(() => [
  { value: "app" as Kind, label: t("common.apps") },
  { value: "site" as Kind, label: t("common.sites") },
]);
const open = (r: Row) => void router.push(`/${r.app ? "app" : "site"}/${r.id}`);
const menu = (e: MouseEvent, r: Row) => rowMenu(e, r, apps, sites, moreApps, moreSites);
</script>

<template>
  <div class="o-p home" @contextmenu.prevent="openMenu($event, [{ label: t('set.srv.refresh'), run: load }])">
    <div class="o-h1 h">{{ t("nav.overview") }}</div>
    <Tabs v-model="tab" :width="100" :items="[t('period.name.todayShort'), t('period.name.thisWeek')]" />
    <div class="sub">{{ t("simple.frequent") }}</div>
    <div class="two">
      <div class="o-card a">
        <Ico n="OEM" :size="80" class="big" />
        <Tag icon="Apps" class="tag">{{ t("common.apps") }}</Tag>
        <List flat :rows="apps" :icon="20" class="list" @open="open" @menu="menu" />
      </div>
      <div class="o-card w">
        <Ico n="WebSearch" :size="80" class="big" />
        <Tag icon="Website" tone="theme" class="tag">{{ t("common.sites") }}</Tag>
        <List flat :rows="sites" :icon="18" class="list" @open="open" @menu="menu" />
      </div>
    </div>
    <div class="o-row more">
      <span>{{ t("common.more") }}</span>
      <Pick v-model="more" pad="5px 10px" :options="kinds" :label="t('common.more')" />
    </div>
    <Cards :rows="more === 'app' ? moreApps : moreSites" @open="open" @menu="menu" />
  </div>
</template>

<style scoped>
.home {
  min-height: 532px;
}
.h {
  margin: 5px 0 20px;
}
.sub {
  margin: 10px 0;
  font-size: 14px;
  color: var(--o-sub);
}
.two {
  display: grid;
  grid-template-columns: 6fr 4fr;
  gap: 10px;
}
.two > div {
  position: relative;
  isolation: isolate;
  min-width: 0;
  padding: 10px;
}
.two > div::before {
  content: "";
  position: absolute;
  inset: 0;
  border-radius: inherit;
  background: rgb(from var(--o-panel) r g b / 0.7);
}
.two > .w::before {
  background: rgb(from var(--o-theme) r g b / 0.1);
}
.two > div {
  background: none;
}
.w {
  --o-icon-bg: rgb(from var(--o-theme) r g b / 0.2);
  --o-list-bar: rgb(from var(--o-theme) r g b / 0.6);
}
.big {
  position: absolute;
  z-index: -1;
  right: 10px;
  bottom: 10px;
  opacity: 0.1;
}
.w .big {
  color: var(--o-theme);
  opacity: 0.05;
}
.tag {
  position: relative;
  height: 28px;
  font-size: 10px;
}
.list {
  position: relative;
  margin-top: 5px;
}
.more {
  gap: 10px;
  margin: 20px 0 12px;
  font-size: 14px;
  color: var(--o-sub);
}
.more > :last-child {
  font-size: 12px;
}
</style>
