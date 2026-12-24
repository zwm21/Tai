<script setup lang="ts">
// Messages and questions of 1.x: a box that comes down from the top edge over the darkened window. Shared code asks through
// lib/ui.ts and lib/store.ts; that comes out here as well, and so does its bar with a button, which stays without darkening.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../i18n";
import { openDialogs, openPopovers } from "../components/ui/dialogs";
import { runUndo, toasts, undoToast } from "../lib/store";
import { dialog, resolveDialog } from "../lib/ui";
import { asked, said, say, wrong, type Ask } from "./msg";
import Box from "./ui/Box.vue";
import Btn from "./ui/Btn.vue";
import Ico from "./ui/Ico.vue";
import IcoBtn from "./ui/IcoBtn.vue";

// ---- messages
let timer: ReturnType<typeof setTimeout> | undefined;
watch(said, (s) => {
  clearTimeout(timer);
  if (s) timer = setTimeout(() => (said.value = null), 3350);
});
let seen = 0;
watch(
  () => toasts.value.at(-1),
  (l) => {
    if (!l || l.id <= seen) return;
    seen = l.id;
    if (l.kind === "error") wrong(l.text);
    else say(l.text, "success");
  },
);

// ---- questions
const q = computed<(Ask & { danger?: boolean; max?: number }) | null>(() => {
  if (asked.value) return asked.value;
  const d = dialog.value;
  if (!d) return null;
  return {
    title: d.title,
    message: d.input === undefined ? (d.message ?? "") : (d.placeholder ?? d.message ?? ""),
    input: d.input,
    ok: d.ok,
    danger: d.danger,
    max: d.maxLength,
    resolve: (v) => {
      if (v !== null && dialog.value) dialog.value.input = v;
      resolveDialog(v !== null);
    },
  };
});
const text = ref("");
const box = ref<InstanceType<typeof Box>>();
const id = Symbol("ask");
watch(q, async (n, o) => {
  if (n) openPopovers.add(id);
  else openPopovers.delete(id);
  if (!n || (o && o.title === n.title && o.message === n.message)) return;
  text.value = n.input ?? "";
  await nextTick();
  if (n.input !== undefined) box.value?.focus();
  else (document.activeElement as HTMLElement | null)?.blur();
});
function answer(yes: boolean) {
  const a = q.value;
  if (!a) return;
  if (yes && a.input !== undefined && a.check && !a.check(text.value)) return;
  const v = yes ? (a.input === undefined ? "" : text.value) : null;
  if (asked.value) asked.value = null;
  a.resolve(v);
}
function key(e: KeyboardEvent) {
  if (!q.value || e.isComposing) return;
  if (e.key === "Escape") answer(false);
  else if (e.key === "Enter" && !(e.target as HTMLElement).closest("button")) answer(true);
  else return;
  e.preventDefault();
  e.stopPropagation();
}
onMounted(() => window.addEventListener("keydown", key, true));
onBeforeUnmount(() => {
  clearTimeout(timer);
  openPopovers.delete(id);
  window.removeEventListener("keydown", key, true);
});
</script>

<template>
  <Teleport to="body">
    <div class="t1 o-over">
      <Transition name="note">
        <div v-if="undoToast" v-show="!openDialogs.length" :key="undoToast.id" class="say info note" role="status">
          <Ico n="Info" class="ic" /><span>{{ undoToast.text }}</span>
          <Btn kind="theme" @click="runUndo">{{ undoToast.label ?? t("common.undo") }}</Btn>
          <IcoBtn icon="ChromeClose" :size="10" :aria-label="t('common.close')" @click="undoToast = null" />
        </div>
      </Transition>
      <Transition name="mask"><div v-if="said || q" class="mask" @click="said = null" /></Transition>
      <Transition name="ask">
        <div v-if="q" class="ask" :class="{ wide: q.input !== undefined }" role="alertdialog" :aria-label="q.title">
          <b>{{ q.title }}</b>
          <Box v-if="q.input !== undefined" ref="box" v-model="text" :placeholder="q.message" :max="q.max" />
          <p v-else>{{ q.message }}</p>
          <div class="ft">
            <Btn :width="100" @click="answer(false)">{{ t("common.cancel") }}</Btn>
            <Btn :width="100" :kind="q.danger ? 'danger' : 'theme'" @click="answer(true)">{{ q.ok ?? t("common.ok") }}</Btn>
          </div>
        </div>
      </Transition>
      <Transition name="say">
        <div v-if="said" class="say" :class="said.kind" role="status" @click="said = null"><Ico :n="said.icon" class="ic" /><span>{{ said.text }}</span></div>
      </Transition>
    </div>
  </Teleport>
</template>

<style scoped>
.o-over {
  position: fixed;
  z-index: 90;
  inset: 1px;
  overflow: hidden;
  pointer-events: none;
}
.o-over > * {
  pointer-events: auto;
}
.mask {
  position: absolute;
  inset: 0;
  background: #000000;
  opacity: 0.6;
}
.mask-enter-active,
.mask-leave-active {
  transition: opacity 0.25s linear;
}
.mask-enter-from,
.mask-leave-to {
  opacity: 0;
}
/* white in both themes, as in 1.x; its text was white as well in the dark one */
.say,
.ask {
  position: absolute;
  left: 50%;
  top: 0;
  translate: -50%;
  padding: 15px;
  border-radius: 12px;
  background: #ffffff;
  box-shadow: 3.5px 3.5px 10px rgb(0 0 0 / 0.1);
  color: #000000;
}
.say {
  display: flex;
  width: max-content;
  max-width: 320px;
}
.say .ic {
  margin-right: 12px;
}
.say > span {
  min-width: 0;
  overflow-wrap: anywhere;
  line-height: 18px;
}
.success {
  background: #24bf5f;
  color: #ffffff;
}
.error {
  background: #f54f4e;
  color: #ffffff;
}
/* 1.x had none: at the bottom, where it covers nothing of the 1.x pages that matters */
.note {
  top: auto;
  bottom: 20px;
  max-width: min(560px, 90%);
  align-items: center;
  gap: 10px;
}
.note .ic {
  margin: 0;
}
.note :deep(.o-ibtn) {
  color: #000000;
}
.note-enter-active,
.note-leave-active {
  transition: transform 0.35s cubic-bezier(0.12, 0, 0.39, 0);
}
.note-enter-from,
.note-leave-to {
  transform: translateY(150px);
}
.say-enter-active,
.say-leave-active {
  transition: transform 0.35s cubic-bezier(0.12, 0, 0.39, 0);
}
.say-enter-from,
.say-leave-to {
  transform: translateY(-150px);
}
.ask {
  top: 10px;
  width: 300px;
  border-radius: 10px;
}
.ask.wide {
  width: 350px;
}
.ask b {
  display: block;
  height: 40px;
  font-size: 16px;
  font-weight: 700;
}
.ask p {
  margin: 0;
  white-space: pre-line;
  overflow-wrap: anywhere;
}
.ft {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 20px;
}
.wide .ft {
  margin-top: 10px;
}
.ask-enter-active {
  transition: transform 0.15s linear;
}
.ask-leave-active {
  transition: transform 0.12s linear;
}
.ask-enter-from,
.ask-leave-to {
  transform: translateY(-220px);
}
</style>
