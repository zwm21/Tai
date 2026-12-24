<script setup lang="ts">
// A scroll viewer of 1.x: the bar lies over the content and shows while the pointer is over the viewer. A notch of the wheel
// moves 48 px at once, or three rows where the rows are the unit (`unit` = height of a row): then a row always starts at the
// top. `items`: the same with rows of any height. `pass`: the wheel is for the page around it.
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

const props = defineProps<{ unit?: number; items?: boolean; pass?: boolean }>();
const emit = defineEmits<{ look: [] }>();
const view = ref<HTMLElement>();
const inner = ref<HTMLElement>();
const s = ref({ top: 0, all: 0, room: 0 });
/** Space below the last row, so that the end starts with a row too. */
const extra = ref(0);

/** Where the rows start, and where the last one ends. */
function starts(): number[] {
  const rows = [...(inner.value?.firstElementChild?.children ?? [])] as HTMLElement[];
  const from = inner.value!.getBoundingClientRect().top;
  return [...rows.map((r) => r.getBoundingClientRect().top - from), inner.value!.offsetHeight];
}
function read() {
  const v = view.value;
  if (!v || !v.clientHeight) return;
  emit("look");
  const room = v.clientHeight;
  if (props.items) {
    const at = starts();
    const all = at.at(-1)!;
    extra.value = all > room + 0.5 ? Math.max(0, at.find((y) => all - y <= room + 0.5)! + room - all) : 0;
    s.value = { top: v.scrollTop, all: all + extra.value, room };
    return;
  }
  if (props.unit) {
    const all = inner.value!.offsetHeight;
    const rows = Math.round(all / props.unit);
    const last = Math.max(0, rows - Math.max(1, Math.floor((room + 0.5) / props.unit)));
    extra.value = all > room + 0.5 ? Math.max(0, last * props.unit + room - all) : 0;
    s.value = { top: v.scrollTop, all: rows * props.unit, room: Math.floor((room + 0.5) / props.unit) * props.unit };
  } else s.value = { top: v.scrollTop, all: v.scrollHeight, room };
}
const need = computed(() => s.value.all > s.value.room + 0.5);
const bar = computed(() => {
  const { all, room, top } = s.value;
  const size = Math.max(room / all, 0.03);
  const at = all > room ? Math.min(1, top / (all - room)) : 0;
  return { height: `${size * 100}%`, top: `${at * (1 - size) * 100}%` };
});

let left = 0;
function wheel(e: WheelEvent) {
  const v = view.value;
  if (!v || props.pass || e.ctrlKey || !need.value) return;
  e.stopPropagation();
  e.preventDefault();
  const notches = -((e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? -e.deltaY * 1.2) / 120;
  if (!props.unit && !props.items) {
    v.scrollTop += notches * 48;
    return;
  }
  left += notches * 3;
  const rows = Math.trunc(left);
  left -= rows;
  if (rows && props.items) {
    const at = starts().slice(0, -1);
    const cur = Math.max(0, at.filter((y) => y <= v.scrollTop + 1).length - 1);
    v.scrollTop = at[Math.max(0, Math.min(at.length - 1, cur + rows))];
  } else if (rows) v.scrollTop = (Math.round(v.scrollTop / props.unit!) + rows) * props.unit!;
}

// ---- the bar
const track = ref<HTMLElement>();
const drag = ref(false);
function grab(e: PointerEvent) {
  const v = view.value!;
  const t = track.value!;
  const thumb = t.firstElementChild as HTMLElement;
  const box = thumb.getBoundingClientRect();
  if (e.button) return;
  if (e.clientY < box.top || e.clientY > box.bottom) {
    v.scrollTop += (e.clientY < box.top ? -1 : 1) * v.clientHeight;
    return;
  }
  drag.value = true;
  const [y, from, way] = [e.clientY, v.scrollTop, t.clientHeight - box.height];
  const move = (m: PointerEvent) => {
    const to = from + ((m.clientY - y) / way) * (s.value.all - s.value.room);
    v.scrollTop = props.unit ? Math.round(to / props.unit) * props.unit : to;
  };
  const up = () => {
    drag.value = false;
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
}

let watchSize: ResizeObserver | undefined;
onMounted(() => {
  watchSize = new ResizeObserver(read);
  watchSize.observe(view.value!);
  watchSize.observe(inner.value!);
  view.value!.addEventListener("wheel", wheel, { passive: false });
  read();
});
onBeforeUnmount(() => watchSize?.disconnect());
defineExpose({ view });
</script>

<template>
  <div class="o-scroll">
    <div ref="view" class="o-view" @scroll.passive="read">
      <div ref="inner" class="o-inner"><slot /></div>
      <div v-if="extra" :style="{ height: `${extra}px` }" />
    </div>
    <div v-if="need" ref="track" class="o-track" :class="{ drag }" @pointerdown.prevent="grab"><i :style="bar" /></div>
  </div>
</template>

<style scoped>
.o-scroll {
  position: relative;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.o-view {
  flex: 1;
  min-height: 0;
  overflow: hidden auto;
  scrollbar-width: none;
}
.o-view::-webkit-scrollbar {
  display: none;
}
.o-track {
  position: absolute;
  z-index: 3;
  top: 0;
  bottom: 0;
  right: 3px;
  width: 8px;
  opacity: 0;
  transition: opacity 0.3s linear;
}
.o-scroll:hover > .o-track,
.o-track.drag {
  opacity: 1;
}
i {
  position: absolute;
  right: 0;
  width: 2px;
  border-radius: 4px;
  background: var(--o-bar);
  transition: width 0.1s linear;
}
.o-track:hover i,
.o-track.drag i {
  width: 8px;
}
i:hover,
.o-track.drag i {
  background: var(--o-theme);
}
</style>
