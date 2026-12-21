<script setup lang="ts" generic="T">
// Fixed-row-height virtual scroller (only the visible slice + overscan is in the DOM). Fills its parent's height.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

const props = withDefaults(defineProps<{ items: T[]; rowHeight?: number; overscan?: number; itemKey: (t: T) => string | number }>(), {
  rowHeight: 24,
  overscan: 8,
});

const el = ref<HTMLElement>();
const top = ref(0);
const viewH = ref(400);
let ro: ResizeObserver | null = null;

onMounted(() => {
  if (!el.value) return;
  viewH.value = el.value.clientHeight || 400;
  ro = new ResizeObserver(() => el.value && (viewH.value = el.value.clientHeight || 400));
  ro.observe(el.value);
});
onBeforeUnmount(() => ro?.disconnect());

function onScroll() {
  if (el.value) top.value = el.value.scrollTop;
}
const start = computed(() => Math.max(0, Math.floor(top.value / props.rowHeight) - props.overscan));
const end = computed(() => Math.min(props.items.length, Math.ceil((top.value + viewH.value) / props.rowHeight) + props.overscan));
const slice = computed(() => props.items.slice(start.value, end.value).map((item, i) => ({ item, index: start.value + i })));

// keep the scroll position sane when the list shrinks (search / move)
watch(
  () => props.items.length,
  (n) => {
    const max = Math.max(0, n * props.rowHeight - viewH.value);
    if (el.value && el.value.scrollTop > max) {
      el.value.scrollTop = max;
      top.value = max;
    }
  },
);
function scrollToTop() {
  if (el.value) el.value.scrollTop = 0;
  top.value = 0;
}
defineExpose({ scrollToTop });
</script>

<template>
  <div ref="el" class="vl" @scroll.passive="onScroll">
    <div class="vl-h" :style="{ height: items.length * rowHeight + 'px' }">
      <div
        v-for="r in slice"
        :key="itemKey(r.item)"
        class="vl-r"
        :style="{ transform: `translateY(${r.index * rowHeight}px)`, height: rowHeight + 'px' }"
      >
        <slot :item="r.item" :index="r.index" />
      </div>
    </div>
    <slot v-if="!items.length" name="empty" />
  </div>
</template>

<style scoped>
.vl {
  position: relative;
  overflow-y: auto;
  overflow-x: hidden;
  min-height: 0;
  contain: strict;
}
.vl-h {
  position: relative;
  width: 100%;
}
.vl-r {
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
}
</style>
