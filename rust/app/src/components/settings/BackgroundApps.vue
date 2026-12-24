<script setup lang="ts">
// 设置 › 行为 › 后台计时 (#386, #258): apps that are also timed while another window is in front (tai-core background.rs).
// One row, plus one per chosen app; all of it edits the bound array in place (deep-watched by Settings).
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { displayName } from "../../lib/actions";
import type { App, BackgroundApp } from "../../lib/api";
import { normText } from "../../lib/catalog";
import { fail } from "../../lib/store";
import { dur } from "../../lib/time";
import AppIcon from "../AppIcon.vue";
import { Button, Dialog, IconButton, SearchInput, Segmented, Select } from "../ui";
import SettingRow from "./SettingRow.vue";
import { useBackground, type When } from "./background";

const rules = defineModel<BackgroundApp[]>({ required: true });
const router = useRouter();
const { whens, appOf, nameOf, about, free, loadApps } = useBackground(rules, dur);
function openApp(r: BackgroundApp) {
  const a = appOf(r);
  if (a) router.push(`/app/${a.id}`);
}

// ------------------------------------------------------------------ picker
const MAX_ROWS = 50;
const open = ref(false);
const loading = ref(false);
const when = ref<When>("sound");
const q = ref("");
const choices = computed(() => {
  const k = normText(q.value);
  return k ? free.value.filter((a) => normText(`${displayName(a)} ${a.name}`).includes(k)) : free.value;
});
async function pick() {
  q.value = "";
  when.value = "sound";
  open.value = true;
  loading.value = true;
  try {
    await loadApps();
  } catch (e) {
    fail(e);
  } finally {
    loading.value = false;
  }
}
function add(a: App | undefined) {
  if (!a) return;
  rules.value.push({ Process: a.name, When: when.value });
  open.value = false;
}
</script>

<template>
  <SettingRow data-rule="background" icon="activity" :label="t('set.back')" :description="t('set.back.d')" :keywords="t('set.back.kw')">
    <template #control><Button size="sm" icon="plus" @click="pick">{{ t("common.add") }}</Button></template>
  </SettingRow>
  <SettingRow v-for="(r, i) in rules" :key="r.Process" :description="about(r)" :keywords="`${t('set.back')} ${t('set.back.kw')} ${nameOf(r)}`">
    <template #icon><AppIcon :file="appOf(r)?.iconFile ?? ''" :name="nameOf(r)" :size="22" /></template>
    <template #label>
      <button v-if="appOf(r)" type="button" class="nm truncate" :title="nameOf(r)" @click="openApp(r)">{{ nameOf(r) }}</button>
      <span v-else class="truncate">{{ r.Process }}</span>
    </template>
    <template #control>
      <Select v-model="r.When" :options="whens" size="sm" :width="156" placement="bottom-end" />
      <IconButton icon="trash" :title="t('common.remove')" size="sm" danger @click="rules.splice(i, 1)" />
    </template>
  </SettingRow>

  <Dialog v-model:open="open" :title="t('set.back.add')" :width="360">
    <Segmented v-model="when" :options="whens" size="sm" block />
    <SearchInput v-model="q" width="100%" :placeholder="t('remind.search')" @enter="add(choices[0])" />
    <div class="list">
      <button v-for="a in choices.slice(0, MAX_ROWS)" :key="a.id" type="button" class="it" @click="add(a)">
        <AppIcon :file="a.iconFile" :name="displayName(a)" :size="16" :radius="3" />
        <span class="t truncate">{{ displayName(a) }}</span>
        <span class="s truncate">{{ a.name }}</span>
      </button>
      <div v-if="!choices.length" class="none">{{ t(loading ? "common.loading" : q.trim() ? "common.noMatch" : "remind.noChoice") }}</div>
      <div v-else-if="choices.length > MAX_ROWS" class="none">{{ t("remind.more", { n: choices.length - MAX_ROWS }) }}</div>
    </div>
    <template #footer><Button @click="open = false">{{ t("common.cancel") }}</Button></template>
  </Dialog>
</template>

<style scoped>
.nm {
  display: block;
  max-width: 100%;
  font: inherit;
  color: inherit;
  text-align: left;
}
.nm:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.list {
  height: 252px;
  overflow-y: auto;
}
.it {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 28px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  text-align: left;
}
.it:hover,
.it:focus-visible {
  background: var(--muted);
}
.t {
  flex: 0 1 auto;
  font-size: 12px;
  font-weight: 500;
  color: var(--foreground);
}
.s {
  flex: 1 1 0;
  font-size: 11px;
  text-align: right;
  color: var(--muted-foreground);
}
.none {
  padding: 8px;
  font-size: 11px;
  color: var(--muted-foreground);
}
</style>
