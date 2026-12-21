<script setup lang="ts">
import { computed } from "vue";
import AppIcon from "../AppIcon.vue";

const props = withDefaults(
  defineProps<{ file?: string; name: string; size?: number; kind?: "app" | "site" | "category"; color?: string }>(),
  { size: 20, kind: "app" },
);
const inner = computed(() => Math.round(props.size * (props.kind === "site" ? 0.7 : 0.8)));
</script>

<template>
  <AppIcon v-if="kind === 'app'" :file="file" :name="name" :size="size" :radius="Math.round(size * 0.22)" />
  <span
    v-else
    class="ui-av"
    :class="kind"
    :style="{
      width: size + 'px',
      height: size + 'px',
      background: kind === 'category' && color ? `color-mix(in oklab, ${color} 14%, transparent)` : undefined,
    }"
  >
    <AppIcon :file="file" :name="name" :size="inner" :radius="kind === 'site' ? 2 : 3" />
  </span>
</template>

<style scoped>
.ui-av {
  display: inline-grid;
  place-items: center;
  flex: none;
  border-radius: var(--radius-sm);
  background: var(--muted);
  overflow: hidden;
}
</style>
