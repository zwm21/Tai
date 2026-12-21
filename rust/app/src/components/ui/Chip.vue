<script setup lang="ts">
// Quiet stat chip (08-morandi): a small neutral square badge (arrow or icon), then label and value.
//   variant "trend"  : ▫↗ 屏幕时间 / 6h39m  (two lines, ~32px)
//   variant "inline" : one-line rectangle for page headers: ↗ 屏幕时间 6h39m 12%
// Values are foreground, Δ/arrows neutral grey. `tone` only tints an explicit `icon` (apps sage / web mist);
// other tones fall back to muted (kept for API compatibility).
import { computed } from "vue";
import Icon from "../Icon.vue";
import type { ChipTone } from "./types";

const props = withDefaults(
  defineProps<{
    label: string;
    value?: string | number;
    unit?: string;
    /** arrow direction; "auto" derives it from `delta` */
    direction?: "up" | "down" | "flat" | "auto";
    /** percentage shown after the value (sign is drawn by the arrow) */
    delta?: number | null;
    tone?: ChipTone;
    /** replace the arrow with any Icon name */
    icon?: string;
    variant?: "trend" | "inline";
    size?: "sm" | "md";
    interactive?: boolean;
    active?: boolean;
    title?: string;
  }>(),
  { direction: "auto", delta: undefined, tone: "move", variant: "trend", size: "md", interactive: false, active: false },
);
defineEmits<{ click: [e: MouseEvent] }>();
const dir = computed(() => {
  if (props.direction !== "auto") return props.direction;
  const d = props.delta;
  return d === undefined || d === null || d === 0 ? "flat" : d > 0 ? "up" : "down";
});
const glyph = computed(() => props.icon ?? (dir.value === "up" ? "arrow-up" : dir.value === "down" ? "arrow-down" : "minus"));
const toneVar = computed(() => {
  const t = props.tone;
  const c = props.icon && (t === "move" || t === "stand") ? `var(--${t}-text)` : "var(--muted-foreground)";
  return { c, t: "var(--foreground)" };
});
const style = computed(() => ({ "--chip-c": toneVar.value.c, "--chip-t": toneVar.value.t }));
const deltaText = computed(() => (props.delta === undefined || props.delta === null ? "" : `${Math.abs(props.delta)}%`));
</script>

<template>
  <component
    :is="interactive ? 'button' : 'span'"
    :type="interactive ? 'button' : undefined"
    class="ui-chip"
    :class="[`v-${variant}`, `s-${size}`, `d-${dir}`, { interactive, active }]"
    :style="style"
    :title="title"
    @click="$emit('click', $event)"
  >
    <span class="bub"><Icon :name="glyph" :size="variant === 'inline' || size === 'sm' ? 10 : 12" :stroke="2.5" /></span>
    <template v-if="variant === 'trend'">
      <span class="txt">
        <span class="lb truncate">{{ label }}</span>
        <span class="vl tnum">
          <template v-if="value !== undefined">{{ value }}<small v-if="unit">{{ unit }}</small></template>
          <span v-if="deltaText" class="dt">{{ deltaText }}</span>
        </span>
      </span>
    </template>
    <template v-else>
      <span class="lb truncate">{{ label }}</span>
      <span v-if="value !== undefined" class="vl tnum">{{ value }}<small v-if="unit">{{ unit }}</small></span>
      <span v-if="deltaText" class="dt tnum">{{ deltaText }}</span>
    </template>
  </component>
</template>

<style scoped>
.ui-chip {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  max-width: 100%;
  text-align: left;
  color: var(--foreground);
  font: inherit;
}
.bub {
  display: inline-grid;
  place-items: center;
  flex: none;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  color: var(--chip-c);
  background: var(--muted);
}
.d-flat .bub {
  color: var(--muted-foreground);
  background: var(--muted);
}
.s-sm .bub {
  width: 18px;
  height: 18px;
  border-radius: 5px;
}
.txt {
  display: flex;
  flex-direction: column;
  min-width: 0;
  line-height: 1.15;
}
.v-trend .lb {
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
}
.v-trend .vl {
  font-family: var(--font-display);
  font-size: var(--fs-lg);
  font-weight: var(--fw-num);
  color: var(--foreground);
  white-space: nowrap;
}
.s-sm.v-trend .vl {
  font-size: var(--fs-md);
}
.vl small {
  font-size: 0.6em;
  font-weight: var(--fw-medium);
  color: var(--muted-foreground);
  margin-left: 1px;
}
.dt {
  margin-left: 6px;
  font-family: var(--font);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  color: var(--muted-foreground);
}
/* inline: small plain rectangle with a hairline */
.v-inline {
  gap: 5px;
  height: var(--h-md);
  padding: 0 8px 0 3px;
  border-radius: var(--radius-md);
  background: var(--card);
  border: 1px solid var(--card-border);
  font-size: var(--fs-sm);
}
.v-inline .bub {
  width: 18px;
  height: 18px;
  border-radius: 4px;
  background: transparent;
}
.v-inline.s-sm {
  height: var(--h-sm);
  padding-left: 2px;
}
.v-inline.s-sm .bub {
  width: 16px;
  height: 16px;
}
.v-inline .lb {
  color: var(--muted-foreground);
}
.v-inline .vl {
  font-weight: var(--fw-semibold);
  color: var(--foreground);
  white-space: nowrap;
}
.v-inline .dt {
  margin-left: 0;
}
.interactive {
  cursor: pointer;
  border-radius: var(--radius-md);
  transition: background var(--dur-1);
}
.v-trend.interactive {
  padding: 3px 6px 3px 3px;
  margin: -3px -6px -3px -3px;
}
.interactive:hover {
  background: var(--hover);
}
.v-inline.interactive:hover {
  background: color-mix(in oklab, var(--card) 96%, var(--foreground));
}
.active.v-inline {
  border-color: color-mix(in oklab, var(--primary) 55%, var(--card-border));
}
.active.v-trend {
  background: var(--hover-strong);
}
</style>
