<script setup lang="ts">
import Icon from "../Icon.vue";
import type { ButtonVariant, Size } from "./types";

const props = withDefaults(
  defineProps<{
    variant?: ButtonVariant;
    size?: Size;
    icon?: string;
    iconRight?: string;
    loading?: boolean;
    disabled?: boolean;
    block?: boolean;
    type?: "button" | "submit";
    title?: string;
  }>(),
  // shadcn: "default" is the primary button. Untyped call sites were neutral before, so the default stays "outline".
  { variant: "outline", size: "md", loading: false, disabled: false, block: false, type: "button" },
);
const emit = defineEmits<{ click: [e: MouseEvent] }>();
const iconSize = { sm: 12, md: 14, lg: 14 } as const;

function onClick(e: MouseEvent) {
  if (props.disabled || props.loading) return;
  emit("click", e);
}
</script>

<template>
  <button
    :type="type"
    class="ui-btn"
    :class="[`v-${variant}`, `s-${size}`, { block, busy: loading }]"
    :disabled="disabled || loading"
    :title="title"
    @click="onClick"
  >
    <span v-if="loading" class="spin" />
    <Icon v-else-if="icon" :name="icon" :size="iconSize[size]" />
    <slot />
    <Icon v-if="iconRight" :name="iconRight" :size="iconSize[size]" />
  </button>
</template>

<style scoped>
/* shadcn Button (09 §1): default = primary fill; outline = border, muted on hover; secondary = muted fill; ghost. */
.ui-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  flex: none;
  height: var(--h-md);
  padding: 0 12px;
  border-radius: var(--radius-md);
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  line-height: 1;
  white-space: nowrap;
  color: var(--foreground);
  border: 1px solid transparent;
  transition: background-color var(--dur-1), color var(--dur-1), border-color var(--dur-1), box-shadow var(--dur-1);
}
.ui-btn:focus-visible {
  outline: none;
  box-shadow: 0 0 0 1px var(--background), 0 0 0 3px var(--ring);
}
.s-sm {
  height: var(--h-sm);
  padding: 0 9px;
  gap: 5px;
  font-size: var(--fs-base);
  border-radius: var(--radius-md);
}
.s-lg {
  height: var(--h-lg);
  padding: 0 14px;
  font-size: var(--fs-md);
}
.block {
  width: 100%;
}
/* default + primary: shadcn near-black primary (zinc-900 / zinc-50 in dark), not the data colour (11) */
.v-default,
.v-primary {
  background: var(--btn-primary);
  color: var(--btn-primary-foreground);
  box-shadow: var(--shadow-xs);
}
.v-default:hover,
.v-primary:hover {
  background: var(--btn-primary-hover);
}
.v-secondary {
  background: var(--secondary);
  color: var(--secondary-foreground);
}
.v-secondary:hover {
  background: color-mix(in oklab, var(--secondary) 88%, var(--foreground));
}
.v-ghost {
  background: transparent;
  color: var(--foreground);
}
.v-ghost:hover {
  background: var(--muted);
}
.v-ghost:active {
  background: var(--hover-strong);
}
.v-outline {
  background: var(--card);
  border-color: var(--border);
  box-shadow: var(--shadow-xs);
}
html.dark .v-outline {
  background: transparent;
  border-color: var(--input);
}
.v-outline:hover {
  background: var(--muted);
}
.v-soft {
  background: var(--primary-soft);
  color: var(--primary-text);
}
.v-soft:hover {
  background: color-mix(in oklab, var(--primary) 20%, transparent);
}
.v-destructive {
  background: var(--destructive);
  color: var(--destructive-foreground);
  box-shadow: var(--shadow-xs);
}
.v-destructive:hover {
  background: color-mix(in oklab, var(--destructive) 88%, black);
}
.v-link {
  height: auto;
  padding: 0;
  background: none;
  border: 0;
  color: var(--primary-text);
  text-underline-offset: 3px;
}
.v-link:hover {
  text-decoration: underline;
}
.ui-btn:disabled {
  opacity: 0.5;
  pointer-events: none;
}
.spin {
  width: 12px;
  height: 12px;
  flex: none;
  border-radius: 50%;
  border: 1.5px solid currentColor;
  border-right-color: transparent;
  animation: ui-spin 600ms linear infinite;
}
@keyframes ui-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
