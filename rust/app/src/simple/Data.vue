<script setup lang="ts">
// 详细 of 极简 = the one of Tai 1.x: everything that was used in the period in one list, with a search.
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import { matchQuery, type CatalogItem } from "../lib/catalog";
import { nItems, statsItems } from "../lib/categories";
import { dur } from "../lib/time";
import VirtualList from "../components/categories/VirtualList.vue";
import { sum } from "../components/overview/data";
import PeriodNav from "../components/PeriodNav.vue";
import { SearchInput } from "../components/ui";
import KindSwitch from "./KindSwitch.vue";
import SHead from "./SHead.vue";
import SNone from "./SNone.vue";
import SRow from "./SRow.vue";
import { PERIODS, isLive, itemMenu, loadItems, openItem, useData, useKind, useSel } from "./use";

const router = useRouter();
const { period, anchor, end, sel } = useSel("p", "day");
const kind = useKind("tab");
const { data, busy, reload } = useData(
  () => [kind.value, sel.value],
  async () => (await loadItems(kind.value, sel.value)).filter((i) => i.period > 0),
  () => isLive(sel.value),
);
const q = ref("");
const rows = computed(() => (data.value ?? []).filter((i) => matchQuery(i, q.value)));
/** Ignored apps are listed, but only counted when the statistics count them. */
const total = computed(() => {
  const list = statsItems(rows.value);
  return `${nItems(kind.value, list.length)} · ${dur(sum(list.map((i) => i.period)))}`;
});
const open = (i: CatalogItem) => openItem(router, kind.value, i, sel.value);
</script>

<template>
  <div class="sp fill">
    <SHead :title="t('nav.data')">
      <KindSwitch v-model="kind" />
      <template #right><PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" :periods="PERIODS" hotkeys /></template>
    </SHead>
    <div class="bar">
      <SearchInput v-model="q" class="s" width="100%" :placeholder="t(kind === 'app' ? 'simple.search.app' : 'simple.search.site')" hotkey />
      <span v-if="data" class="n tnum">{{ total }}</span>
    </div>
    <section class="s-card ls" :class="{ 's-busy': busy }">
      <VirtualList v-if="rows.length" :items="rows" :row-height="50" :item-key="(i: CatalogItem) => i.id" class="v">
        <template #default="{ item }">
          <SRow :item="item" :seconds="item.period" :max="rows[0].period" tags @open="open(item)" @menu="itemMenu($event, item, () => open(item), reload)" />
        </template>
      </VirtualList>
      <SNone v-else-if="data" :kind="kind" :text="q.trim() ? t('common.noMatch') : undefined" />
    </section>
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: 12px;
}
.s {
  flex: 1;
  min-width: 0;
}
.n {
  flex: none;
  font-size: 12px;
  color: var(--muted-foreground);
}
.ls {
  flex: 1;
  min-height: 160px;
  padding: 6px 0 6px 6px;
}
.v {
  height: 100%;
}
</style>
