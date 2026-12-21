<script setup lang="ts">
// shadcn Card anatomy (12-dense-varied §3): plain card (1px zinc border, radius 8, no glow), header = CardTitle 13/600 +
// muted CardDescription with an optional action on the right, content, and the shadcn chart footer: a medium line with
// a trend arrow ("比上期多 12% ↗") over a muted line. Shared by the 应用 workbench and the 应用详情 page.
import Icon from "../Icon.vue";

withDefaults(
  defineProps<{
    title?: string;
    description?: string;
    /** footer first line (medium, foreground) */
    footer?: string;
    /** footer second line (muted) */
    footerSub?: string;
    /** arrow after the footer line */
    trend?: "up" | "down" | null;
    /** 10px padding instead of 12px (inspector / rails) */
    dense?: boolean;
    /** fill the parent height; the content area flexes */
    fill?: boolean;
    /** no content padding (tables) */
    flush?: boolean;
  }>(),
  { trend: null, dense: false, fill: false, flush: false },
);
</script>

<template>
  <section class="shc" :class="{ dense, fill, flush }">
    <header v-if="title || $slots.title || $slots.action || $slots.description" class="shc-h">
      <div class="shc-ht">
        <h3 class="shc-t"><slot name="title">{{ title }}</slot></h3>
        <p v-if="description || $slots.description" class="shc-d" :title="description">
          <slot name="description">{{ description }}</slot>
        </p>
      </div>
      <div v-if="$slots.action" class="shc-a"><slot name="action" /></div>
    </header>
    <div class="shc-c"><slot /></div>
    <footer v-if="footer || footerSub || $slots.footer" class="shc-f">
      <slot name="footer">
        <!-- 12 §3: footers are a single line (medium text + arrow, then the muted part) -->
        <div class="shc-f1" :title="[footer, footerSub].filter(Boolean).join(' · ')">
          <span v-if="footer" class="shc-f1t">{{ footer }}</span>
          <Icon v-if="trend && footer" :name="trend === 'up' ? 'trend' : 'trend-down'" :size="12" :class="trend === 'up' ? 'up' : 'dn'" />
          <span v-if="footerSub" class="shc-f2">{{ footerSub }}</span>
        </div>
      </slot>
    </footer>
  </section>
</template>

<style scoped>
.shc {
  --shc-p: 12px;
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding: var(--shc-p);
  background: var(--card);
  color: var(--card-foreground, var(--foreground));
  border: 1px solid var(--card-border, var(--border));
  border-radius: 8px;
  box-shadow: var(--shadow-card);
}
.shc.dense {
  --shc-p: 10px;
}
.shc.fill {
  height: 100%;
  min-height: 0;
}
.shc.fill > .shc-c {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.shc.flush {
  padding: 0;
}
.shc.flush > .shc-h {
  padding: var(--shc-p) var(--shc-p) 0;
}
.shc.flush > .shc-f {
  padding: 0 var(--shc-p) var(--shc-p);
}
.shc-h {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
  margin-bottom: 8px;
}
.dense > .shc-h {
  margin-bottom: 6px;
}
.shc-ht {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.shc-t {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 18px;
  letter-spacing: -0.005em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.dense .shc-t {
  font-size: 12.5px;
  line-height: 17px;
}
.shc-d {
  margin: 0;
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.dense .shc-d {
  font-size: 11px;
}
.shc-a {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  margin-left: auto;
}
.shc-c {
  min-width: 0;
}
.shc-f {
  display: flex;
  flex-direction: column;
  gap: 0;
  margin-top: 8px;
  min-width: 0;
}
.dense > .shc-f {
  margin-top: 6px;
}
.shc-f1 {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  font-size: 12px;
  font-weight: 500;
  line-height: 16px;
  color: var(--foreground);
}
.shc-f1t {
  flex: none;
  max-width: 70%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.shc-f1 .up {
  color: var(--positive);
}
.shc-f1 .dn {
  color: var(--negative);
}
/* no "…": the muted part wraps under the medium line when the card is narrow */
.shc-f1 {
  flex-wrap: wrap;
  row-gap: 0;
  white-space: nowrap;
  overflow: hidden;
}
.shc-f2 {
  white-space: normal;
}
.shc-f2 {
  font-weight: 400;
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
.dense .shc-f1 {
  font-size: 11.5px;
}
.dense .shc-f2 {
  font-size: 11px;
}
</style>
