<script setup lang="ts">
// A setting that is a list of texts: a box to add one, the list with a menu, and 导入 and 导出 behind the dots.
import { nextTick, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { t } from "../../i18n";
import { fail } from "../../lib/store";
import { copyText } from "../../lib/ui";
import { urlEntry } from "../../components/settings/rules";
import { ask, done, openMenu, wrong } from "../msg";
import Box from "./Box.vue";
import Btn from "./Btn.vue";
import IcoBtn from "./IcoBtn.vue";
import Names from "./Names.vue";

const props = defineProps<{ name: string; text: string; placeholder: string; /** Websites: an address is kept as its domain. */ urls?: boolean; /** No 导入 and 导出. */ fixed?: boolean }>();
const list = defineModel<string[]>({ required: true });
const draft = ref("");
const error = ref("");
watch(draft, () => (error.value = ""));
async function add() {
  const v = props.urls ? urlEntry(draft.value.trim()) : draft.value.trim();
  if (v && !list.value.includes(v)) {
    list.value = [...list.value, v];
    draft.value = "";
    return;
  }
  error.value = "";
  await nextTick();
  error.value = t(v ? "simple.set.has" : "simple.set.empty", { name: props.name });
}
const menu = (e: MouseEvent, v: string | number) =>
  openMenu(e, [
    { label: t("simple.set.copy"), run: () => void copyText(String(v)).catch(fail) },
    "-",
    { label: t("common.remove"), run: () => (list.value = list.value.filter((x) => x !== v)) },
  ]);

const FILES = [{ name: "json", extensions: ["json"] }];
async function read() {
  const path = await open({ filters: FILES, multiple: false });
  if (typeof path !== "string") return;
  let l: unknown;
  try {
    l = JSON.parse((await invoke<string>("read_text_file", { path })).replace(/^\ufeff/, ""));
  } catch {
    l = null;
  }
  if (!Array.isArray(l) || !l.length || l.some((x) => typeof x !== "string")) return wrong(t("simple.set.badFile"));
  if (!(await ask(t("simple.set.note"), t("simple.set.replace")))) return;
  list.value = [...new Set((l as string[]).map((s) => s.trim()).filter(Boolean))];
  done(t("simple.set.imported"));
}
async function write() {
  const path = await save({ filters: FILES, defaultPath: `${t("simple.set.fileName", { name: props.name })}.json` });
  if (!path) return;
  await invoke("write_text_file", { path, content: JSON.stringify(list.value) });
  done(t("simple.set.exported"));
}
const more = (e: MouseEvent) =>
  openMenu(e, [
    { label: t("common.import"), run: () => void read().catch(fail) },
    { label: t("common.export"), run: () => void write().catch(fail) },
  ]);
</script>

<template>
  <div class="o-texts">
    <div class="hd">
      <span>{{ text }}</span>
      <IcoBtn v-if="!fixed" icon="More" class="mo" :aria-label="t('common.more')" @click="more" />
    </div>
    <div class="ad">
      <Box v-model="draft" class="in" :placeholder="placeholder" :error="error" @enter="add" />
      <Btn :width="108" @click="add">{{ t("common.add") }}</Btn>
    </div>
    <Names class="all" :items="list" :label="name" @menu="menu" />
  </div>
</template>

<style scoped>
.o-texts {
  padding-bottom: 10px;
}
.hd {
  display: flex;
  justify-content: space-between;
  min-height: 40px;
}
.hd span {
  max-width: 567px;
  padding: 10px 10px 0;
  color: #989ca1;
}
.mo {
  margin: 5px 5px 0 0;
}
.ad {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 10px 15px;
}
.in {
  flex: 1;
}
.all {
  max-height: 200px;
  margin: 0 15px;
}
</style>
