<script setup lang="ts">
// 详细 (Views/DataPage).
import { computed, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { rangeOf, today } from "../../lib/time";
import { latest, onOutside, usage, type Kind, type Row } from "../data";
import { rowMenu } from "../menus";
import { untilToday } from "../period";
import DateSel from "../ui/DateSel.vue";
import List from "../ui/List.vue";
import Pick from "../ui/Pick.vue";
import Tabs from "../ui/Tabs.vue";

const TYPES = ["day", "month", "year"] as const;
const router = useRouter();
const kind = ref<Kind>("app");
const tab = ref(0);
// every tab keeps its own date and what was read for it
const parts = TYPES.map((type) => ({ type, date: ref(today()), rows: shallowRef<Row[] | null>(null), read: latest(), used: false }));
untilToday(...parts.map((p) => p.date));
function load(i: number) {
  const p = parts[i];
  p.used = true;
  void p.read(
    () => usage(kind.value, rangeOf(p.type, p.date.value), undefined, undefined, true),
    (l) => (p.rows.value = l),
  );
}
load(0);
parts.forEach((p, i) => watch(p.date, () => load(i)));
watch(tab, (i) => parts[i].used || load(i));
const again = () => parts.forEach((p, i) => p.used && load(i));
watch(kind, again);
onOutside(again);
const kinds = computed(() => [
  { value: "app" as Kind, label: t("common.apps") },
  { value: "site" as Kind, label: t("common.sites") },
]);
const cur = computed(() => parts[tab.value]);
</script>

<template>
  <div class="o-p o-fill">
    <div class="o-head">
      <span class="o-h1">{{ t("nav.data") }}</span>
      <Pick v-model="kind" pad="5px 10px" :options="kinds" :label="t('nav.data')" />
    </div>
    <Tabs v-model="tab" :width="145" :items="[t('simple.by.day'), t('simple.by.month'), t('simple.by.year')]" />
    <DateSel :key="tab" class="date" :type="cur.type" :model-value="cur.date.value" @update:model-value="cur.date.value = $event" />
    <List
      :key="`l${tab}${kind}`"
      class="list"
      search
      badges
      :rows="cur.rows.value"
      @open="router.push(`/${$event.app ? 'app' : 'site'}/${$event.id}`)"
      @menu="(e, r) => rowMenu(e, r, ...parts.map((p) => p.rows))"
    />
  </div>
</template>

<style scoped>
.date {
  flex: none;
  margin-top: 15px;
}
.list {
  flex: 1;
  margin-top: 20px;
}
</style>
