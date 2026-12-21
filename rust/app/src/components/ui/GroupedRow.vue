<script setup lang="ts">
// One row of a GroupedList: [quiet muted-square icon] label / sublabel ........ value · control · chevron
// (08-morandi: icons are muted stroke glyphs on a neutral square; `iconColor` only tints the glyph, softly.)
import Icon from "../Icon.vue";

withDefaults(
  defineProps<{
    label: string;
    /** second line under the label (muted, 11px) */
    sublabel?: string;
    /** Icon name drawn inside a neutral rounded square */
    icon?: string;
    /** glyph tint (any CSS colour / token); mixed toward muted so it stays quiet. Default muted-foreground */
    iconColor?: string;
    /** muted value text on the right (before the control slot) */
    value?: string;
    /** show a ›, make the row clickable */
    chevron?: boolean;
    /** clickable without chevron (e.g. a row that toggles its switch) */
    interactive?: boolean;
    destructive?: boolean;
    disabled?: boolean;
    /** taller row for two-line content (auto height, min 36) */
    multiline?: boolean;
  }>(),
  { chevron: false, interactive: false, destructive: false, disabled: false, multiline: false },
);
defineEmits<{ click: [e: MouseEvent] }>();
</script>

<template>
  <div
    class="ui-grow"
    role="listitem"
    :class="{ clickable: chevron || interactive, destructive, disabled, multiline, hasicon: !!(icon || $slots.icon) }"
    :tabindex="chevron || interactive ? 0 : undefined"
    @click="!disabled && $emit('click', $event)"
    @keydown.enter="!disabled && $emit('click', $event as any)"
  >
    <span
      v-if="icon || $slots.icon"
      class="gi"
      :style="iconColor ? { color: `color-mix(in oklab, ${iconColor} 70%, var(--muted-foreground))` } : undefined"
    >
      <slot name="icon"><Icon :name="icon!" :size="13" :stroke="2" /></slot>
    </span>
    <div class="gtx">
      <div class="gl truncate"><slot name="label">{{ label }}</slot></div>
      <div v-if="sublabel || $slots.sublabel" class="gs"><slot name="sublabel">{{ sublabel }}</slot></div>
    </div>
    <span v-if="value" class="gv truncate tnum">{{ value }}</span>
    <div v-if="$slots.default" class="gc" @click.stop><slot /></div>
    <Icon v-if="chevron" name="right" :size="13" :stroke="2" class="gch" />
  </div>
</template>

<style scoped>
.ui-grow {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: var(--group-row-h);
  padding: 0 12px;
  min-width: 0;
  color: var(--foreground);
}
.multiline {
  padding-top: 6px;
  padding-bottom: 6px;
}
/* separator: inset past the icon, drawn on every row but the first */
.ui-grow + .ui-grow::before {
  content: "";
  position: absolute;
  top: 0;
  right: 0;
  left: 12px;
  height: 1px;
  background: var(--separator);
  transform: scaleY(0.6);
  transform-origin: top;
}
.ui-grow.hasicon + .ui-grow::before,
.ui-grow + .ui-grow.hasicon::before {
  left: var(--gsep-inset, 44px); /* GroupedList sets 12px when insetSeparators=false */
}
.gi {
  display: inline-grid;
  place-items: center;
  flex: none;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  background: var(--muted);
  color: var(--muted-foreground);
}
.gtx {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
}
.gl {
  font-size: var(--fs-md);
  line-height: 1.3;
}
.gs {
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
  line-height: 1.35;
  margin-top: 1px;
}
.gv {
  flex: 0 1 auto;
  max-width: 45%;
  font-size: var(--fs-md);
  color: var(--muted-foreground);
}
.gc {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}
.gch {
  flex: none;
  color: var(--subtle-foreground);
  margin-right: -2px;
}
.clickable {
  cursor: pointer;
  transition: background var(--dur-1);
}
.clickable:hover {
  background: var(--hover);
}
.clickable:active {
  background: var(--hover-strong);
}
.clickable:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: -2px;
  border-radius: 0;
}
.destructive .gl {
  color: var(--destructive);
}
.disabled {
  opacity: 0.45;
  pointer-events: none;
}
</style>
