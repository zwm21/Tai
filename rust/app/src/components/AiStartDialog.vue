<script setup lang="ts">
// The question before 让 AI 判断 (SortDialog.vue): which model says what the name does not tell and thinks of new categories,
// what is sent. Both need a service that writes: OpenAI, or one of the user's own with its one model; without one it can be
// entered here.
import { computed, ref } from "vue";
import { t, tn } from "../i18n";
import type { AiModel, AiStatus } from "../lib/api";
import { Button, Dialog, Segmented, Select, type SegOption, type SelectOption } from "./ui";

const props = defineProps<{ /** How many are asked. */ count: number; ai: AiStatus; /** The category for what fits nowhere. */ rest: string }>();
const emit = defineEmits<{ go: [model: AiModel]; key: []; close: [] }>();

const model = ref<AiModel>({ ...props.ai.model });
const writes = computed(() => props.ai.writer !== null);
const own = computed(() => (props.ai.writer === "custom" ? props.ai.own : null));
const dollars = (n: number) => (n < 1 ? n.toFixed(2) : String(n));
const offers = computed<SelectOption<string>[]>(() =>
  props.ai.offers.map((o) => ({ value: o.id, label: o.name, description: t("sort.ai.go.price", { a: dollars(o.input), b: dollars(o.output) }) })),
);
const efforts = computed<SegOption[]>(() => (["low", "medium", "high"] as const).map((x) => ({ value: x, label: t(`sort.ai.go.effort.${x}`) })));

const open = ref(true);
let then = () => {};
function leave(what: () => void) {
  then = what;
  open.value = false;
}
function onClosed() {
  then();
  setTimeout(() => emit("close"), 140);
}
</script>

<template>
  <Dialog v-model:open="open" :title="t('sort.ai')" :description="writes ? t('sort.ai.go.lead', { cat: rest }) : t('sort.ai.go.lead.pages')" :width="460" @close="onClosed">
    <div v-if="writes" class="opts">
      <span class="ol">{{ t("sort.ai.go.model") }}</span>
      <span v-if="own" class="truncate" :title="own.url">{{ own.model }}</span>
      <template v-else>
        <Select v-model="model.id" :options="offers" size="sm" :width="150" />
        <span class="ol two">{{ t("sort.ai.go.effort") }}</span>
        <Segmented v-model="model.effort" :options="efforts" size="sm" />
      </template>
    </div>
    <ul class="notes">
      <li v-if="writes">{{ tn(own ? "sort.ai.go.cost.own" : "sort.ai.go.cost", count) }}</li>
      <li v-if="writes">{{ t("sort.ai.go.sent") }}</li>
      <li v-else>{{ t("sort.ai.go.without", { cat: rest }) }}</li>
    </ul>
    <template #footer>
      <Button v-if="!writes" class="other" @click="leave(() => emit('key'))">{{ t("sort.ai.go.key") }}</Button>
      <Button @click="open = false">{{ t("common.cancel") }}</Button>
      <Button variant="primary" @click="leave(() => emit('go', model))">{{ t("sort.ai.go") }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.opts {
  display: flex;
  align-items: center;
  gap: 10px;
  /* room for the focus ring, the dialog cuts off what is above */
  padding-top: 3px;
}
.ol {
  flex: none;
  color: var(--muted-foreground);
}
.two {
  margin-left: auto;
}
.notes {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 0;
  padding-left: 16px;
  color: var(--muted-foreground);
}
.other {
  margin-right: auto;
}
</style>
