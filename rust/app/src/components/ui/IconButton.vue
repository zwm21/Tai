<script setup lang="ts">
import Icon from "../Icon.vue";
import type { Size } from "./types";

const props = withDefaults(
  defineProps<{
    icon: string;
    size?: Size;
    variant?: "ghost" | "outline" | "default";
    active?: boolean;
    disabled?: boolean;
    title: string;
    danger?: boolean;
  }>(),
  { size: "md", variant: "ghost", active: false, disabled: false, danger: false },
);
const emit = defineEmits<{ click: [e: MouseEvent] }>();
const iconSize = { sm: 14, md: 15, lg: 16 } as const;
function onClick(e: MouseEvent) {
  if (!props.disabled) emit("click", e);
}
</script>

<template>
  <button
    type="button"
    class="ui-ib"
    :class="[`v-${variant}`, `s-${size}`, { active, danger }]"
    :disabled="disabled"
    :title="title"
    :aria-label="title"
    :aria-pressed="active || undefined"
    @click="onClick"
  >
    <Icon :name="icon" :size="iconSize[size]" />
  </button>
</template>

<style scoped>
/* shadcn icon button: ghost (default) / outline / default (outline on card), 24 / 28 / 32px */
.ui-ib {
  display: inline-grid;
  place-items: center;
  flex: none;
  width: var(--h-md);
  height: var(--h-md);
  border-radius: var(--radius-md);
  color: var(--muted-foreground);
  border: 1px solid transparent;
  transition: background-color var(--dur-1), color var(--dur-1), border-color var(--dur-1);
}
.s-sm {
  width: var(--h-sm);
  height: var(--h-sm);
}
.s-lg {
  width: var(--h-lg);
  height: var(--h-lg);
}
.ui-ib:focus-visible {
  outline: none;
  box-shadow: 0 0 0 1px var(--background), 0 0 0 3px var(--ring);
}
.ui-ib:hover {
  background: var(--muted);
  color: var(--foreground);
}
.ui-ib:active,
.ui-ib.active {
  background: var(--muted);
  color: var(--foreground);
}
.v-outline,
.v-default {
  background: var(--card);
  border-color: var(--border);
  color: var(--foreground);
  box-shadow: var(--shadow-xs);
}
html.dark .v-outline,
html.dark .v-default {
  background: transparent;
  border-color: var(--input);
}
.v-outline:hover,
.v-default:hover,
.v-outline.active,
.v-default.active {
  background: var(--muted);
}
.danger:hover {
  color: var(--destructive);
  background: var(--destructive-soft);
}
.ui-ib:disabled {
  opacity: 0.4;
  pointer-events: none;
}
</style>
