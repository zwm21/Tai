<script setup lang="ts">
// 全天 ▾ / 工作时间 ▾ behind the period of 分类 and of a category: which hours of each day count, and from when to when
// work lasts (saved with the settings, lib/workHours.ts).
import { computed, ref } from "vue";
import { t } from "../../i18n";
import { clockText } from "../../i18n/fmt";
import { setWorkHours, workHours } from "../../lib/workHours";
import Icon from "../Icon.vue";
import { Popover, Segmented, Select } from "../ui";

const work = defineModel<boolean>({ required: true });
const open = ref(false);
const modes = computed(() => [
  { value: "all", label: t("cats.hours.all") },
  { value: "work", label: t("cats.hours.work") },
]);
const mode = computed({ get: () => (work.value ? "work" : "all"), set: (v: string) => (work.value = v === "work") });
const span = computed(workHours);
const from = computed({ get: () => span.value.from, set: (v: number) => void setWorkHours({ from: v, to: span.value.to }) });
const to = computed({ get: () => span.value.to, set: (v: number) => void setWorkHours({ from: span.value.from, to: v }) });
/** Hours `a` to `b`: neither list has one that is not possible. */
const list = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => ({ value: a + i, label: clockText(a + i) }));
</script>

<template>
  <Popover v-model:open="open" :width="264" padding="md">
    <template #trigger="{ toggle }">
      <button type="button" class="wh" :class="{ on: work, open }" :title="t('cats.hours.tip')" aria-haspopup="dialog" :aria-expanded="open" @click="toggle">
        {{ t(work ? "cats.hours.work" : "cats.hours.all") }}<Icon name="down" :size="11" />
      </button>
    </template>
    <Segmented v-model="mode" :options="modes" size="sm" block />
    <template v-if="work">
      <div class="row">
        <span>{{ t("cats.hours.from") }}</span>
        <Select v-model="from" class="sel" size="sm" width="100%" :options="list(0, span.to - 1)" />
        <span>{{ t("cats.hours.to") }}</span>
        <Select v-model="to" class="sel" size="sm" width="100%" :options="list(span.from + 1, 24)" />
      </div>
      <p class="note">{{ t("cats.hours.note") }}</p>
    </template>
  </Popover>
</template>

<style scoped>
.wh {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 20px;
  padding: 0 5px;
  margin: 0 -1px 0 -4px;
  border: 0;
  border-radius: 5px;
  background: none;
  color: var(--foreground);
  font: inherit;
  line-height: 20px;
  white-space: nowrap;
  cursor: pointer;
}
.wh.on {
  color: var(--primary-text);
}
.wh:hover,
.wh.open {
  background: var(--hover);
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
  font-size: 12px;
}
.sel {
  flex: 1;
}
.note {
  margin: 8px 0 0;
  font-size: 11px;
  line-height: 1.45;
  color: var(--muted-foreground);
}
</style>
