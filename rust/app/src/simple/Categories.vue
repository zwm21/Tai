<script setup lang="ts">
// 分类 of 极简 = the one of Tai 1.x: a card for every category; a click opens its members.
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import { api, type Category } from "../lib/api";
import { catInfos, nMembers, type CatInfo } from "../lib/categories";
import { confirmDeleteCategory } from "../lib/deleteCategory";
import { categoryTarget, reminderItem } from "../lib/reminders";
import { fail, loadCategories, toast } from "../lib/store";
import { openMenu } from "../lib/ui";
import CategoryEditor from "../components/CategoryEditor.vue";
import CatIcon from "../components/categories/CatIcon.vue";
import { Button, EmptyState } from "../components/ui";
import KindSwitch from "./KindSwitch.vue";
import SHead from "./SHead.vue";
import { loadMembers, memberCounts, useData, useKind } from "./use";

const router = useRouter();
const kind = useKind("kind");
const { data, reload } = useData(
  () => kind.value,
  async () => ({ kind: kind.value, items: await loadMembers(kind.value) }),
);
const cats = computed(() => catInfos(kind.value).filter((c) => c.id !== 0));
const countOf = (id: number) => {
  const d = data.value;
  return d?.kind === kind.value ? nMembers(d.kind, ...memberCounts(d.items.filter((i) => i.categoryId === id))) : "";
};
const byFolder = (c: CatInfo) => kind.value === "app" && !!(c.cat as Category | null)?.isDirectoryMatch;

const editing = ref<{ value: CatInfo["cat"] } | null>(null);
async function onEdited(saved: boolean) {
  editing.value = null;
  if (saved) await reload();
}
const open = (c: CatInfo) => void router.push(`/categories/${kind.value}/${c.id}`);
function menu(ev: MouseEvent, c: CatInfo) {
  openMenu(ev, [
    { label: t("menu.view"), icon: "list", run: () => open(c) },
    { label: t("menu.edit"), icon: "edit", run: () => (editing.value = { value: c.cat }) },
    reminderItem(categoryTarget(kind.value, c)),
    "-",
    { label: t("common.delete"), icon: "trash", danger: true, run: () => remove(c) },
  ]);
}
async function remove(c: CatInfo) {
  try {
    if (!(await confirmDeleteCategory(kind.value, c.id, c.name))) return;
    await (kind.value === "app" ? api.deleteCategory(c.id) : api.deleteWebCategory(c.id));
    await loadCategories();
    toast(t("cats.deleted", { name: c.name }));
    await reload();
  } catch (e) {
    fail(e);
  }
}
</script>

<template>
  <div class="sp">
    <SHead :title="t('nav.categories')">
      <KindSwitch v-model="kind" />
      <template #right><Button icon="plus" @click="editing = { value: null }">{{ t("catEdit.title.new") }}</Button></template>
    </SHead>
    <div v-if="cats.length" class="cards">
      <button v-for="c in cats" :key="c.id" type="button" class="s-card c" @click="open(c)" @contextmenu.prevent="menu($event, c)">
        <span class="top">
          <i :style="{ background: c.color }" />
          <span v-if="byFolder(c)" class="tag">{{ t("catEdit.folders") }}</span>
        </span>
        <CatIcon :id="c.id" :icon-file="c.iconFile" :color="c.color" :size="36" />
        <span class="nm truncate" :title="c.name">{{ c.name }}</span>
        <span class="n truncate tnum">{{ countOf(c.id) }}</span>
      </button>
    </div>
    <EmptyState v-else icon="layers" :title="t('simple.noCats')" />
    <CategoryEditor v-if="editing" :kind="kind === 'app' ? 'app' : 'web'" :value="editing.value" @close="onEdited" />
  </div>
</template>

<style scoped>
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 12px;
}
.c {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 12px 12px 14px;
}
.c:hover {
  background: color-mix(in oklab, var(--foreground) 3%, var(--card));
}
.top {
  align-self: stretch;
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 17px;
  margin-bottom: 6px;
}
.top i {
  width: 9px;
  height: 9px;
  border-radius: 50%;
}
.tag {
  padding: 0 6px;
  line-height: 17px;
  border-radius: 4px;
  background: var(--muted);
  font-size: 10.5px;
  color: var(--muted-foreground);
}
.nm {
  max-width: 100%;
  margin-top: 14px;
  font-size: 13px;
  font-weight: var(--fw-semibold);
  line-height: 18px;
}
.n {
  max-width: 100%;
  height: 16px;
  margin-top: 1px;
  font-size: 11.5px;
  line-height: 16px;
  color: var(--muted-foreground);
}
</style>
