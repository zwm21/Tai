<script setup lang="ts">
/**
 * ChartCallout: the selection tooltip card + vertical rule (09 §3 shadcn tooltip: border, radius 6, shadow; label first,
 * then the value (with a colour square when `content.color` is set), then rows of colour square · name · value).
 * Rows / the value that stand for a specific app or site carry `icon` (IconRef, lib/charts): a 12px <AppIcon> (round
 * for `kind: "site"`, letter avatar when the file is missing) replaces the colour square.
 * Absolutely positioned inside a `position: relative` chart container. Used by Chart.vue (`callout` prop) and the
 * HTML/SVG charts.
 *
 * Props:
 *   x: number            px from the container's left edge (rule position)
 *   top / bottom: number rule extent in px from the container top (plot top / baseline)
 *   content: CalloutContent | null   { value, label?, rows?: { color, name, value, icon?, kind? }[], color?, icon?,
 *                                    iconKind? } — null hides the callout
 *   width: number        container width (bubble is clamped inside it)
 *   rule?: boolean       draw the vertical rule (default true)
 */
import { computed, ref, watch, nextTick } from "vue";
import AppIcon from "../AppIcon.vue";
import { iconRefFile, iconRefKind, iconRadius, type CalloutContent, type IconRef } from "../../lib/charts";

const props = withDefaults(
  defineProps<{ x: number; top: number; bottom: number; content: CalloutContent | null; width: number; rule?: boolean }>(),
  { rule: true },
);
const bubble = ref<HTMLDivElement>();
const bw = ref(80);
watch(
  () => [props.content?.value, props.content?.label, props.content?.rows?.length],
  () => nextTick(() => (bw.value = bubble.value?.offsetWidth ?? 80)),
  { immediate: true },
);
const left = computed(() => Math.max(0, Math.min(props.width - bw.value, props.x - bw.value / 2)));
const rows = computed(() => (props.content?.rows ?? []).slice(0, 8));
const icName = (ic: IconRef, name: string) => (typeof ic === "object" && ic.name) || name;
const icRad = (ic: IconRef, kind?: "app" | "site") => iconRadius(12, iconRefKind(ic, kind));
</script>

<template>
  <div v-if="content" class="cc" aria-live="polite">
    <span v-if="rule" class="cc-rule" :style="{ left: x + 'px', top: top + 'px', height: Math.max(0, bottom - top) + 'px' }" />
    <div ref="bubble" class="cc-bubble" :style="{ left: left + 'px' }">
      <div v-if="content.label" class="cc-label">{{ content.label }}</div>
      <div class="cc-value">
        <AppIcon
          v-if="content.icon !== undefined"
          :file="iconRefFile(content.icon) || undefined"
          :name="icName(content.icon, content.label ?? content.value)"
          :size="12"
          :radius="icRad(content.icon, content.iconKind)"
        />
        <i v-else-if="content.color" :style="{ background: content.color }" />{{ content.value }}
      </div>
      <div v-for="r in rows" :key="r.name" class="cc-row">
        <AppIcon
          v-if="r.icon !== undefined"
          :file="iconRefFile(r.icon) || undefined"
          :name="icName(r.icon, r.name)"
          :size="12"
          :radius="icRad(r.icon, r.kind)"
        />
        <i v-else :style="{ background: r.color }" /><span class="cc-name">{{ r.name }}</span><b>{{ r.value }}</b>
      </div>
    </div>
  </div>
</template>

<style scoped>
.cc {
  position: absolute;
  inset: 0;
  pointer-events: none;
  z-index: 3;
}
.cc-rule {
  position: absolute;
  width: 1px;
  margin-left: -0.5px;
  background: var(--chart-rule, color-mix(in oklab, var(--foreground) 25%, transparent));
}
.cc-bubble {
  position: absolute;
  top: 0;
  min-width: 88px;
  max-width: 230px;
  padding: 4px 8px 5px;
  border-radius: 6px;
  background: var(--popover, var(--card));
  border: 1px solid var(--border);
  box-shadow: var(--shadow-pop);
  white-space: nowrap;
  transition: left 90ms var(--ease-out, ease-out);
  animation: cc-in 150ms var(--ease-out, ease-out) both;
}
html.dark .cc-bubble {
  box-shadow: var(--shadow-pop);
}
.cc-label {
  font-size: 11px;
  line-height: 14px;
  font-weight: 500;
  color: var(--popover-foreground, var(--foreground));
}
.cc-value {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 1px;
  font-size: 12px;
  line-height: 16px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--foreground);
  font-variant-numeric: tabular-nums;
}
.cc-value i,
.cc-row i {
  width: 8px;
  height: 8px;
  border-radius: 2px;
  flex: none;
}
.cc-row {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
.cc-name {
  flex: 1;
  min-width: 0;
  max-width: 130px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cc-row b {
  font-weight: 500;
  color: var(--foreground);
  margin-left: 12px;
  font-variant-numeric: tabular-nums;
}
@keyframes cc-in {
  from {
    opacity: 0;
  }
}
@media (prefers-reduced-motion: reduce) {
  .cc-bubble {
    animation: none;
    transition: none;
  }
}
</style>
