<script setup lang="ts">
// shadcn card tile (09 §1): card surface, 1px border, radius 8 (--tile-radius), tiny shadow light / none dark.
// Title row (13/600 + muted meta), border/tint hover for clickable tiles. `wash` is kept for compatibility and draws a
// flat 2px top line in that colour (no gradients / tinted tiles).
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    title?: string;
    /** small muted text right of the title */
    meta?: string;
    /** padding preset: none 0 · sm 6px 8px · md 10px 12px · lg 14px 16px */
    padding?: "none" | "sm" | "md" | "lg";
    /** legacy colour wash (any CSS colour): now only a quiet 2px top accent line, no gradient */
    wash?: string;
    /** legacy, ignored */
    washStrength?: number;
    /** nested tile (one step lighter in dark) */
    raised?: boolean;
    interactive?: boolean;
    selected?: boolean;
    /** stretch to the grid cell height */
    fill?: boolean;
    /** render as another element (e.g. "button", "li") */
    as?: string;
  }>(),
  { padding: "md", washStrength: 0.16, raised: false, interactive: false, selected: false, fill: false, as: "div" },
);
defineEmits<{ click: [e: MouseEvent] }>();
const style = computed(() => (props.wash ? { boxShadow: `inset 0 2px 0 ${props.wash}` } : undefined));
</script>

<template>
  <component
    :is="as"
    class="ui-tile"
    :class="[`p-${padding}`, { raised, interactive, selected, fill }]"
    :style="style"
    @click="$emit('click', $event)"
  >
    <header v-if="title || $slots.title || $slots.actions" class="th">
      <slot name="title"><span class="tt truncate">{{ title }}</span></slot>
      <span v-if="meta" class="tm truncate">{{ meta }}</span>
      <div v-if="$slots.actions" class="ta"><slot name="actions" /></div>
    </header>
    <slot />
  </component>
</template>

<style scoped>
.ui-tile {
  position: relative;
  min-width: 0;
  background-color: var(--tile);
  border: 1px solid var(--card-border);
  border-radius: var(--tile-radius, 8px);
  box-shadow: var(--shadow-card);
  color: var(--card-foreground);
  text-align: left;
}
.raised {
  background-color: var(--tile-raised);
  border-color: var(--border);
  box-shadow: none;
}
.p-none {
  padding: 0;
}
.p-sm {
  padding: 6px 8px;
}
.p-md {
  padding: 12px 14px;
}
.p-lg {
  padding: 14px 16px;
}
.fill {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.th {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 18px;
  margin-bottom: 6px;
  min-width: 0;
}
.p-none > .th {
  padding: 8px 12px 0;
}
.tt {
  font-size: var(--fs-section);
  font-weight: var(--fw-semibold);
  letter-spacing: -0.005em;
}
.tm {
  font-size: var(--fs-desc);
  color: var(--muted-foreground);
}
.ta {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}
.interactive {
  cursor: pointer;
  transition: background-color var(--dur-1), border-color var(--dur-1);
}
.interactive:hover {
  background-color: color-mix(in oklab, var(--tile) 97%, var(--foreground));
  border-color: color-mix(in oklab, var(--card-border) 70%, var(--muted-foreground));
}
.raised.interactive:hover {
  background-color: color-mix(in oklab, var(--tile-raised) 96%, var(--foreground));
}
.selected {
  border-color: var(--primary);
  box-shadow: 0 0 0 1px var(--primary);
}
</style>
