<script setup lang="ts">
// 从 month 到 month, and what to do with them (数据 in 设置). Whole months, as in 1.x.
import { t } from "../../i18n";
import DateSel from "./DateSel.vue";

const from = defineModel<Date>("from", { required: true });
const to = defineModel<Date>("to", { required: true });
</script>

<template>
  <div class="o-months">
    <span>{{ t("simple.set.from") }}</span><DateSel v-model="from" type="month" class="d" />
    <span>{{ t("simple.set.to") }}</span><DateSel v-model="to" type="month" class="d" />
    <div class="b"><slot /></div>
  </div>
</template>

<style scoped>
.o-months {
  display: flex;
  align-items: center;
}
.d {
  margin: 0 10px;
}
.b {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-left: 20px;
}
</style>
