<script setup lang="ts">
// 分类 (Views/CategoryPage).
import { computed, nextTick, ref, shallowRef } from "vue";
import { useRouter } from "vue-router";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../../i18n";
import { api, emojiIconFile, type Category, type WebCategory } from "../../lib/api";
import { fail, loadCategories } from "../../lib/store";
import { catsOf, latest, onOutside, own, type Kind } from "../data";
import { ask, done, openMenu, say } from "../msg";
import Box from "../ui/Box.vue";
import Btn from "../ui/Btn.vue";
import ColorPick from "../ui/ColorPick.vue";
import Empty from "../ui/Empty.vue";
import IcoBtn from "../ui/IcoBtn.vue";
import IconPick from "../ui/IconPick.vue";
import Img from "../ui/Img.vue";
import Names from "../ui/Names.vue";
import Pick from "../ui/Pick.vue";
import Scroll from "../ui/Scroll.vue";
import Toggle from "../ui/Toggle.vue";

type Any = Category | WebCategory;
interface Tile { c: Any; n: number }
const router = useRouter();
const kind = ref<Kind>("app");
const kinds = computed(() => [
  { value: "app" as Kind, label: t("common.apps") },
  { value: "site" as Kind, label: t("common.sites") },
]);
const tiles = { app: shallowRef<Tile[] | null>(null), site: shallowRef<Tile[] | null>(null) };
const list = computed(() => tiles[kind.value].value);
const read = latest();
function load() {
  void read(
    () => Promise.all([api.allApps(), api.allSites(), loadCategories()]),
    ([apps, sites]) => {
      const count = (k: Kind, of: { categoryId: number }[]) => catsOf(k).map((c) => ({ c, n: of.filter((x) => x.categoryId === c.id).length }));
      tiles.app.value = count("app", apps);
      tiles.site.value = count("site", sites);
    },
  );
}
load();
onOutside(load);
const show = (c: Any) => void router.push(`/categories/${kind.value}/${c.id}`);

// ---- the panel to create or change one
interface Form { id: number; name: string; icon: string; color: string; match: boolean; dirs: string[] }
const form = ref<Form | null>(null);
const error = ref("");
function edit(c?: Any) {
  error.value = "";
  const dirs = c && "directories" in c ? c.directories : [];
  form.value = c
    ? { id: c.id, name: c.name, icon: c.iconFile, color: c.color || "#00FFAB", match: "isDirectoryMatch" in c && c.isDirectoryMatch, dirs: [...dirs] }
    : { id: 0, name: "", icon: emojiIconFile(1), color: "#00FFAB", match: false, dirs: [] };
}
async function finish() {
  const f = form.value!;
  const k = kind.value;
  const bad = (text: string) => say(text, "error", "ImportantBadge12");
  if (!f.name.trim()) {
    error.value = "";
    await nextTick();
    error.value = t("err.nameEmpty");
    return;
  }
  if (!f.icon) return bad(t("simple.cat.needIcon"));
  const others = (list.value ?? []).filter((x) => x.c.id !== f.id);
  if (others.some((x) => x.c.name === f.name)) return bad(t("err.nameTaken"));
  if (k === "site" && others.some((x) => x.c.color.toLowerCase() === f.color.toLowerCase())) return bad(t("simple.cat.colorTaken"));
  const base = { id: f.id, name: f.name, iconFile: f.icon, color: f.color };
  const was = list.value?.find((x) => x.c.id === f.id);
  if (k === "site" && was && (["name", "iconFile", "color"] as const).every((p) => was.c[p] === base[p])) {
    form.value = null;
    return say(t("simple.cat.same"));
  }
  try {
    const c: Any = k === "app" ? { ...base, isDirectoryMatch: f.match, directories: [...f.dirs] } : base;
    const { id } = await own(() => (k === "app" ? api.saveCategory(c as Category, null, []) : api.saveWebCategory(c, null, [])));
    c.id = id;
    const l = tiles[k].value ?? [];
    tiles[k].value = was ? l.map((x) => (x.c.id === id ? { c, n: x.n } : x)) : [...l, { c, n: 0 }];
    form.value = null;
    done(t(was ? "simple.cat.updated" : "simple.cat.created"));
    await loadCategories();
  } catch (e) {
    fail(e);
  }
}
async function addDir() {
  const dir = await open({ directory: true, title: t("simple.cat.pickDir") });
  if (typeof dir !== "string" || !form.value) return;
  const path = dir.endsWith("\\") ? dir : `${dir}\\`;
  if (form.value.dirs.includes(path)) return say(t("simple.cat.dirHas"), "error");
  form.value.dirs.push(path);
  done(t("simple.cat.dirAdded"));
}
const dirMenu = (e: MouseEvent, v: string | number) => openMenu(e, [{ label: t("common.remove"), run: () => form.value && (form.value.dirs = form.value.dirs.filter((x) => x !== v)) }]);
async function remove(c: Any) {
  if (!(await ask(t("catEdit.delete.title"), t("simple.cat.deleteAsk")))) return;
  const k = kind.value;
  try {
    await own(() => (k === "app" ? api.deleteCategory(c.id) : api.deleteWebCategory(c.id)));
    tiles[k].value = (tiles[k].value ?? []).filter((x) => x.c.id !== c.id);
    done(t("simple.cat.deleted"));
    await loadCategories();
  } catch (e) {
    fail(e);
  }
}
const tileMenu = (e: MouseEvent, c: Any) =>
  openMenu(e, [
    { label: t(kind.value === "app" ? "simple.cat.showApps" : "simple.cat.showSites"), run: () => show(c) },
    { label: t("common.edit"), run: () => edit(c) },
    { label: t("catEdit.delete.title"), run: () => void remove(c) },
  ]);
