<script setup lang="ts">
// Workbench split (06-fitness §5 应用 / 分类成员): main content left, sticky inspector right.
// The right pane sticks to the top of the nearest scroller (offset `stickyTop`) and scrolls on its own when taller.
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    /** right pane width: px number or any CSS length / percentage (default "32%") */
    side?: number | string;
    /** min / max width of the right pane in px */
    sideMin?: number;
    sideMax?: number;
    /** gap between panes in px (default 8 = --grid-gap) */
    gap?: number;
    /** sticky offset of the right pane (e.g. "var(--subheader-h)") */
    stickyTop?: number | string;
    /** "viewport" = right pane is at most the visible height and scrolls itself; "content" = natural height */
    sideHeight?: "viewport" | "content";
    /** put the inspector on the left instead (anchor index layouts) */
    reverse?: boolean;
    /** below this window width the panes stack (inspector below) */
    stackBelow?: number;
    /** hide the side pane entirely */
    collapsed?: boolean;
  }>(),
  { side: "32%", sideMin: 280, sideMax: 560, gap: 8, stickyTop: 0, sideHeight: "viewport", reverse: false, stackBelow: 900, collapsed: false },
);
const px = (v: number | string) => (typeof v === "number" ? v + "px" : v);
const style = computed(() => ({
  "--sp-side": `clamp(${props.sideMin}px, ${px(props.side)}, ${props.sideMax}px)`,
  "--sp-gap": props.gap + "px",
  "--sp-top": px(props.stickyTop),
}));
</script>

<template>
  <div class="ui-split" :class="{ reverse, collapsed, vh: sideHeight === 'viewport' }" :style="style">
    <div class="sp-main"><slot /></div>
    <aside v-if="!collapsed" class="sp-side scroll-thin"><slot name="side" /></aside>
  </div>
</template>

<style scoped>
.ui-split {
  display: grid;
  grid-template-columns: minmax(0, 1fr) var(--sp-side);
  gap: var(--sp-gap);
  align-items: start;
  min-width: 0;
}
.ui-split.reverse {
  grid-template-columns: var(--sp-side) minmax(0, 1fr);
}
.ui-split.collapsed {
  grid-template-columns: minmax(0, 1fr);
}
.reverse .sp-side {
  order: -1;
}
.sp-main {
  min-width: 0;
}
.sp-side {
  position: sticky;
  top: var(--sp-top);
  min-width: 0;
}
.vh .sp-side {
  max-height: calc(100vh - var(--topbar-h) - var(--sp-top) - 8px);
  overflow-y: auto;
  overscroll-behavior: contain;
}
@media (max-width: 900px) {
  .ui-split,
  .ui-split.reverse {
    grid-template-columns: minmax(0, 1fr);
  }
  .sp-side {
    position: static;
    max-height: none !important;
    order: 0 !important;
  }
}
</style>
