<script setup lang="ts">
const props = withDefaults(defineProps<{ size?: "sm" | "md"; disabled?: boolean }>(), { size: "md", disabled: false });
const model = defineModel<boolean>({ default: false });
const emit = defineEmits<{ change: [v: boolean] }>();
function toggle() {
  if (props.disabled) return;
  model.value = !model.value;
  emit("change", model.value);
}
</script>

<template>
  <label class="ui-switch" :class="[`s-${size}`, { on: model, disabled }]" @click.prevent="toggle">
    <button
      type="button"
      role="switch"
      class="track"
      :aria-checked="!!model"
      :disabled="disabled"
      @keydown.space.prevent="toggle"
      @keydown.enter.prevent="toggle"
      @click.stop.prevent="toggle"
    >
      <span class="thumb" />
    </button>
    <span v-if="$slots.default" class="lb"><slot /></span>
  </label>
</template>

<style scoped>
.ui-switch {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: var(--fs-base);
  cursor: pointer;
  min-width: 0;
}
.track {
  position: relative;
  flex: none;
  width: 28px;
  height: 16px;
  border-radius: var(--radius-full);
  background: var(--input-strong);
  transition: background var(--dur-3) var(--ease-out);
}
.track:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 1px;
  border-radius: var(--radius-full);
}
.thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--card);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  transition: transform var(--dur-3) var(--ease-spring);
}
.on .track {
  background: var(--switch-on);
}
.on .thumb {
  transform: translateX(12px);
}
.s-sm .track {
  width: 24px;
  height: 14px;
}
.s-sm .thumb {
  width: 10px;
  height: 10px;
}
.s-sm.on .thumb {
  transform: translateX(10px);
}
.disabled {
  opacity: 0.5;
  pointer-events: none;
}
.lb {
  min-width: 0;
}
</style>
