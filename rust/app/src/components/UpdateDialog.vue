<script setup lang="ts">
// 有新版本: what is new in it, and getting it: 下载并更新, for a Scoop copy the command, else the download page. After the
// update the same dialog shows what has changed. Opened by lib/update.ts; the work is done in update_job.rs.
import { computed, ref, watch } from "vue";
import { lang, t } from "../i18n";
import { api, type Update } from "../lib/api";
import { fileSize } from "../lib/backup";
import { errText } from "../lib/err";
import { releaseNotes } from "../lib/notes";
import { fail, onScreen, state, toast } from "../lib/store";
import { copyText } from "../lib/ui";
import { installUpdate, markTold, updateReq } from "../lib/update";
import { Button, Dialog, IconButton, Meter } from "./ui";

const SCOOP = ["scoop update", "scoop update tai"];

const { done } = updateReq.value!;
const u = ref<Update>(updateReq.value!);
const open = ref(true);
const notes = computed(() => releaseNotes(u.value.notes, lang.value));
const job = computed(() => (done ? null : state.updateJob));
const phase = computed(() => job.value?.phase);
/** Tai can do it itself. */
const self = computed(() => u.value.how === "setup" || u.value.how === "portable");

// 下载并更新 asks GitHub again: by now there can be a later one.
watch(
  () => (state.update?.version === job.value?.version ? state.update : null),
  (n) => {
    if (!n) return;
    u.value = n;
    markTold(n);
  },
);
// One click does it all while the user looks at it. Otherwise nothing closes behind their back: there is a button.
watch(phase, (now, before) => {
  if (before === "downloading" && now === "ready" && open.value && onScreen.value && document.hasFocus()) installUpdate();
});

const visit = (url: string) => api.openUrl(url).catch(fail);
function openPage() {
  open.value = false;
  void visit(u.value.url);
}
const start = () => api.updateStart().catch(fail);
const cancel = () => api.updateCancel().catch(fail);
/** 取消 was clicked; the download ends with its next answer from the network. */
const stopping = ref(false);
watch(phase, () => (stopping.value = false));
function stop() {
  stopping.value = true;
  cancel();
}
async function copy() {
  try {
    await copyText(SCOOP.join("\n"));
    toast(t("common.copied"));
  } catch (e) {
    fail(e);
  }
}
async function skip() {
  try {
    await api.skipUpdate(u.value.version);
    if (state.update?.version === u.value.version) state.update = null;
    open.value = false;
  } catch (e) {
    fail(e);
  }
}
function onClosed() {
  if (phase.value === "failed") cancel();
  // let the leave transition play before App.vue unmounts us
  setTimeout(() => (updateReq.value = null), 140);
}
</script>

<template>
  <Dialog
    v-model:open="open"
    :title="t(done ? 'update.done' : 'set.update.found', { v: u.version })"
    :description="done ? undefined : t('update.current', { v: u.current })"
    :width="480"
    :busy="phase === 'installing'"
    @close="onClosed"
  >
    <!-- focusable: the arrow keys scroll it -->
    <div class="notes" tabindex="0" role="document">
      <component :is="b.kind === 'h' ? 'h3' : 'p'" v-for="(b, i) in notes" :key="i" :class="[b.kind, { sub: b.sub }]">
        <template v-for="(x, j) in b.text" :key="j">
          <span v-if="x.url" class="lnk" role="link" tabindex="0" :title="x.url" @click="visit(x.url)" @keydown.enter="visit(x.url)">{{ x.t }}</span>
          <code v-else-if="x.code">{{ x.t }}</code>
          <b v-else-if="x.b">{{ x.t }}</b>
          <template v-else>{{ x.t }}</template>
        </template>
      </component>
      <p v-if="!notes.length" class="p">{{ t("update.noNotes") }}</p>
    </div>

    <div v-if="!done" class="get" aria-live="polite">
      <template v-if="job && phase === 'downloading'">
        <Meter :value="job.done" :max="job.total || 1" :height="6" />
        <span class="tnum">{{ job.done ? t("update.downloading", { done: fileSize(job.done), total: fileSize(job.total) }) : t("update.connecting") }}</span>
      </template>
      <span v-else-if="phase === 'ready'">{{ t("update.ready") }}</span>
      <span v-else-if="phase === 'installing'">{{ t("update.installing") }}</span>
      <span v-else-if="phase === 'failed'" class="bad">{{ errText(job?.error) }}</span>
      <template v-else-if="u.how === 'scoop'">
        <span>{{ t("update.scoop") }}</span>
        <div class="cmd">
          <code>{{ SCOOP.join("\n") }}</code>
          <IconButton icon="copy" size="sm" :title="t('common.copy')" @click="copy" />
        </div>
      </template>
      <span v-else-if="self">{{ t("update.about", { size: fileSize(u.size) }) }}</span>
    </div>

    <template #footer>
      <Button v-if="done" variant="primary" @click="open = false">{{ t("common.close") }}</Button>
      <template v-else-if="phase === 'downloading'">
        <Button :loading="stopping" @click="stop">{{ t("common.cancel") }}</Button>
      </template>
      <template v-else-if="phase === 'ready' || phase === 'installing'">
        <Button variant="primary" :loading="phase === 'installing'" @click="installUpdate">{{ t("update.restart") }}</Button>
      </template>
      <template v-else>
        <Button v-if="self" variant="ghost" class="by-hand" icon="external" @click="openPage">{{ t("set.update.download") }}</Button>
        <Button v-if="!u.skipped && phase !== 'failed'" variant="ghost" @click="skip">{{ t("update.skip") }}</Button>
        <Button v-if="self" variant="primary" @click="start">{{ t(phase === "failed" ? "common.retry" : "update.get") }}</Button>
        <Button v-else variant="primary" icon="external" @click="openPage">{{ t("set.update.download") }}</Button>
      </template>
    </template>
  </Dialog>
</template>

<style scoped>
.notes {
  max-height: 340px;
  overflow-y: auto;
  outline: none;
  font-size: var(--fs-base);
  line-height: 1.6;
  color: var(--foreground);
  overflow-wrap: anywhere;
  user-select: text;
}
.h {
  margin: 14px 0 4px;
  font-size: var(--fs-section);
  font-weight: 600;
}
.h:first-child {
  margin-top: 0;
}
.p,
.li {
  margin: 0 0 6px;
}
.li {
  position: relative;
  padding-left: 14px;
}
.li::before {
  content: "";
  position: absolute;
  left: 3px;
  top: 0.7em;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--subtle-foreground);
}
.p.sub {
  padding-left: 14px;
  color: var(--muted-foreground);
}
.li.sub {
  margin-left: 14px;
}
b {
  font-weight: 600;
}
code {
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
}
.lnk {
  color: var(--primary-text);
  cursor: pointer;
}
.lnk:hover,
.lnk:focus-visible {
  text-decoration: underline;
}
.get {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  font-size: var(--fs-base);
  line-height: 1.5;
  color: var(--muted-foreground);
}
.get:empty {
  display: none;
}
.bad {
  color: var(--destructive);
}
.cmd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 8px 8px 12px;
  border-radius: var(--radius-md);
  background: var(--muted);
  color: var(--foreground);
  user-select: text;
}
.cmd code {
  white-space: pre;
}
/* its icon stands under the text above */
.by-hand {
  margin: 0 auto 0 -12px;
}
</style>
