<script setup lang="ts">
// Settings inset group: optional header label, plain 12px group of GroupedRows (1px hairline), muted footer.
withDefaults(
  defineProps<{
    /** small muted caption above the group (iOS section header) */
    header?: string;
    /** muted text under the group (iOS section footer); slot `footer` for rich content */
    footer?: string;
    /** DOM id for anchor navigation */
    id?: string;
    /** inset the row separators past the icon (default true) */
    insetSeparators?: boolean;
  }>(),
  { insetSeparators: true },
);
</script>

<template>
  <section :id="id" class="ui-glist">
    <header v-if="header || $slots.header" class="gh">
      <slot name="header">{{ header }}</slot>
      <span v-if="$slots['header-right']" class="ghr"><slot name="header-right" /></span>
    </header>
    <div class="gbox" :class="{ inset: insetSeparators }" role="list"><slot /></div>
    <footer v-if="footer || $slots.footer" class="gf"><slot name="footer">{{ footer }}</slot></footer>
  </section>
</template>

<style scoped>
.ui-glist {
  min-width: 0;
  scroll-margin-top: 12px;
}
.gh {
  display: flex;
  align-items: flex-end;
  gap: 8px;
  padding: 0 2px 6px;
  font-size: var(--fs-section);
  font-weight: var(--fw-semibold);
  color: var(--foreground);
  line-height: 1.3;
}
.ghr {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 6px;
}
.gbox {
  background: var(--tile);
  border: 1px solid var(--card-border);
  border-radius: var(--radius-tile);
  box-shadow: var(--shadow-card);
  overflow: hidden;
}
.gbox:not(.inset) {
  --gsep-inset: 12px;
}
.gf {
  padding: 5px 12px 0;
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
  line-height: var(--lh-base);
}
</style>
