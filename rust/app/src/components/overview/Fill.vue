<script setup lang="ts">
// Fills the remaining card body and hands its pixel size to the slot (charts that need a numeric height / width);
// the slotted root is stretched over the whole box.
import { ref } from "vue";
import { useSize } from "./useSize";

const box = ref<HTMLElement>();
const { w, h } = useSize(box);
</script>

<template>
  <div ref="box" class="fill">
    <slot v-if="w > 8 && h > 8" :w="w" :h="h" />
  </div>
</template>

<style scoped>
.fill {
  flex: 1;
  min-height: 0;
  min-width: 0;
  position: relative;
  overflow: hidden;
}
.fill > :slotted(*) {
  position: absolute;
  inset: 0;
}
</style>
