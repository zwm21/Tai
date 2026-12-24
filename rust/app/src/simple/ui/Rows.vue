<script setup lang="ts" generic="T extends { id: number }">
// Rows of one height in a scroll viewer that moves by rows. Only those in sight exist: a year of websites has thousands.
import { computed, ref, watch } from "vue";
import Scroll from "./Scroll.vue";

const props = defineProps<{ items: T[]; h: number; /** The page around it scrolls, not the list. */ flat?: boolean; label?: string }>();
const scroll = ref<InstanceType<typeof Scroll>>();
const from = ref(0);
const room = ref(14);
function look() {
  const v = scroll.value?.view;
  if (!v || props.flat) return;
  from.value = Math.max(0, Math.floor(v.scrollTop / props.h) - 3);
  room.value = Math.ceil(v.clientHeight / props.h) + 7;
}
const part = computed(() => {
  if (props.flat) return { list: props.items, top: 0 };
  const a = Math.min(from.value, Math.max(0, props.items.length - room.value));
  return { list: props.items.slice(a, a + room.value), top: a * props.h };
});
watch(
  () => props.items.length,
  (n, o) => n < o && look(),
  { flush: "post" },
);
defineExpose({ top: () => scroll.value?.view && (scroll.value.view.scrollTop = 0) });
</script>

<template>
  <Scroll ref="scroll" :unit="h" :pass="flat" @look="look">
    <div role="list" :aria-label="label" :style="{ height: `${items.length * h}px`, paddingTop: `${part.top}px` }"><slot v-for="it in part.list" :key="it.id" :it="it" /></div>
  </Scroll>
</template>
