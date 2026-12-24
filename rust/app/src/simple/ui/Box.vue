<script setup lang="ts">
// The input box of 1.x. `error`: what is wrong with the text, said in a red bubble below until the next press.
import { ref, watch } from "vue";
import type { IconName } from "../icons";
import Ico from "./Ico.vue";
import Pop from "./Pop.vue";

const props = defineProps<{ placeholder?: string; icon?: IconName; size?: number; max?: number; error?: string; focus?: boolean }>();
const text = defineModel<string>({ required: true });
const emit = defineEmits<{ enter: []; blur: []; dismiss: [] }>();
const focused = ref(false);
const input = ref<HTMLInputElement>();
const box = ref<HTMLElement>();
const tip = ref(false);
const said = ref("");
watch(
  () => props.error,
  (e) => {
    if (e) said.value = e;
    tip.value = !!e;
  },
);
function lost() {
  focused.value = false;
  emit("blur");
}
function got() {
  focused.value = true;
  tip.value = false;
}
defineExpose({ focus: () => input.value?.focus() });
</script>

<template>
  <label ref="box" class="o-box" data-c="InputBox" :class="{ focused }" :style="{ fontSize: size ? `${size}px` : undefined }">
    <Ico v-if="icon" :n="icon" class="ic" />
    <input
      ref="input"
      v-model="text"
      type="text"
      spellcheck="false"
      :placeholder="placeholder"
      :maxlength="max"
      :aria-invalid="!!error || undefined"
      :autofocus="focus"
      @focus="got"
      @blur="lost"
      @keydown.enter="emit('enter')"
    />
    <Pop v-model:open="tip" :at="box" :dx="0.4" :dy="0.5" plain bad>{{ said }}</Pop>
  </label>
</template>

<style scoped>
.o-box {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
  height: 37px;
  border: 2px solid transparent;
  border-radius: 7px;
  background: var(--o-input) padding-box;
  color: var(--o-default);
  transition: background-color 0.18s linear, border-color 0.18s linear;
}
.o-box:hover {
  background-color: var(--o-input-hover);
}
.o-box.focused {
  border-color: var(--o-theme);
  background-color: var(--o-input-focus);
  box-shadow: 2px 3.5px 1px rgb(216 210 210 / 0.1);
}
.ic {
  margin-left: 10px;
  color: var(--o-default);
  transition: color 0.18s linear;
}
.focused .ic {
  color: var(--o-theme);
  transform: scale(0.8);
  transition: color 0.18s linear, transform 0.3s cubic-bezier(0.36, 0, 0.66, -0.56);
}
input {
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0 2px;
  margin: 0 5px;
  border: 0;
  outline: none;
  background: none;
  font: inherit;
  color: inherit;
}
input:placeholder-shown {
  padding-left: 0;
}
input::placeholder {
  color: #a3a3a3;
  opacity: 1;
}
</style>
