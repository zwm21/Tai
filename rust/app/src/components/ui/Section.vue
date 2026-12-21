<script setup lang="ts">
// Archetype-aware section header + body (06-fitness §5 "Section headers differ per archetype").
//  fitness  : section title 13/600, no border (name kept for API compatibility; no Fitness logic)
//  toolbar  : compact 24px row, title 12/600 + controls in `actions`, hairline below (应用 workbench)
//  anchor   : id'd heading for story/profile pages, small muted eyebrow + 14/600 title, scroll-margin (应用详情)
//  numbered : "01" mono counter + title + optional description, report style (网站详情)
//  plain    : title only, 12/600
import { computed } from "vue";
import type { SectionVariant } from "./types";

const props = withDefaults(
  defineProps<{
    title?: string;
    variant?: SectionVariant;
    /** fitness: muted inline note after the title; numbered/anchor: description line */
    description?: string;
    /** anchor: small eyebrow text above the title (e.g. "这个月") */
    eyebrow?: string;
    /** numbered: section number (1 → "01") */
    index?: number;
    /** DOM id (anchor targets); `scroll-margin-top` honours --subheader-h */
    id?: string;
    icon?: string;
    /** space between header and body in px */
    gap?: number;
    /** wrap the body in a plain tile (12px, hairline) */
    tile?: boolean;
  }>(),
  { variant: "fitness", gap: undefined, tile: false },
);
const num = computed(() => (props.index !== undefined ? String(props.index).padStart(2, "0") : ""));
const gapPx = computed(() => props.gap ?? ({ fitness: 6, toolbar: 0, anchor: 8, numbered: 10, plain: 6 } as const)[props.variant]);
</script>

<template>
  <section :id="id" class="ui-sec" :class="`v-${variant}`" :style="{ '--sec-gap': gapPx + 'px' }">
    <header v-if="title || $slots.title || $slots.actions" class="sh">
      <span v-if="variant === 'numbered' && num" class="no">{{ num }}</span>
      <div class="tt">
        <span v-if="variant === 'anchor' && eyebrow" class="eb">{{ eyebrow }}</span>
        <div class="tl">
          <slot name="title">
            <h2 class="t">{{ title }}</h2>
          </slot>
          <span v-if="description && (variant === 'fitness' || variant === 'toolbar' || variant === 'plain')" class="d truncate">{{
            description
          }}</span>
        </div>
        <p v-if="description && (variant === 'numbered' || variant === 'anchor')" class="dl">{{ description }}</p>
      </div>
      <div v-if="$slots.actions" class="ac"><slot name="actions" /></div>
    </header>
    <div class="sb" :class="{ tile }"><slot /></div>
  </section>
</template>

<style scoped>
.ui-sec {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--sec-gap);
  scroll-margin-top: calc(var(--subheader-h) + 8px);
}
.sh {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.tt {
  display: flex;
  flex-direction: column;
  min-width: 0;
  flex: 1;
}
.tl {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}
.t {
  white-space: nowrap;
  color: var(--foreground);
}
.d {
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
  min-width: 0;
}
.ac {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-left: auto;
  flex: none;
}
.sb {
  min-width: 0;
}
.sb.tile {
  background: var(--tile);
  border: 1px solid var(--card-border);
  border-radius: var(--tile-radius, 8px);
  box-shadow: var(--shadow-card);
  padding: var(--tile-p);
}

/* fitness (Apple big title) */
.v-fitness .t {
  font-size: var(--fs-section);
  font-weight: var(--fw-semibold);
  line-height: 20px;
}
/* toolbar */
.v-toolbar .sh {
  height: 30px;
  padding: 0 2px;
  border-bottom: 1px solid var(--border-soft);
}
.v-toolbar .t {
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
}
/* anchor */
.v-anchor .eb {
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  color: var(--muted-foreground);
  line-height: 14px;
}
.v-anchor .t {
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
  line-height: 20px;
}
.v-anchor .dl,
.v-numbered .dl {
  margin-top: 2px;
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
  line-height: var(--lh-base);
}
/* numbered */
.v-numbered .sh {
  align-items: flex-start;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border);
}
.v-numbered .no {
  font-family: var(--font-mono);
  font-size: var(--fs-md);
  font-weight: var(--fw-medium);
  color: var(--subtle-foreground);
  line-height: 20px;
  flex: none;
  min-width: 22px;
}
.v-numbered .t {
  font-size: var(--fs-lg);
  font-weight: var(--fw-semibold);
  line-height: 20px;
}
/* plain */
.v-plain .t {
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
  line-height: 20px;
}
</style>
