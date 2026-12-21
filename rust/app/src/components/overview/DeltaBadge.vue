<script setup lang="ts">
// shadcn dashboard-01 Δ badge, dense (design/12 §3): outline pill, trend arrow + signed text ("↗ +12%"). The arrow
// carries the direction; up/down tint the text with chart-1 / chart-2 so every KPI carries a touch of colour.
import Icon from "../Icon.vue";

defineProps<{ dir: "up" | "down" | "flat"; text: string; title?: string }>();
</script>

<template>
  <span class="db tnum" :class="dir" :title="title">
    <Icon v-if="dir === 'up'" name="trend" :size="11" />
    <Icon v-else-if="dir === 'down'" name="trend-down" :size="11" />
    <Icon v-else name="minus" :size="11" />
    {{ text }}
  </span>
</template>

<style scoped>
.db {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 18px;
  padding: 0 5px;
  border: 1px solid var(--card-border);
  border-radius: 5px;
  font-size: 10.5px;
  font-weight: 500;
  line-height: 1;
  color: var(--foreground);
  white-space: nowrap;
}
.db.up {
  color: var(--chart-1);
}
.db.down {
  color: var(--chart-2);
}
</style>
