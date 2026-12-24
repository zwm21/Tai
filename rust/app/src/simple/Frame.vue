<script setup lang="ts">
// One page in the window (PageContainer): it keeps its place in the page while another one lies over it.
import { computed, nextTick, provide, ref, watch } from "vue";
import { SHOWN } from "./page";
import Scroll from "./ui/Scroll.vue";

const props = defineProps<{ shown: boolean; /** It fills the window exactly and scrolls inside. */ fill?: boolean }>();
provide(SHOWN, computed(() => props.shown));
const scroll = ref<InstanceType<typeof Scroll>>();
let top = 0;
watch(
  () => props.shown,
  async (on) => {
    const v = scroll.value?.view;
    if (!v) return;
    if (!on) return void (top = v.scrollTop);
    await nextTick();
    v.scrollTop = top;
  },
);
</script>

<template>
  <div v-show="shown" class="o-frame">
    <slot v-if="fill" />
    <Scroll v-else ref="scroll" class="all"><slot /></Scroll>
  </div>
</template>

<style scoped>
.o-frame {
  position: absolute;
  inset: 0;
  animation: come 0.14s linear;
}
.all {
  height: 100%;
}
@keyframes come {
  from {
    transform: translateY(50px);
  }
}
</style>
