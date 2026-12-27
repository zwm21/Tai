<script setup lang="ts">
// Link groups editor: one LinkGroupRow per group, an empty-state row and the「新建关联」row.
// Mutates the bound array in place (deep-watched by Settings).
import { t } from "../../i18n";
import type { Link } from "../../lib/api";
import { confirm } from "../../lib/ui";
import Icon from "../Icon.vue";
import SettingRow from "./SettingRow.vue";
import LinkGroupRow from "./LinkGroupRow.vue";

const links = defineModel<Link[]>({ required: true });

function nextName(): string {
  let n = 1;
  while (links.value.some((l) => l.Name === t("set.links.newName", { n }))) n++;
  return t("set.links.newName", { n });
}
function add() {
  links.value.push({ Name: nextName(), ProcessList: [] });
}
async function remove(i: number) {
  const l = links.value[i];
  if (await confirm(t("set.links.delete"), t("set.links.deleteAsk", { name: l.Name }), { ok: t("common.delete"), danger: true })) links.value.splice(i, 1);
}
</script>

<template>
  <LinkGroupRow v-for="(l, i) in links" :key="i" :link="l" :index="i" :links="links" @remove="remove(i)" />
  <SettingRow v-if="!links.length" icon="link" :label="t('set.links.none')" :description="t('set.links.none.d')" />
  <SettingRow :keywords="t('set.links.kwAdd')" clickable class="add" @click="add">
    <template #label><span class="add-l"><Icon name="plus" :size="14" />{{ t("set.links.add") }}</span></template>
  </SettingRow>
</template>

<style scoped>
.add-l {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--foreground);
  font-weight: 500;
}
.add :deep(.chev) {
  display: none;
}
</style>