const pageMenu = (e: MouseEvent) => openMenu(e, [{ label: t("set.srv.refresh"), run: load }, "-", { label: t("catEdit.title.new"), run: () => edit() }]);
</script>

<template>
  <div class="o-p o-fill" @contextmenu.prevent="form || pageMenu($event)">
    <div class="o-head">
      <span class="o-h1">{{ t("nav.categories") }}</span>
      <Pick v-model="kind" pad="5px 10px" :options="kinds" :label="t('nav.categories')" />
    </div>
    <Btn class="new" icon="CalculatorAddition" :width="150" @click="edit()">{{ t("catEdit.title.new") }}</Btn>
    <Empty v-if="list && !list.length" class="none" />
    <Scroll v-else :key="kind" class="all">
      <div class="o-wrap tiles">
        <button v-for="x in list" :key="x.c.id" type="button" class="tile" :class="kind" data-c="Tile" @click="show(x.c)" @contextmenu.stop.prevent="tileMenu($event, x.c)">
          <i :style="{ background: x.c.color }" />
          <span v-if="'isDirectoryMatch' in x.c && x.c.isDirectoryMatch" class="dir">{{ t("catEdit.folders") }}</span>
          <Img class="im" :file="x.c.iconFile" :size="40" :radius="8" />
          <span class="nm o-one">{{ x.c.name }}</span>
          <span class="n" :title="kind === 'app' ? t('simple.cat.count') : undefined">× {{ x.n }}</span>
        </button>
      </div>
    </Scroll>

    <div v-if="form" class="over" @contextmenu.stop.prevent>
      <div class="mask" />
      <div class="box" role="dialog" :aria-label="t(kind === 'app' ? 'simple.cat.newApp' : 'simple.cat.newSite')">
        <div class="hd">
          <span>{{ t(kind === "app" ? "simple.cat.newApp" : "simple.cat.newSite") }}</span>
          <IcoBtn icon="ChromeClose" :size="12" :aria-label="t('common.close')" @click="form = null" />
        </div>
        <Scroll class="bd">
          <div class="in">
            <div>{{ t("simple.cat.name") }}</div>
            <div class="o-row nr">
              <ColorPick v-model="form.color" :title="t('simple.cat.color')" />
              <Box v-model="form.name" class="nb" :max="10" :placeholder="t('catEdit.needName')" :error="error" @update:model-value="error = ''" @enter="finish" />
            </div>
            <div class="t2">{{ t("catEdit.icon") }}</div>
            <IconPick v-model="form.icon" class="t2" />
            <template v-if="kind === 'app'">
              <Toggle v-model="form.match" left class="t2" :text="t('catEdit.folders')" />
              <template v-if="form.match">
                <Btn class="ad" :width="100" @click="addDir">{{ t("catEdit.addFolder") }}</Btn>
                <Names v-if="form.dirs.length" :items="form.dirs" :label="t('catEdit.folders')" @menu="dirMenu" />
              </template>
            </template>
          </div>
        </Scroll>
        <div class="ft"><Btn :width="120" @click="finish">{{ t(form.id ? "simple.cat.update" : "common.create") }}</Btn></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.new {
  margin: 0 20px 0 auto;
}
.none {
  margin: 12px auto auto;
}
.all {
  flex: 1;
  margin-top: 12px;
}
.tiles {
  margin: 20px 10px 0;
}
.t1 .tile {
  position: relative;
  flex: none;
  width: 164px;
  height: 164px;
  margin: 5px;
  border: 2px solid transparent;
  border-radius: 21px;
  background: var(--o-bg) padding-box;
  box-shadow: 2px 3.5px 10px rgb(216 210 210 / 0.1);
}
.t1 .tile.site {
  width: 154px;
  height: 154px;
}
.t1 .tile:hover {
  border-color: var(--o-theme);
}
.tile > * {
  position: absolute;
}
.tile i {
  left: 10px;
  top: 10px;
  width: 15px;
  height: 15px;
  border-radius: 50%;
}
.site i {
  top: 12.5px;
}
.dir {
  right: 10px;
  top: 10px;
  padding: 0 8px;
  border-radius: 10px;
  background: var(--o-theme);
  color: #ffffff;
  font-size: 10px;
  line-height: 20px;
}
.im {
  left: 60px;
  top: 50px;
}
.site .im {
  left: 55px;
  top: 40px;
}
.nm {
  inset: 95.7px 5px auto;
  font-size: 14px;
  font-weight: 700;
  text-align: center;
}
.site .nm {
  top: 85.7px;
  font-weight: 400;
}
.n {
  right: 10px;
  bottom: 7px;
  padding: 5px 10px;
  border-radius: 10px;
  background: var(--o-count);
  color: var(--o-default);
}
.over {
  position: absolute;
  z-index: 10;
  inset: 0;
  display: grid;
  place-items: center;
}
.mask {
  position: absolute;
  inset: 0;
  border-radius: 2px;
  background: #000000;
  opacity: 0.7;
}
.box {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  max-width: 400px;
  max-height: 350px;
  border: 1px solid var(--o-content-line);
  border-radius: 10px;
  background: var(--o-bg);
  box-shadow: 0 0 30px rgb(from var(--o-theme) r g b / 0.2);
}
.hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex: none;
  height: 40px;
  padding: 0 10px;
}
.bd {
  flex: 1;
}
.in {
  padding: 10px;
}
.nr {
  gap: 5px;
  margin-top: 10px;
}
.nb {
  flex: 1;
}
.t2 {
  margin-top: 10px;
}
.ad {
  margin: 10px 0 0 auto;
}
.ft {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  flex: none;
  height: 80px;
  padding-right: 10px;
}
</style>
