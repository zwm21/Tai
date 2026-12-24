<script setup lang="ts">
import type { IconName } from "../icons";
import Ico from "./Ico.vue";

defineProps<{ icon: IconName; value: string | number; unit: string; label: string }>();
</script>

<template>
  <div class="o-card o-figure">
    <span class="ib"><Ico :n="icon" /></span>
    <div class="tx">
      <div class="v"><b>{{ value }}</b> {{ unit }}</div>
      <div class="l o-one">{{ label }}</div>
    </div>
    <div class="r"><slot /></div>
  </div>
</template>

<style scoped>
.o-figure {
  display: flex;
  align-items: center;
  height: 65.56px;
  padding: 10px;
  color: var(--o-sub);
}
.ib {
  display: grid;
  place-items: center;
  flex: none;
  width: 40px;
  height: 40px;
  border-radius: 14px;
  background: var(--o-theme);
  color: #ffffff;
}
.tx {
  flex: 1;
  min-width: 0;
  margin-left: 10px;
}
.v {
  height: 26.6px;
  line-height: 26.6px;
  white-space: nowrap;
}
b {
  font-size: 20px;
  font-weight: 400;
  color: var(--o-default);
}
.l {
  margin-top: 3px;
}
.r {
  display: flex;
  align-self: flex-end;
}
</style>
