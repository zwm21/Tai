<script setup lang="ts">
// shadcn chart-card footer, one line (12-dense-varied §3 "footers are a single line"): "比前 30 天多 12% ↗" in medium
// foreground, then the muted note after a dot, ellipsized (full text on hover). dir picks the arrow (neutral: more
// screen time is neither good nor bad).
import Icon from "../Icon.vue";

defineProps<{ text: string; sub?: string; dir?: "up" | "down" | "flat" }>();
</script>

<template>
  <div class="ct" :title="sub ? `${text} · ${sub}` : text">
    <span class="tx">{{ text }}</span>
    <Icon v-if="dir === 'up'" name="trend" :size="12" :stroke="2" class="ar up" />
    <Icon v-else-if="dir === 'down'" name="trend-down" :size="12" :stroke="2" class="ar down" />
    <span v-if="sub" class="l2">{{ sub }}</span>
  </div>
</template>

<style scoped>
.ct {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  font-size: 11px;
  line-height: 15px;
  white-space: nowrap;
}
.tx {
  flex: none;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 500;
  color: var(--foreground);
}
.ar {
  flex: none;
  color: var(--foreground);
}
.l2 {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--muted-foreground);
}
.l2::before {
  content: "· ";
}
</style>
