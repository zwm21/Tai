<script setup lang="ts">
import type { IconName } from "../icons";
import Ico from "./Ico.vue";

withDefaults(defineProps<{ icon?: IconName; width?: number; kind?: "" | "danger" | "theme"; disabled?: boolean }>(), { kind: "" });
</script>

<template>
  <button type="button" class="o-btn" data-c="Button" :class="kind" :style="{ minWidth: width ? `${width}px` : undefined }" :disabled="disabled">
    <Ico v-if="icon" :n="icon" :size="12" class="ic" />
    <slot />
  </button>
</template>

<style scoped>
.t1 .o-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  flex: none;
  height: 35px;
  padding: 0 10px;
  border-radius: 4px;
  background: var(--o-bg);
  box-shadow: 1.4px 1.4px 5px rgb(128 128 128 / 0.1);
  color: var(--o-text);
  white-space: nowrap;
  transition: background 0.18s linear;
}
.ic {
  margin-right: 5px;
}
.t1 .o-btn:hover {
  background: var(--o-hover);
}
.t1 .o-btn.danger {
  background: var(--o-danger);
  color: #ffffff;
}
.t1 .o-btn.theme {
  background: var(--o-theme);
  color: #ffffff;
}
.t1 .o-btn.danger:hover,
.t1 .o-btn.theme:hover {
  background: var(--o-hover);
}
.t1 .o-btn:active {
  background: var(--o-theme);
  transition: none;
}
.t1 .o-btn:disabled {
  opacity: 0.5;
  pointer-events: none;
}
</style>
