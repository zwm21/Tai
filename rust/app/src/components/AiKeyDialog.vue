<script setup lang="ts">
// The service for 让 AI 判断: which one, its key (tried before it is kept), of one of the user's own also the address and the
// model, what is sent. Mounted in App.vue while lib/sorting.ts `aiKeyReq` is set. A key that is saved never comes back to the
// page, only its last characters.
import { computed, onMounted, ref } from "vue";
import { t } from "../i18n";
import { api, type AiProvider } from "../lib/api";
import { errText } from "../lib/err";
import { ai, aiKeyReq, aiName, loadAi } from "../lib/sorting";
import { fail, toast } from "../lib/store";
import AiModelInput from "./AiModelInput.vue";
import { Button, Dialog, Input, Segmented, type SegOption } from "./ui";

const ALL: AiProvider[] = ["openai", "jev", "custom"];
const KEYS_AT: Partial<Record<AiProvider, string>> = { openai: "https://platform.openai.com/api-keys", jev: "https://console.typesafe.ai/keys" };

const { then: after, only } = aiKeyReq.value ?? {};
const open = ref(true);
const provider = ref<AiProvider>(only?.[0] ?? ai.value?.provider ?? "openai");
const own = computed(() => provider.value === "custom");
const key = ref("");
const url = ref("");
const model = ref("");
const wrong = ref("");
const busy = ref(false);
const options = computed<SegOption[]>(() => ALL.filter((p) => !only || only.includes(p)).map((p) => ({ value: p, label: aiName(p) })));
const end = computed(() => ai.value?.keys[provider.value]);
const saved = computed(() => end.value !== undefined);
const hostOf = (at: string) => at.trim().toLowerCase().replace(/^https?:\/\//, "").split(/[/?#]/)[0];
/** The key that is kept belongs to the service it was entered for. */
const ownEnd = computed(() => (hostOf(url.value) === hostOf(ai.value?.own?.url ?? "") ? end.value : ""));
/** Something to try before it is kept. */
const typed = computed(() => {
  if (!own.value) return !!key.value.trim();
  const is = ai.value?.own;
  return !!url.value.trim() && !!model.value.trim() && (!!key.value.trim() || !is || url.value.trim() !== is.url || model.value.trim() !== is.model);
});
/** That, or another service. */
const change = computed(() => typed.value || (!only && saved.value && provider.value !== ai.value?.provider));
function showOwn() {
  [url.value, model.value] = [ai.value?.own?.url ?? "", ai.value?.own?.model ?? ""];
}
onMounted(async () => {
  await loadAi();
  if (ai.value && !only) provider.value = ai.value.provider;
  showOwn();
});
function pick(p: AiProvider) {
  provider.value = p;
  key.value = "";
  wrong.value = "";
  showOwn();
}

let done = false;
async function save() {
  if (busy.value || !change.value) return;
  busy.value = true;
  wrong.value = "";
  try {
    if (typed.value && own.value) {
      ai.value = await api.aiSaveOwn(url.value.trim(), model.value.trim(), key.value.trim(), !only);
      toast(t("ai.own.saved"));
    } else if (typed.value) {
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
    toast(t(own.value ? "ai.own.removed" : "ai.removed"));
    showOwn();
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
      <Button v-if="KEYS_AT[provider]" size="sm" variant="ghost" icon-right="external" @click="api.openUrl(KEYS_AT[provider]!).catch(fail)">{{ t("ai.key.get") }}</Button>
    </div>
    <form v-if="own" class="key own" @submit.prevent="save">
      <span class="ol">{{ t("ai.own.url") }}</span>
      <Input v-model="url" class="in" placeholder="https://api.deepseek.com/v1" :aria-label="t('ai.own.url')" :disabled="busy" autofocus @update:model-value="wrong = ''" />
      <span class="ol">{{ t("ai.key") }}</span>
      <Input v-model="key" type="password" class="in" :placeholder="ownEnd ? t('ai.key.there', { x: ownEnd }) : t('ai.own.key.ph')" :aria-label="t('ai.key')" :disabled="busy" @update:model-value="wrong = ''" />
      <span class="ol">{{ t("sort.ai.go.model") }}</span>
      <AiModelInput v-model="model" :url="url.trim()" :secret="key.trim()" :disabled="busy" @update:model-value="wrong = ''" @wrong="wrong = $event" />
      <p v-if="wrong" class="wrong" role="alert">{{ wrong }}</p>
      <button type="submit" hidden />
    </form>
    <form v-else class="key" @submit.prevent="save">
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
      <li>{{ t(own ? "ai.note.sent.own" : "ai.note.sent") }}</li>
      <li>{{ t("ai.note.kept") }}</li>
      <li v-if="!own">{{ t("ai.note.cost") }}</li>
    </ul>
    <template #footer>
      <Button v-if="saved" variant="ghost" class="del" :disabled="busy" @click="remove">{{ t(own ? "ai.own.remove" : "ai.remove") }}</Button>
      <Button :disabled="busy" @click="open = false">{{ t("common.cancel") }}</Button>
      <Button variant="primary" :loading="busy" :disabled="busy || !change" @click="save">{{ t(typed || !saved || only ? "ai.save" : "ai.use") }}</Button>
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
.own {
  display: grid;
  grid-template-columns: auto 1fr;
  align-items: center;
  gap: 8px 10px;
  padding-left: 0;
}
.own .wrong {
  grid-column: 2;
  margin-top: 0;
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
