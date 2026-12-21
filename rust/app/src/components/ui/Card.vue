<script setup lang="ts">
// shadcn Card (12-dense-varied §3): white card, 1px zinc border, radius 8, shadow-sm (none in dark), dense.
//   CardHeader  = title (13/600) over description (11 muted) + optional right action (`#action` / `#header-right`)
//   CardContent = default slot
//   CardFooter  = `#footer` slot, OR the shadcn pattern via props: `trend` ("比昨天多 2h 31m") with a ↗ / ↘ icon
//                 (`trendDir`) on line 1 and `note` (muted) on line 2. No divider line (shadcn footers have none).
// Padding: md = 12px 14px (--card-p), sm = 10px 12px, none = 0 (header / footer keep padding). Footer = one line each.
// `fill`: the card takes its parent's height and the content flexes (bento tiles).
import { computed, useSlots } from "vue";
import Icon from "../Icon.vue";
import Skeleton from "./Skeleton.vue";

const props = withDefaults(
  defineProps<{
    title?: string;
    description?: string;
    /** none 0 · sm 10px 12px · md 12px 14px (default) */
    padding?: "none" | "sm" | "md";
    /** "card" / "tile" = bordered surface; "ghost" = no surface */
    surface?: "card" | "tile" | "ghost";
    interactive?: boolean;
    fill?: boolean;
    bodyClass?: string;
    loading?: boolean;
    /** description inline after the title (legacy one-line header) instead of below it */
    inline?: boolean;
    /** Footer line 1 (foreground, medium), e.g. "比昨天多 2h 31m". */
    trend?: string;
    /** Icon after the trend text: up ↗ / down ↘ / none. Default up when `trend` is set. */
    trendDir?: "up" | "down" | "none";
    /** Footer line 2 (muted), e.g. "近 4 周日均 9h 4m". */
    note?: string;
    /** Header bottom border (shadcn "Bar Chart – Interactive" header with KPI toggles). */
    headerBorder?: boolean;
    /** Center the footer text (shadcn pie / radial cards). */
    footerCenter?: boolean;
  }>(),
  {
    padding: "md",
    surface: "card",
    interactive: false,
    fill: false,
    loading: false,
    inline: false,
    trendDir: "up",
    headerBorder: false,
    footerCenter: false,
  },
);
defineEmits<{ click: [e: MouseEvent] }>();
const slots = useSlots();
const hasAction = computed(() => !!(slots["header-right"] || slots.action));
const hasHeader = computed(() => !!(props.title || props.description || slots["header-left"] || slots.title || hasAction.value));
const hasFooter = computed(() => !!(slots.footer || props.trend || props.note));
</script>

<template>
  <section class="ui-card" :class="[`p-${padding}`, `sf-${surface}`, { interactive, fill }]" @click="$emit('click', $event)">
    <header v-if="hasHeader" class="hd" :class="{ inline, bordered: headerBorder }">
      <div class="ht">
        <slot name="header-left">
          <h3 v-if="title || $slots.title" class="t"><slot name="title">{{ title }}</slot></h3>
          <p v-if="description || $slots.description" class="d" :title="description"><slot name="description">{{ description }}</slot></p>
        </slot>
      </div>
      <div v-if="hasAction" class="hr">
        <slot name="action" />
        <slot name="header-right" />
      </div>
    </header>
    <div class="bd" :class="bodyClass">
      <div v-if="loading" class="ld"><Skeleton :count="3" /></div>
      <slot v-else />
    </div>
    <footer v-if="hasFooter" class="ft" :class="{ center: footerCenter }">
      <slot name="footer">
        <div v-if="trend" class="tr">
          <span class="truncate">{{ trend }}</span>
          <Icon v-if="trendDir !== 'none'" :name="trendDir === 'down' ? 'trend-down' : 'trend'" :size="12" :stroke="2" class="ti" />
        </div>
        <div v-if="note" class="nt truncate">{{ note }}</div>
      </slot>
    </footer>
  </section>
</template>

<style scoped>
.ui-card {
  min-width: 0;
  background: var(--card);
  color: var(--card-foreground);
  border: 1px solid var(--card-border);
  border-radius: var(--card-radius, 8px);
  box-shadow: var(--shadow-card);
}
.sf-tile {
  background: var(--tile);
}
.sf-ghost {
  background: transparent;
  border-color: transparent;
  box-shadow: none;
}
.p-md {
  padding: var(--card-p);
}
.p-sm {
  padding: 10px 12px;
}
.fill {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.fill > .bd {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.hd {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
  margin-bottom: 8px;
  flex: none;
}
.hd.bordered {
  margin: -12px -14px 8px;
  padding: 10px 14px 8px;
  border-bottom: 1px solid var(--border);
}
.p-sm > .hd {
  margin-bottom: 6px;
}
.p-sm > .hd.bordered {
  margin: -10px -12px 6px;
  padding: 8px 12px 6px;
}
.p-none > .hd {
  padding: 12px 14px 0;
}
.p-none > .hd.bordered {
  margin: 0 0 0;
  padding: 10px 14px 8px;
}
.ht {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  flex: 1;
}
.hd.inline .ht {
  flex-direction: row;
  align-items: baseline;
  gap: 6px;
}
.t {
  font-size: var(--fs-section);
  font-weight: var(--fw-semibold);
  line-height: 18px;
  letter-spacing: -0.005em;
  color: var(--card-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}
.d {
  font-size: var(--fs-desc);
  line-height: 14px;
  color: var(--muted-foreground);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}
.hr {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
  min-height: 18px;
}
.p-none > .bd > .ld {
  padding: 8px 14px 12px;
}
.ft {
  flex: none;
  margin-top: 8px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  min-width: 0;
  font-size: var(--fs-sm);
  line-height: 14px;
  color: var(--muted-foreground);
}
.ft.center {
  align-items: center;
  text-align: center;
}
.p-none > .ft {
  margin-top: 0;
  padding: 8px 14px 10px;
}
.tr {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  max-width: 100%;
  font-weight: var(--fw-medium);
  color: var(--foreground);
}
.ti {
  flex: none;
}
.nt {
  max-width: 100%;
  color: var(--muted-foreground);
}
.interactive {
  cursor: pointer;
  transition: background-color var(--dur-1), border-color var(--dur-1);
}
.interactive:hover {
  background: color-mix(in oklab, var(--card) 97%, var(--foreground));
  border-color: color-mix(in oklab, var(--card-border) 70%, var(--muted-foreground));
}
</style>
