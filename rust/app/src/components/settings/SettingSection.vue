<script setup lang="ts">
// Settings group = shadcn Card (12-dense-varied §3 density): CardHeader (13px/600 title with a colour square in the
// section accent + 11px muted description, optional right action), optional CardContent chart block, the grouped rows
// (hairline separated), and a one-line CardFooter (muted note, or a `#footer` slot holding a CardTrend).
// `accent` (a palette var, e.g. var(--chart-3)) colours the title square and every row icon tile in the section, so
// each card carries colour and re-themes live on palette rolls. Flat: 1px border, card radius, no glow / gradients.
// Search plumbing: rows (SettingRow) report matches into this section; the section hides when nothing matches.
import { provide } from "vue";
import { ACCENT_KEY, provideSection } from "./context";

const props = defineProps<{ id: string; title: string; description?: string; footer?: string; accent?: string }>();
const { visible } = provideSection(() => props.id, () => `${props.title} ${props.description ?? ""}`);
provide(ACCENT_KEY, () => props.accent);
</script>

<template>
  <section v-show="visible" :id="`s-${id}`" class="gs" :data-section="id">
    <header class="gh">
      <div class="ght">
        <h2 class="t"><i v-if="accent" class="sq" :style="{ background: accent }" />{{ title }}</h2>
        <p v-if="description" class="d">{{ description }}</p>
      </div>
      <div v-if="$slots.action" class="ga"><slot name="action" /></div>
    </header>
    <div v-if="$slots.chart" class="gc"><slot name="chart" /></div>
    <div class="gbox" role="list"><slot /></div>
    <footer v-if="footer || $slots.footer" class="gf"><slot name="footer">{{ footer }}</slot></footer>
  </section>
</template>

<style scoped>
.gs {
  min-width: 0;
  scroll-margin-top: calc(var(--subheader-h) + 8px);
  border: 1px solid var(--card-border, var(--border));
  border-radius: var(--card-radius);
  background: var(--card);
  color: var(--card-foreground, var(--foreground));
  overflow: hidden;
}
.gh {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 12px 14px 8px;
}
.ght {
  flex: 1;
  min-width: 0;
}
.t {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 18px;
  letter-spacing: -0.005em;
  color: var(--card-foreground, var(--foreground));
}
.sq {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  transition: background-color 200ms;
}
.d {
  margin: 1px 0 0;
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
.ga {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}
.gc {
  padding: 0 14px 10px;
  min-width: 0;
}
.gbox {
  border-top: 1px solid var(--border);
}
/* no separator under the last row */
.gbox :deep(.gr:last-child::after) {
  display: none;
}
.gf {
  padding: 8px 14px 9px;
  border-top: 1px solid var(--border);
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
</style>
