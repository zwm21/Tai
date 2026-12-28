<script setup lang="ts">
// An app or website in the lists of 整理未分类. Under the pointer: what it was used for, to remember it by. A click opens
// the website, or shows the program in its folder.
import { computed, ref } from "vue";
import { t } from "../i18n";
import { dateText } from "../i18n/fmt";
import { api, type ItemHint, type SortItem } from "../lib/api";
import { logError } from "../lib/errlog";
import { fail, toast } from "../lib/store";
import { dur } from "../lib/time";
import Icon from "./Icon.vue";
import { Tooltip } from "./ui";

/** `more`: lines of the list it is in, such as why it was put there. */
const props = defineProps<{ item: SortItem; more?: string[] }>();
const hint = ref<ItemHint | null>(null);
let asked: Promise<void> | null = null;
async function ask() {
  try {
    hint.value = await api.itemHint(props.item.kind, props.item.id);
  } catch (e) {
    asked = null;
    logError("item hint", e);
  }
}
const load = () => (asked ??= ask());
const facts = computed(() => [dur(props.item.seconds), hint.value?.last ? t("sort.hint.last", { date: dateText("date.iso", hint.value.last) }) : ""].filter(Boolean).join(" · "));
const about = computed(() => [props.item.about, hint.value?.description ?? ""].filter((x, i, v) => x && x !== props.item.name && v.indexOf(x) === i).join(" · "));
const icon = computed(() => (props.item.kind === "site" ? "external" : hint.value?.file ? "folder" : ""));
async function open(e: MouseEvent) {
  // Else the card is there again when the window comes back.
  if (e.detail) (e.currentTarget as HTMLElement).blur();
  try {
    if (props.item.kind === "site") return await api.openUrl(props.item.about);
    await load();
    const file = hint.value?.file;
    if (!file) return;
    if (await api.fileExists(file)) await api.revealInFolder(file);
    else toast(t("sort.hint.gone"), "error");
  } catch (e) {
    fail(e);
  }
}
</script>

<template>
  <Tooltip :max-width="320" class="hint" @pointerenter="load" @focusin="load">
    <button type="button" class="go" @click.stop="open"><slot /></button>
    <template #content>
      <div class="card">
        <b><span class="truncate">{{ item.name }}</span><Icon v-if="icon" :name="icon" :size="12" /></b>
        <span v-if="about" class="sub">{{ about }}</span>
        <span class="sub">{{ facts }}</span>
        <span v-for="x in more?.filter(Boolean)" :key="x" class="sub">{{ x }}</span>
        <ul v-if="hint?.titles.length">
          <li v-for="x in hint.titles" :key="x" class="truncate">{{ x }}</li>
        </ul>
      </div>
    </template>
  </Tooltip>
</template>

<style scoped>
.hint {
  flex: 1;
}
.go {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  text-align: left;
  border-radius: var(--radius-sm);
  cursor: pointer;
}
.go:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 1px;
}
.card {
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-width: 300px;
}
.card b {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
}
.card b svg {
  flex: none;
  color: var(--muted-foreground);
}
.sub {
  color: var(--muted-foreground);
}
.card ul {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 4px 0 0;
  padding: 5px 0 0;
  border-top: 1px solid var(--border-soft);
  list-style: none;
}
</style>
