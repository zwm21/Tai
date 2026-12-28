<script setup lang="ts">
// The key for 让 AI 判断: which service, the key (tried before it is kept), what is sent. Mounted in App.vue while
// lib/sorting.ts `aiKeyReq` is set. A key that is saved never comes back to the page, only its last characters.
import { computed, onMounted, ref } from "vue";
import { t } from "../i18n";
import { api, type AiProvider } from "../lib/api";
import { errText } from "../lib/err";
import { AI_NAMES, ai, aiKeyReq, loadAi } from "../lib/sorting";
import { fail, toast } from "../lib/store";
import { Button, Dialog, Input, Segmented, type SegOption } from "./ui";

const KEYS_AT: Record<AiProvider, string> = { openai: "https://platform.openai.com/api-keys", jev: "https://console.typesafe.ai/keys" };

const { then: after, only } = aiKeyReq.value ?? {};
const open = ref(true);
const provider = ref<AiProvider>(only ?? ai.value?.provider ?? "openai");
const key = ref("");
const wrong = ref("");
const busy = ref(false);
const options = computed<SegOption[]>(() => (Object.keys(AI_NAMES) as AiProvider[]).filter((p) => !only || p === only).map((p) => ({ value: p, label: AI_NAMES[p] })));
const end = computed(() => ai.value?.keys[provider.value]);
const saved = computed(() => end.value !== undefined);
/** A new key, or the other service. */
const change = computed(() => !!key.value.trim() || (!only && saved.value && provider.value !== ai.value?.provider));
onMounted(async () => {
  await loadAi();
  if (ai.value && !only) provider.value = ai.value.provider;
});
function pick(p: AiProvider) {
  provider.value = p;
  key.value = "";
  wrong.value = "";
}

let done = false;
async function save() {
  if (busy.value || !change.value) return;
  busy.value = true;
  wrong.value = "";
  try {
    if (key.value.trim()) {
      ai.value = await api.aiSaveKey(provider.value, key.value.trim(), !only);
      toast(t("ai.saved"));
    } else {
      ai.value = await api.aiUse(provider.value);
    }
    done = true;
    open.value = false;
  } catch (e) {
    wrong.value = errText(e);
  } finally {
    busy.value = false;
  }
}
async function remove() {
  busy.value = true;
  try {
    ai.value = await api.aiRemoveKey(provider.value);
    toast(t("ai.removed"));
  } catch (e) {
    fail(e);
  } finally {
    busy.value = false;
  }
}
function onClosed() {
  key.value = "";
  // let the leave transition play before App.vue unmounts us
  setTimeout(() => {
    aiKeyReq.value = null;
    if (done) after?.();
  }, 140);
}
</script>

<template>
  <Dialog v-model:open="open" :title="t('ai.title')" :description="t('ai.lead')" :width="460" :busy="busy" :close-on-mask="false" @close="onClosed">
    <div class="row">
      <span class="ol">{{ t("ai.service") }}</span>
      <Segmented :model-value="provider" :options="options" size="sm" @change="pick" />
      <span class="sp" />
      <Button size="sm" variant="ghost" icon-right="external" @click="api.openUrl(KEYS_AT[provider]).catch(fail)">{{ t("ai.key.get") }}</Button>
    </div>
    <form class="key" @submit.prevent="save">
      <Input
        v-model="key"
        type="password"
        class="in"
        :placeholder="saved ? t('ai.key.there', { x: end || '…' }) : t('ai.key.new')"
        :aria-label="t('ai.key')"
        :invalid="!!wrong"
        :disabled="busy"
        autofocus
        @update:model-value="wrong = ''"
      />
      <p v-if="wrong" class="wrong" role="alert">{{ wrong }}</p>
    </form>
    <ul class="notes">
      <li>{{ t("ai.note.sent") }}</li>
      <li>{{ t("ai.note.kept") }}</li>
      <li>{{ t("ai.note.cost") }}</li>
    </ul>
    <template #footer>
      <Button v-if="saved" variant="ghost" class="del" :disabled="busy" @click="remove">{{ t("ai.remove") }}</Button>
      <Button :disabled="busy" @click="open = false">{{ t("common.cancel") }}</Button>
      <Button variant="primary" :loading="busy" :disabled="busy || !change" @click="save">{{ t(key.trim() || !saved || only ? "ai.save" : "ai.use") }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  /* room for the focus ring, the dialog cuts off what is above */
  padding-top: 3px;
}
.ol {
  color: var(--muted-foreground);
}
.sp {
  flex: 1;
}
.key {
  padding: 0 3px;
}
.in {
  width: 100%;
}
.wrong {
  margin-top: 6px;
  font-size: 11.5px;
  color: var(--destructive);
}
.notes {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: 0;
  padding-left: 16px;
  list-style: disc;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.del {
  margin-right: auto;
}
</style>
