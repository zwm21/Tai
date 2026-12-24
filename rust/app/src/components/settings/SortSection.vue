<script setup lang="ts">
// 设置 › 分类整理: 整理未分类, the switch for new apps and websites (off by default), 重新整理全部, and one row for every run
// that can be taken back (lib/sorting.ts).
import { computed, onMounted, watch } from "vue";
import { t } from "../../i18n";
import { dataGen } from "../../lib/api";
import { askUndo, batchFacts, batches, loadBatches, openResort, openSort, setAutoSort } from "../../lib/sorting";
import { state } from "../../lib/store";
import { Button, Switch } from "../ui";
import SettingRow from "./SettingRow.vue";
import SettingSection from "./SettingSection.vue";

defineProps<{ accent: string }>();
const on = computed(() => !!state.config?.Sorting?.IsEnabled);
onMounted(loadBatches);
watch(dataGen, loadBatches);
</script>

<template>
  <SettingSection id="sort" :accent="accent" :title="t('set.sec.sort')" :description="t('set.desc.sort')" :footer="t('set.foot.sort')">
    <SettingRow icon="sparkles" :label="t('sort.title')" :description="t('set.sort.d')" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" @click="openSort()">{{ t("sort.open") }}</Button></template>
    </SettingRow>
    <SettingRow icon="tag" :label="t('sort.auto')" :description="t('set.sort.auto.d')" :keywords="t('set.sort.kw')">
      <template #control><Switch :model-value="on" size="sm" @update:model-value="setAutoSort" /></template>
    </SettingRow>
    <SettingRow icon="refresh" :label="t('resort.title')" :description="t('set.sort.all.d')" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" variant="ghost" @click="openResort">{{ t("sort.open") }}</Button></template>
    </SettingRow>
    <SettingRow v-for="b in batches" :key="b.id" icon="history" :label="t(`sort.undo.${b.kind}`)" :description="batchFacts(b)" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" @click="askUndo(b)">{{ t("common.undo") }}</Button></template>
    </SettingRow>
  </SettingSection>
</template>
