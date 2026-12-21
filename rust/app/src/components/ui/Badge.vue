<script setup lang="ts">
import { computed } from "vue";
import Icon from "../Icon.vue";
import type { BadgeVariant } from "./types";

const props = withDefaults(
  defineProps<{
    variant?: BadgeVariant;
    size?: "sm" | "md";
    /** category colour: colour dot + outline chip */
    color?: string;
    dot?: boolean;
    icon?: string;
    /** variant="delta": signed % change → outline badge with ↗ / ↘ (slot overrides the text) */
    delta?: number | null;
    /** variant="delta": a rise is bad (e.g. more distraction) */
    inverse?: boolean;
    /** variant="delta": colour the text by direction (green good / red bad) instead of neutral foreground. */
    tone?: boolean;
  }>(),
  { variant: "secondary", size: "md", dot: false, delta: undefined, inverse: false, tone: false },
);
// shadcn Badge: outline / secondary / default; data colours = tinted bg; category = colour dot + outline chip.
const custom = computed(() => (props.color ? { "--dot": props.color } : undefined));
const dir = computed(() => {
  const d = props.delta;
  if (props.variant !== "delta" || d === undefined || d === null || d === 0) return "flat";
  return d > 0 !== props.inverse ? "up" : "down";
});
const deltaText = computed(() => {
  const d = props.delta;
  if (d === undefined) return "";
  if (d === null) return "—";
  if (d === 0) return "0%";
  const a = Math.abs(d);
  return (d > 0 ? "+" : "−") + (a >= 1000 ? Math.round(a / 100) / 10 + "k" : +a.toFixed(1)) + "%";
});
</script>

<template>
  <span class="ui-badge" :class="[color ? 'v-custom' : `v-${variant}`, `s-${size}`, variant === 'delta' ? `d-${dir}` : '', { toned: tone }]" :style="custom">
    <span v-if="dot || color" class="bdot" />
    <Icon v-if="icon" :name="icon" :size="11" />
    <Icon
      v-else-if="variant === 'delta' && delta"
      :name="delta > 0 ? 'trend' : 'trend-down'"
      :size="size === 'sm' ? 10 : 11"
      :stroke="2"
    />
    <slot>{{ variant === "delta" ? deltaText : "" }}</slot>
  </span>
</template>

<style scoped>
.ui-badge {
  --dot: currentColor;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex: none;
  height: 17px;
  padding: 0 5px;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  line-height: 1;
  white-space: nowrap;
  max-width: 100%;
  overflow: hidden;
  font-variant-numeric: tabular-nums;
  transition: background-color var(--dur-1), color var(--dur-1);
}
.s-sm {
  height: 15px;
  padding: 0 4px;
  gap: 3px;
  font-size: 10px;
}
.bdot {
  width: 6px;
  height: 6px;
  border-radius: 2px;
  background: var(--dot);
  flex: none;
}
.v-default {
  background: var(--btn-primary);
  color: var(--btn-primary-foreground);
}
.v-secondary {
  background: var(--secondary);
  color: var(--secondary-foreground);
}
.v-outline {
  border-color: var(--border);
  color: var(--foreground);
}
.v-primary {
  background: var(--primary-soft);
  color: var(--primary-text);
  --dot: var(--primary);
}
.v-success {
  background: var(--success-soft);
  color: var(--success);
}
.v-warning {
  background: var(--warning-soft);
  color: var(--warning);
}
.v-destructive {
  background: var(--destructive-soft);
  color: var(--destructive);
}
.v-move {
  background: var(--move-soft);
  color: var(--move-text);
  --dot: var(--move);
}
.v-exercise {
  background: var(--exercise-soft);
  color: var(--exercise-text);
  --dot: var(--exercise);
}
.v-stand {
  background: var(--stand-soft);
  color: var(--stand-text);
  --dot: var(--stand);
}
.v-coral {
  background: var(--coral-soft);
  color: var(--coral-text);
  --dot: var(--coral);
}
.v-custom {
  border-color: var(--border);
  color: var(--foreground);
  font-weight: var(--fw-medium);
}
/* Δ badge (shadcn dashboard-01): outline, foreground text, ↗ / ↘ icon carries the direction */
.v-delta {
  height: 18px;
  padding: 0 6px;
  gap: 3px;
  border-radius: var(--radius-sm);
  border-color: var(--border);
  background: transparent;
  color: var(--foreground);
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
}
.v-delta.s-sm {
  height: 16px;
  padding: 0 5px;
  font-size: 10.5px;
}
.v-delta.toned.d-up {
  color: var(--success);
  background: var(--success-soft);
  border-color: transparent;
}
.v-delta.toned.d-down {
  color: var(--destructive);
  background: var(--destructive-soft);
  border-color: transparent;
}
.v-delta:not(.toned).d-up,
.v-delta:not(.toned).d-down {
  color: var(--foreground);
}
</style>
