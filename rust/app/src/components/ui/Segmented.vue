<script setup lang="ts">
import { ref } from "vue";
import Icon from "../Icon.vue";
import type { SegOption } from "./types";
import { useIndicator } from "./useIndicator";

const props = withDefaults(defineProps<{ options: SegOption<any>[]; size?: "sm" | "md"; block?: boolean }>(), {
  size: "md",
  block: false,
});
const model = defineModel<string | number>();
const emit = defineEmits<{ change: [v: any]; reselect: [v: any] }>();

const track = ref<HTMLElement>();
const { style, ready } = useIndicator(track, () => [model.value, props.options.length]);

function pick(o: SegOption<any>) {
  if (o.disabled) return;
  if (o.value === model.value) {
    emit("reselect", o.value);
    return;
  }
  model.value = o.value;
  emit("change", o.value);
}
function onKey(e: KeyboardEvent) {
  if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
  e.preventDefault();
  const opts = props.options.filter((o) => !o.disabled);
  if (!opts.length) return;
  const i = opts.findIndex((o) => o.value === model.value);
  const n = e.key === "ArrowRight" ? (i + 1) % opts.length : (i - 1 + opts.length) % opts.length;
  pick(opts[n]);
}
</script>

<template>
  <div ref="track" class="ui-seg" :class="[`s-${size}`, { block }]" role="radiogroup" tabindex="0" @keydown="onKey">
    <span class="ind" :class="{ ready }" :style="style" />
    <button
      v-for="o in options"
      :key="String(o.value)"
      type="button"
      tabindex="-1"
      role="radio"
      class="it"
      :class="{ icononly: !o.label }"
      :data-active="o.value === model ? 'true' : undefined"
      :aria-checked="o.value === model"
      :disabled="o.disabled"
      :title="o.title"
      @click="pick(o)"
    >
      <Icon v-if="o.icon" :name="o.icon" :size="size === 'sm' ? 12 : 14" />
      <span v-if="o.label">{{ o.label }}</span>
      <span v-if="o.count != null" class="ct">{{ o.count }}</span>
    </button>
  </div>
</template>

<style scoped>
/* shadcn Tabs list look: muted track, white active pill with a tiny shadow */
.ui-seg {
  position: relative;
  display: inline-flex;
  align-items: center;
  flex: none;
  height: var(--h-md);
  padding: 3px;
  border-radius: var(--radius-md);
  background: var(--muted);
  transition: background-color var(--dur-1);
}
.ui-seg:focus-visible {
  outline: none;
  box-shadow: 0 0 0 2px var(--ring);
}
.s-sm {
  height: var(--h-sm);
  padding: 2px;
}
.block {
  display: flex;
  width: 100%;
}
.block .it {
  flex: 1;
}
.ind {
  position: absolute;
  left: 0;
  top: 3px;
  bottom: 3px;
  z-index: 0;
  border-radius: 4px;
  background: var(--pill-bg);
  box-shadow: var(--shadow-pill);
  pointer-events: none;
}
.s-sm .ind {
  top: 2px;
  bottom: 2px;
}
html.dark .ind {
  background: var(--background);
}
.ind.ready {
  transition: transform var(--dur-3) var(--ease-spring), width var(--dur-3) var(--ease-spring), opacity var(--dur-2);
}
.it {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: calc(var(--h-md) - 6px);
  padding: 0 10px;
  border-radius: 4px;
  font-size: var(--fs-base);
  font-weight: var(--fw-medium);
  line-height: 1;
  white-space: nowrap;
  color: var(--muted-foreground);
  transition: color var(--dur-1);
}
.s-sm .it {
  height: calc(var(--h-sm) - 4px);
  padding: 0 8px;
  font-size: var(--fs-sm);
}
.it.icononly {
  width: calc(var(--h-md) - 6px);
  padding: 0;
}
.s-sm .it.icononly {
  width: calc(var(--h-sm) - 4px);
}
.it:hover,
.it[data-active="true"] {
  color: var(--foreground);
}
.ct {
  color: var(--subtle-foreground);
  font-weight: 400;
  font-variant-numeric: tabular-nums;
}
.it:disabled {
  opacity: 0.4;
  pointer-events: none;
}
</style>
