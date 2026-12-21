<script setup lang="ts">
// Card chrome of the Categories pages (16 header): 1 px --card-border, radius 8, 44 px header (13/600 title + 11 px
// muted description, optional tools on the right), a body measured with ResizeObserver (slot props w / h + `size` emit, inside 12 px
// side padding unless `flush`), a 24 px footer with one sentence (slot `foot`; <b> bold, <span class="mu2"> grey).
// No own scroll. The shared chart tooltip hides when the card goes away.
import { computed, onBeforeUnmount, ref, useSlots, watch } from "vue";
import { hideTip } from "../../lib/charts";
import { useSize } from "../overview/useSize";
import CatDefs from "./CatDefs.vue";

const props = withDefaults(defineProps<{ title?: string; desc?: string; flush?: boolean; noFoot?: boolean; noHead?: boolean; busy?: boolean; hint?: string }>(), {
  title: "",
  desc: "",
  flush: false,
  noFoot: false,
  noHead: false,
  busy: false,
  hint: undefined,
});
const emit = defineEmits<{ size: [w: number, h: number] }>();
const body = ref<HTMLElement>();
const { w, h } = useSize(body);
watch([w, h], ([a, b]) => emit("size", a, b), { immediate: true });
const ready = computed(() => w.value > 0 && h.value > 0);
const slots = useSlots();
const hasFoot = computed(() => !props.noFoot && !!slots.foot);
onBeforeUnmount(hideTip);
</script>

<template>
  <section class="cc" :title="hint">
    <CatDefs />
    <header v-if="!noHead" class="cc-h">
      <div class="cc-t">
        <h3><slot name="title">{{ title }}</slot></h3>
        <p v-if="desc" class="cc-d" :title="desc">{{ desc }}</p>
      </div>
      <div v-if="$slots.tools" class="cc-r"><slot name="tools" /></div>
    </header>
    <slot name="top" />
    <div ref="body" class="cc-b" :class="{ flush, busy }">
      <slot v-if="ready" :w="w" :h="h" />
    </div>
    <footer v-if="hasFoot" class="cc-f"><slot name="foot" :w="w" /></footer>
  </section>
</template>

<style scoped>
.cc {
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: relative;
  background: var(--card);
  color: var(--card-foreground);
  border: 1px solid var(--card-border);
  border-radius: 8px;
  box-shadow: var(--shadow-card);
}
.cc-h {
  flex: none;
  height: 44px;
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px 0;
}
.cc-t {
  flex: 1;
  min-width: 0;
}
h3 {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 17px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cc-d {
  margin: 1px 0 0;
  font-size: 11px;
  line-height: 14px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cc-r {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
}
.cc-b {
  flex: 1;
  min-height: 0;
  margin: 0 12px;
  position: relative;
  transition: opacity var(--dur-2, 160ms);
}
.cc-b.flush {
  margin: 0;
}
.cc-b.busy {
  opacity: 0.55;
}
.cc-f {
  flex: none;
  height: 24px;
  padding: 0 12px;
  display: flex;
  align-items: center;
  font-size: 11.5px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
}
.cc-f :deep(b) {
  color: var(--foreground);
  font-weight: 600;
}
.cc-f :deep(.mu2) {
  color: var(--subtle-foreground);
  margin-left: 8px;
}
.cc-f :deep(.fl) {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
