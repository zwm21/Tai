<script setup lang="ts" generic="V extends string | number">
// The drop-down of 1.x (Select).
import { computed, ref } from "vue";
import Ico from "./Ico.vue";
import Img from "./Img.vue";
import Option from "./Option.vue";
import Pop from "./Pop.vue";
import Scroll from "./Scroll.vue";

export interface PickOption<T> { value: T; label: string; icon?: string | null }
const props = withDefaults(defineProps<{ options: PickOption<V>[]; pad?: string; height?: number; tone?: "default"; label?: string }>(), { pad: "10px 18px" });
const value = defineModel<V>({ required: true });
const emit = defineEmits<{ pick: [V] }>();
const open = ref(false);
const box = ref<HTMLElement>();
const cur = computed(() => props.options.find((o) => o.value === value.value));
function pick(v: V) {
  open.value = false;
  if (v === value.value) return;
  value.value = v;
  emit("pick", v);
}
function step(e: KeyboardEvent) {
  const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
  if (!d) return;
  e.preventDefault();
  const i = props.options.findIndex((o) => o.value === value.value) + d;
  const to = props.options[Math.max(0, Math.min(props.options.length - 1, i))];
  if (to && to.value !== value.value) {
    value.value = to.value;
    emit("pick", to.value);
  }
}
</script>

<template>
  <button
    ref="box"
    type="button"
    class="o-pick"
    data-c="Select"
    role="combobox"
    :aria-expanded="open"
    :aria-label="label"
    :class="[tone, { open }]"
    :style="{ padding: pad, height: height ? `${height}px` : undefined }"
    @click="open = !open"
    @keydown="step"
  >
    <Img v-if="cur && cur.icon !== undefined" :file="cur.icon" />
    <span class="tx">{{ cur?.label }}</span>
    <Ico n="CaretDownSolid8" :size="8" class="car" />
    <Pop v-model:open="open" :at="box">
      <Scroll class="o-options" role="listbox">
        <Option v-for="o in options" :key="o.value" :on="o.value === value" :label="o.label" :icon="o.icon" @click="pick(o.value)" />
      </Scroll>
    </Pop>
  </button>
</template>

<style scoped>
.t1 .o-pick {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  border-radius: 6px;
  background: var(--o-bg);
  box-shadow: 2px 3.5px 1px rgb(216 210 210 / 0.1);
  color: var(--o-text);
  white-space: nowrap;
}
.t1 .o-pick.default {
  color: var(--o-default);
}
.t1 .o-pick:hover {
  background: var(--o-hover);
}
.tx {
  margin-left: 5px;
}
.car {
  margin-left: 5px;
  transition: transform 0.18s linear;
}
.open .car {
  transform: rotate(-180deg);
}
.o-options {
  max-height: 298px;
  padding: 5px;
}
</style>
