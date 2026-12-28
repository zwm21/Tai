<script setup lang="ts">
// 设置 › 分类整理: 整理未分类, the key for 让 AI 判断, the switch for new apps and websites (off by default), 重新整理全部,
// 换成系统分类, and one row for every run that can be taken back (lib/sorting.ts).
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { api, dataGen } from "../../lib/api";
import { aiKeyEnd, aiText, askUndo, batchFacts, batches, loadAi, loadBatches, openAiKey, openResort, openSort, openSystemCats, setAutoSort, setSortNotice, undoTitle } from "../../lib/sorting";
import { fail, state } from "../../lib/store";
import { Button, Switch } from "../ui";
import SettingRow from "./SettingRow.vue";
import SettingSection from "./SettingSection.vue";

defineProps<{ accent: string }>();
const on = computed(() => !!state.config?.Sorting?.IsEnabled);
const told = computed(() => !state.config?.Sorting?.IsSilent);
/** Windows shows no notifications. */
const blocked = ref(false);
async function look() {
  blocked.value = on.value && (await api.notifyBlocked().catch(() => false));
}
watch(on, look);
async function sample() {
  await look();
  if (!blocked.value) await api.notifySample().catch(fail);
}
// back from the Windows settings
onMounted(() => {
  void loadBatches();
  void loadAi();
  void look();
  window.addEventListener("focus", look);
});
onBeforeUnmount(() => window.removeEventListener("focus", look));
watch(dataGen, loadBatches);
</script>

<template>
  <SettingSection id="sort" :accent="accent" :title="t('set.sec.sort')" :description="t('set.desc.sort')" :footer="t('set.foot.sort')">
    <SettingRow icon="sparkles" :label="t('sort.title')" :description="t('set.sort.d')" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" @click="openSort()">{{ t("sort.open") }}</Button></template>
    </SettingRow>
    <SettingRow icon="zap" :label="t('set.sort.ai')" :description="aiText()" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" :variant="aiKeyEnd === undefined ? 'outline' : 'ghost'" @click="openAiKey()">{{ t(aiKeyEnd === undefined ? "set.sort.ai.enter" : "common.edit") }}</Button></template>
    </SettingRow>
    <SettingRow icon="tag" :label="t('sort.auto')" :description="t('set.sort.auto.d')" :keywords="t('set.sort.kw')">
      <template #control><Switch :model-value="on" size="sm" @update:model-value="setAutoSort" /></template>
    </SettingRow>
    <SettingRow v-if="on" icon="bell" :label="t('sort.notice')" :description="t(blocked ? 'set.remind.blocked' : 'sort.notice.d')" :keywords="t('set.sort.kw')">
      <template #control>
        <Button v-if="blocked" size="sm" @click="api.openPath('ms-settings:notifications').catch(fail)">{{ t("set.remind.openWin") }}</Button>
        <Button v-else size="sm" variant="ghost" @click="sample">{{ t("sort.notice.sample") }}</Button>
        <Switch :model-value="told" size="sm" @update:model-value="setSortNotice" />
      </template>
    </SettingRow>
    <SettingRow icon="refresh" :label="t('resort.title')" :description="t('set.sort.all.d')" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" variant="ghost" @click="openResort()">{{ t("sort.open") }}</Button></template>
    </SettingRow>
    <SettingRow icon="trash" :label="t('resort.fresh.title')" :description="t('set.sort.fresh.d')" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" variant="ghost" @click="openSystemCats()">{{ t("common.delete") }}</Button></template>
    </SettingRow>
    <SettingRow v-for="b in batches" :key="b.id" icon="history" :label="undoTitle(b)" :description="batchFacts(b)" :keywords="t('set.sort.kw')">
      <template #control><Button size="sm" @click="askUndo(b)">{{ t("common.undo") }}</Button></template>
    </SettingRow>
  </SettingSection>
</template>
