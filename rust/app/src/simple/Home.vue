<script setup lang="ts">
// 概览 of 极简 = the one of Tai 1.x: 最为频繁 (应用 | 网站 side by side) and 更多 as cards. How many: 设置 › 概览.
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import type { CatalogKind } from "../lib/api";
import type { CatalogItem } from "../lib/catalog";
import { state } from "../lib/store";
import { dur } from "../lib/time";
import AppIcon from "../components/AppIcon.vue";
import Icon from "../components/Icon.vue";
import PeriodNav from "../components/PeriodNav.vue";
import { avatarName } from "../components/web/webUtil";
import KindSwitch from "./KindSwitch.vue";
import SHead from "./SHead.vue";
import SList from "./SList.vue";
import SNone from "./SNone.vue";
import { PERIODS, isLive, itemMenu, loadItems, openItem, shown, useData, useSel } from "./use";

const router = useRouter();
const { period, anchor, end, sel } = useSel("r", "day");
const { data, busy, reload } = useData(
  () => sel.value,
  async () => {
    const [app, site] = await Promise.all([loadItems("app", sel.value), loadItems("site", sel.value)]);
    return { app: shown(app), site: shown(site) };
  },
  () => isLive(sel.value),
);
const list = (k: CatalogKind): CatalogItem[] => data.value?.[k] ?? [];
const nTop = computed(() => (state.config?.General.IndexPageFrequentUseNum ?? 2) + 1);
const nMore = computed(() => (state.config?.General.IndexPageMoreNum ?? 11) + 1);

const moreKind = ref<CatalogKind>("app");
const more = computed(() => list(moreKind.value).slice(nTop.value, nTop.value + nMore.value));
const open = (i: CatalogItem) => openItem(router, moreKind.value, i, sel.value);
</script>

<template>
  <div class="sp">
    <SHead :title="t('nav.overview')">
      <template #right><PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" :periods="PERIODS" hotkeys /></template>
    </SHead>

    <h2 class="s-h2">{{ t("simple.frequent") }}</h2>
    <div class="two" :class="{ 's-busy': busy }">
      <section v-for="k in (['app', 'site'] as const)" :key="k" class="s-card" :class="k">
        <div class="s-ch"><Icon :name="k === 'app' ? 'app' : 'globe'" :size="14" /><h2>{{ t(k === "app" ? "common.apps" : "common.sites") }}</h2></div>
        <SList class="s-rows" :kind="k" :items="list(k)" :sel="sel" :max="nTop" :loading="!data" @changed="reload" />
      </section>
    </div>

    <div class="s-ch mh"><h2>{{ t("common.more") }}</h2><KindSwitch v-model="moreKind" /></div>
    <div v-if="more.length" class="cards" :class="{ 's-busy': busy }">
      <button
        v-for="i in more"
        :key="i.id"
        type="button"
        class="s-card c"
        :title="i.sub ? `${i.name}\n${i.sub}` : i.name"
        @click="open(i)"
        @contextmenu.prevent="itemMenu($event, i, () => open(i), reload)"
      >
        <AppIcon :file="i.iconFile || undefined" :name="i.site ? avatarName(i.key) : i.name" :size="36" />
        <span class="nm truncate">{{ i.name }}</span>
        <span class="tm tnum">{{ dur(i.period) }}</span>
      </button>
    </div>
    <SNone v-else-if="data" :kind="moreKind" :text="t('simple.noMore')" />
  </div>
</template>

<style scoped>
.two {
  display: grid;
  grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
  gap: 12px;
}
.site {
  --shade: color-mix(in oklab, var(--web) 9%, var(--card));
  background: var(--shade);
  border-color: color-mix(in oklab, var(--web) 16%, var(--card));
}
.app :deep(svg),
.site :deep(svg) {
  flex: none;
}
.mh {
  margin-top: 6px;
  gap: 12px;
}
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
  gap: 12px;
}
.c {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 18px 10px 12px;
}
.c:hover {
  background: color-mix(in oklab, var(--foreground) 3%, var(--card));
}
.nm {
  max-width: 100%;
  margin-top: 12px;
  font-size: 12.5px;
  line-height: 17px;
}
.tm {
  margin-top: 1px;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
</style>
