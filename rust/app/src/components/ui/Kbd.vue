<script setup lang="ts">
import { computed, useSlots, type VNode } from "vue";

withDefaults(defineProps<{ size?: "sm" | "md" }>(), { size: "sm" });
const slots = useSlots();
const text = (nodes: VNode[] | undefined): string =>
  (nodes ?? []).map((n) => (typeof n.children === "string" ? n.children : Array.isArray(n.children) ? text(n.children as VNode[]) : "")).join("");
const keys = computed(() => text(slots.default?.()).trim().split(/\s+/).filter(Boolean));
</script>

<template>
  <span class="ui-kbd-group">
    <kbd v-for="(k, i) in keys" :key="i" class="ui-kbd" :class="`s-${size}`">{{ k }}</kbd>
  </span>
</template>

<style scoped>
.ui-kbd-group {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex: none;
}
.ui-kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 16px;
  min-width: 16px;
  padding: 0 3px;
  border-radius: var(--radius-sm);
  background: var(--muted);
  border: 1px solid var(--border);
  border-bottom-width: 1.5px;
  font-family: var(--font);
  font-size: 10px;
  font-weight: var(--fw-medium);
  line-height: 1;
  color: var(--muted-foreground);
}
.s-md {
  height: 18px;
  min-width: 18px;
}
</style>
