<script setup lang="ts">
// The members of a category in 极简, with their time so far, and 选择: tick what belongs to it.
import { computed, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { t } from "../i18n";
import { compareNames } from "../i18n/fmt";
import { api, type CatalogKind } from "../lib/api";
import { matchQuery, type CatalogItem } from "../lib/catalog";
import { catInfos, nMembers } from "../lib/categories";
import { fail } from "../lib/store";
import { dur, parseYmd, today } from "../lib/time";
import AppIcon from "../components/AppIcon.vue";
import CategoryEditor from "../components/CategoryEditor.vue";
import VirtualList from "../components/categories/VirtualList.vue";
import { sum } from "../components/overview/data";
import { avatarName } from "../components/web/webUtil";
import { Button, Checkbox, Dialog, EmptyState, IconButton, SearchInput } from "../components/ui";
import SHead from "./SHead.vue";
import SNone from "./SNone.vue";
import SRow from "./SRow.vue";
import { itemMenu, loadMembers, memberCounts, openItem, useData } from "./use";

const route = useRoute();
const router = useRouter();
const kind: CatalogKind = route.params.kind === "site" || route.params.kind === "web" ? "site" : "app";
const id = Number(route.params.id) || 0;
const info = computed(() => catInfos(kind).find((c) => c.id === id) ?? null);

const { data, reload } = useData(
  () => id,
  () => loadMembers(kind),
);
const members = computed(() => (data.value ?? []).filter((i) => i.categoryId === id));
const head = computed(() => `${nMembers(kind, ...memberCounts(members.value))} · ${dur(sum(members.value.map((i) => i.total)))}`);
/** Opens at the last week it was used in. */
const open = (i: CatalogItem) => openItem(router, kind, i, { period: "week", anchor: i.lastDay ? parseYmd(i.lastDay) : today(), end: null });
const back = () => router.push({ path: "/categories", query: kind === "site" ? { kind } : {} });

const editing = ref(false);
async function onEdited(saved: boolean) {
  editing.value = false;
  if (saved) await reload();
}

// ------------------------------------------------------------------ 选择: the members and what has no category yet
const picking = ref(false);
const saving = ref(false);
const q = ref("");
const ticked = ref(new Set<number>());
/** Websites and windows in an app category are moved with their own menu. */
const isIn = (i: CatalogItem) => i.categoryId === id && i.id > 0;
const choices = computed(() => (data.value ?? []).filter((i) => i.id > 0 && (isIn(i) || i.categoryId === 0)).sort((a, b) => compareNames(a.name, b.name)));
const found = computed(() => choices.value.filter((i) => matchQuery(i, q.value)));
function pick() {
  ticked.value = new Set(choices.value.filter(isIn).map((i) => i.id));
  q.value = "";
  picking.value = true;
}
function toggle(i: CatalogItem) {
  if (!ticked.value.delete(i.id)) ticked.value.add(i.id);
}
async function done() {
  const change = (into: boolean) => choices.value.filter((i) => isIn(i) !== into && ticked.value.has(i.id) === into).map((i) => i.id);
  const [add, out] = [change(true), change(false)];
  saving.value = true;
  try {
    if (add.length) await api.setCategory(kind, add, id);
    if (out.length) await api.setCategory(kind, out, 0);
    if (add.length || out.length) await reload();
    picking.value = false;
  } catch (e) {
    fail(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <EmptyState v-if="!info" class="gone" icon="tag" :title="t('members.missing')" :description="t('members.missing.note')">
    <template #action><Button size="sm" icon="left" @click="back">{{ t("members.missing.back") }}</Button></template>
  </EmptyState>
  <div v-else class="sp fill">
    <SHead :title="info.name" :back="t('members.back')" @back="back">
      <span v-if="data" class="n tnum">{{ head }}</span>
      <template v-if="id" #right>
        <IconButton icon="edit" variant="outline" :title="t('catEdit.title.edit')" @click="editing = true" />
        <Button icon="check" :disabled="!data" @click="pick">{{ t(kind === "app" ? "simple.pick.app" : "simple.pick.site") }}</Button>
      </template>
    </SHead>
    <section class="s-card ls">
      <VirtualList v-if="members.length" :items="members" :row-height="50" :item-key="(i: CatalogItem) => i.id" class="v">
        <template #default="{ item }"><SRow :item="item" :seconds="item.total" :max="members[0].total" @open="open(item)" @menu="itemMenu($event, item, () => open(item), reload)" /></template>
      </VirtualList>
      <SNone v-else-if="data" kind="app" :text="t(kind === 'app' ? 'simple.noMembers.app' : 'simple.noMembers.site')" />
    </section>

    <Dialog v-model:open="picking" :title="t(kind === 'app' ? 'simple.pick.app' : 'simple.pick.site')" :description="t('simple.pick.d', { name: info.name })" :width="440" :busy="saving">
      <SearchInput v-model="q" width="100%" :placeholder="t(kind === 'app' ? 'simple.search.app' : 'simple.search.site')" />
      <VirtualList :items="found" :row-height="36" :item-key="(i: CatalogItem) => i.id" class="pl">
        <template #default="{ item }">
          <Checkbox class="p" :model-value="ticked.has(item.id)" @change="toggle(item)">
            <AppIcon :file="item.iconFile || undefined" :name="item.site ? avatarName(item.key) : item.name" :size="18" />
            <span class="truncate" :title="item.sub ? `${item.name}\n${item.sub}` : item.name">{{ item.name }}</span>
            <span class="tm tnum">{{ item.total ? dur(item.total) : "" }}</span>
          </Checkbox>
        </template>
        <template #empty><SNone kind="app" :text="t('common.noMatch')" /></template>
      </VirtualList>
      <template #footer>
        <Button :disabled="saving" @click="picking = false">{{ t("common.cancel") }}</Button>
        <Button variant="primary" :loading="saving" @click="done">{{ t("common.done") }}</Button>
      </template>
    </Dialog>
    <CategoryEditor v-if="editing" :kind="kind === 'app' ? 'app' : 'web'" :value="info.cat" @close="onEdited" />
  </div>
</template>

<style scoped>
.gone {
  padding-top: 60px;
}
.n {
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
.pl {
  height: 340px;
}
.p {
  display: flex;
  gap: 10px;
  height: 100%;
  padding: 0 8px;
  border-radius: 6px;
}
.p :deep(.lb) {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
}
.p:hover {
  background: var(--hover);
}
.tm {
  flex: none;
  margin-left: auto;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
</style>
