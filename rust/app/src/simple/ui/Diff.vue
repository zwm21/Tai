<script setup lang="ts">
// More or less than before (DiffValue).
import { computed } from "vue";
import Ico from "./Ico.vue";

const props = defineProps<{ now: number; last: number; /** As a number, not as a share. */ count?: boolean }>();
const diff = computed(() => {
  const { now, last, count } = props;
  const d = now - last;
  if (!d) return { icon: "SubtractBold" as const, text: "" };
  return { icon: d > 0 ? ("ArrowUp8" as const) : ("ArrowDown8" as const), text: count ? String(Math.abs(d)) : `${(last ? Math.abs((d / last) * 100) : 100).toFixed(2)}%` };
});
</script>

<template>
  <span class="o-diff"><Ico :n="diff.icon" :size="10" />{{ diff.text }}</span>
</template>

<style scoped>
.o-diff {
  display: flex;
  align-items: center;
  height: 18px;
  color: var(--o-default);
}
</style>
