<script setup lang="ts">
import type { IconName } from "../icons";
import Ico from "./Ico.vue";

withDefaults(defineProps<{ icon: IconName; size?: number; w?: number; h?: number; color?: string }>(), { size: 16, w: 35, h: 35 });
</script>

<template>
  <button type="button" class="o-ibtn" data-c="IconButton" :style="{ width: `${w}px`, height: `${h}px`, color }"><Ico :n="icon" :size="size" /></button>
</template>

<style scoped>
.t1 .o-ibtn {
  display: grid;
  place-items: center;
  flex: none;
  border-radius: 4px;
  color: var(--o-text);
}
.t1 .o-ibtn:hover {
  background: var(--o-hover);
}
.t1 .o-ibtn:active {
  background: var(--o-theme);
  color: #ffffff !important;
}
</style>
