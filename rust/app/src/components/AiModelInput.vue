<script setup lang="ts">
// The name of a model of the user's own service (AiKeyDialog.vue): typed, or picked from what the service lists.
import { computed, nextTick, ref } from "vue";
import { t } from "../i18n";
import { api } from "../lib/api";
import { errText } from "../lib/err";
import { Button, Input, Popover } from "./ui";

const props = defineProps<{ url: string; secret: string; disabled?: boolean; invalid?: boolean }>();
const model = defineModel<string>({ required: true });
const emit = defineEmits<{ wrong: [text: string] }>();

const open = ref(false);
const busy = ref(false);
const all = ref<string[]>([]);
/** The service the list is of. */
let of = "";
const at = ref(-1);
const list = ref<HTMLElement>();
/** What was typed is a part of these names; all of them when it is a whole one or none. */
const shown = computed(() => {
  const q = model.value.trim().toLowerCase();
  const some = all.value.filter((m) => m.toLowerCase().includes(q));
  return some.length && !all.value.includes(model.value.trim()) ? some : all.value;
});

async function toggle() {
  if (open.value) return void (open.value = false);
  const mine = `${props.url}\n${props.secret}`;
  if (of !== mine || !all.value.length) {
    if (busy.value) return;
    busy.value = true;
    emit("wrong", "");
    try {
      all.value = (await api.aiOwnModels(props.url, props.secret)).sort((a, b) => a.localeCompare(b));
      of = mine;
      if (!all.value.length) emit("wrong", t("ai.own.models.none"));
    } catch (e) {
      all.value = [];
      emit("wrong", errText(e));
    } finally {
      busy.value = false;
    }
  }
  open.value = all.value.length > 0;
  at.value = shown.value.indexOf(model.value.trim());
  show();
}
const show = () => nextTick(() => list.value?.children[at.value]?.scrollIntoView({ block: "nearest" }));
function pick(m: string) {
  model.value = m;
  open.value = false;
}
function onKey(e: KeyboardEvent) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (step) {
    e.preventDefault();
    if (!open.value) return void (step > 0 && props.url.trim() && toggle());
    at.value = Math.min(shown.value.length - 1, Math.max(0, at.value + step));
    show();
  } else if (e.key === "Enter" && open.value && shown.value[at.value]) {
    e.preventDefault();
    pick(shown.value[at.value]);
  } else if (e.key === "Escape" && open.value) {
    e.stopPropagation();
    open.value = false;
  }
}
</script>

<template>
  <Popover v-model:open="open" width="trigger" padding="none" :disabled="disabled">
    <template #trigger>
      <Input v-model="model" class="in" :placeholder="t('ai.own.model.ph')" :aria-label="t('sort.ai.go.model')" :disabled="disabled" :invalid="invalid" @keydown="onKey" @update:model-value="at = -1">
        <template #suffix>
          <Button size="sm" variant="ghost" icon="down" :title="t('ai.own.models')" :aria-label="t('ai.own.models')" :loading="busy" :disabled="disabled || busy || !url.trim()" @click="toggle" />
        </template>
      </Input>
    </template>
    <div ref="list" class="list" role="listbox">
      <div v-for="(m, i) in shown" :key="m" class="opt truncate" role="option" :title="m" :aria-selected="m === model" :class="{ active: i === at }" @mousemove="at = i" @mousedown.prevent @click="pick(m)">{{ m }}</div>
    </div>
  </Popover>
</template>

<style scoped>
.in {
  width: 100%;
  padding-right: 2px;
}
.list {
  max-height: 220px;
  overflow-y: auto;
  padding: 4px;
}
.opt {
  padding: 5px 8px;
  border-radius: var(--radius-sm);
  cursor: pointer;
}
.opt.active {
  background: var(--accent);
}
.opt[aria-selected="true"] {
  font-weight: 600;
}
</style>
