<script setup lang="ts">
import { ref } from "vue";
import Icon from "../Icon.vue";
import type { TabOption } from "./types";
import { useIndicator } from "./useIndicator";

// shadcn Tabs (09 §1): variant "pill" (default) = muted track + white active pill; "underline" = legacy underline tabs.
const props = withDefaults(
  defineProps<{ options: TabOption<any>[]; size?: "sm" | "md"; bordered?: boolean; variant?: "pill" | "underline" }>(),
  { size: "md", bordered: false, variant: "pill" },
);
const model = defineModel<string | number>();
const emit = defineEmits<{ change: [v: any] }>();
const list = ref<HTMLElement>();
const { style, ready } = useIndicator(list, () => [model.value, props.options.map((o) => o.count)]);

function pick(o: TabOption<any>) {
  if (o.disabled || o.value === model.value) return;
  model.value = o.value;
  emit("change", o.value);
}
</script>

<template>
  <div class="ui-tabs" :class="[`s-${size}`, `v-${variant}`, { bordered }]">
    <div ref="list" class="list" role="tablist">
      <button
        v-for="o in options"
        :key="String(o.value)"
        type="button"
        role="tab"
        class="tab"
        :data-active="o.value === model ? 'true' : undefined"
        :aria-selected="o.value === model"
        :disabled="o.disabled"
        @click="pick(o)"
      >
        <Icon v-if="o.icon" :name="o.icon" :size="14" />
        <span>{{ o.label }}</span>
        <span v-if="o.count !== undefined" class="cnt tnum">{{ o.count }}</span>
      </button>
      <span class="ind" :class="{ ready }" :style="style" />
    </div>
    <div v-if="$slots.right" class="right"><slot name="right" /></div>
  </div>
</template>

<style scoped>
.ui-tabs {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.right {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
}
.list {
  position: relative;
  display: flex;
  align-items: stretch;
  min-width: 0;
}
.tab {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  color: var(--muted-foreground);
  white-space: nowrap;
  transition: color var(--dur-1);
}
.tab:hover,
.tab[data-active="true"] {
  color: var(--foreground);
}
.tab:disabled {
  opacity: 0.4;
  pointer-events: none;
}
.cnt {
  font-size: var(--fs-xs);
  color: var(--subtle-foreground);
  font-weight: var(--fw-medium);
}
.tab[data-active="true"] .cnt {
  color: var(--muted-foreground);
}
.ind {
  position: absolute;
  left: 0;
  pointer-events: none;
}
.ind.ready {
  transition: transform var(--dur-3) var(--ease-spring), width var(--dur-3) var(--ease-spring), opacity var(--dur-2);
}

/* ---- pill (shadcn) */
.v-pill .list {
  height: var(--h-md);
  padding: 3px;
  gap: 0;
  border-radius: var(--radius-md);
  background: var(--muted);
}
.v-pill.s-sm .list {
  height: var(--h-sm);
  padding: 2px;
}
.v-pill .tab {
  padding: 0 10px;
  border-radius: 4px;
}
.v-pill.s-sm .tab {
  padding: 0 8px;
  font-size: var(--fs-sm);
}
.v-pill .ind {
  top: 3px;
  bottom: 3px;
  z-index: 0;
  border-radius: 4px;
  background: var(--pill-bg);
  box-shadow: var(--shadow-pill);
}
.v-pill.s-sm .ind {
  top: 2px;
  bottom: 2px;
}
html.dark .v-pill .ind {
  background: var(--background);
}
.v-pill.bordered {
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border);
}

/* ---- underline (legacy) */
.v-underline {
  height: var(--h-lg);
}
.v-underline.s-sm {
  height: var(--h-md);
}
.v-underline.bordered {
  border-bottom: 1px solid var(--border);
}
.v-underline .list {
  gap: 16px;
  height: 100%;
}
.v-underline .tab {
  padding: 0 2px;
}
.v-underline .ind {
  bottom: -1px;
  height: 2px;
  border-radius: 2px;
  background: var(--foreground);
}
</style>
