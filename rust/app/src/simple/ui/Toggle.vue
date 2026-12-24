<script setup lang="ts">
import { t } from "../../i18n";

withDefaults(defineProps<{ text?: string; left?: boolean; label?: string }>(), { text: undefined });
const on = defineModel<boolean>({ required: true });
</script>

<template>
  <button type="button" class="o-toggle" data-c="Toggle" role="switch" :aria-checked="on" :aria-label="label" :class="{ on, left }" @click="on = !on">
    <span class="track"><i /></span>
    <span class="tx">{{ text ?? t(on ? "simple.on" : "simple.off") }}</span>
  </button>
</template>

<style scoped>
.t1 .o-toggle {
  display: flex;
  align-items: center;
  height: 22px;
  color: inherit;
  cursor: pointer;
}
.t1 .o-toggle.left {
  flex-direction: row-reverse;
}
.track {
  width: 50px;
  height: 22px;
  padding: 5px;
  border-radius: 10px;
  background: #f5f5f5;
}
i {
  display: block;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #5d5d5d;
  transition: transform 0.2s linear;
}
.on .track {
  background: var(--o-theme);
}
.on i {
  background: #ffffff;
  transform: translateX(28px);
}
.tx {
  margin-left: 10px;
}
.left .tx {
  margin: 0 10px 0 0;
}
</style>
