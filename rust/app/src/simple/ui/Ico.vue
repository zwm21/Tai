<script setup lang="ts">
import { computed } from "vue";
import { glyph, type IconName } from "../icons";

const props = withDefaults(defineProps<{ n: IconName; size?: number }>(), { size: 16 });
const g = computed(() => glyph(props.n));
</script>

<template>
  <i class="o-ic" :style="{ fontSize: `${size}px` }" aria-hidden="true">
    <!-- drawn: the handle points to the left in 1.x, but to the right in the font of Windows 11 -->
    <svg v-if="n === 'Search'" width="1em" height="1em" viewBox="0 0 200 200"><path d="M71 129 18 181M182 81a62.5 62.5 0 1 1-125 0a62.5 62.5 0 1 1 125 0Z" /></svg>
    <template v-else>{{ g }}</template>
  </i>
</template>

<style scoped>
path {
  fill: none;
  stroke: currentcolor;
  stroke-width: 12.5;
  stroke-linecap: round;
}
</style>
