<script setup lang="ts">
import type { IconName } from "../icons";
import Ico from "./Ico.vue";

withDefaults(defineProps<{ icon?: IconName; size?: number; tone?: "grey" | "theme" }>(), { size: 16, tone: "grey" });
</script>

<template>
  <span class="o-tag" :class="tone"><Ico v-if="icon" :n="icon" :size="size" /><slot /></span>
</template>

<style scoped>
.o-tag {
  gap: 5px;
}
.grey {
  background: color-mix(in srgb, var(--o-hover) 50%, transparent);
  color: var(--o-sub);
}
.theme {
  background: color-mix(in srgb, var(--o-theme) 20%, transparent);
  color: var(--o-theme);
}
</style>
