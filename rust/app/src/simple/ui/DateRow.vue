<script setup lang="ts">
// The date below the tabs 按天, 按周, 按月 and 按年.
import { computed } from "vue";
import { t } from "../../i18n";
import type { Period } from "../period";
import { dayText } from "../text";
import DateSel from "./DateSel.vue";
import Pick from "./Pick.vue";

const props = defineProps<{ of: Period }>();
const at = props.of.at;
const weeks = computed(() => [
  { value: 0, label: t("period.name.thisWeek") },
  { value: 1, label: t("period.name.lastWeek") },
]);
</script>

<template>
  <div class="o-row o-dates">
    <DateSel v-if="at.tab === 0" v-model="at.day" />
    <template v-else-if="at.tab === 1">
      <Pick v-model="at.week" :options="weeks" :label="t('simple.by.week')" />
      <span class="wk">{{ t("simple.range", { from: dayText(of.range.value.start), to: dayText(of.range.value.end) }) }}</span>
    </template>
    <DateSel v-else-if="at.tab === 2" v-model="at.month" type="month" />
    <DateSel v-else v-model="at.year" type="year" />
  </div>
</template>

<style scoped>
.o-dates {
  height: 38px;
}
.wk {
  margin-left: 20px;
  font-size: 14px;
  color: var(--o-default);
}
</style>
