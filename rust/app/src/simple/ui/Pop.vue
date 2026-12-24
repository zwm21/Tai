<script setup lang="ts">
// A popup of 1.x. It sits below its control (`at`), closes at the next press outside, and stays inside the window: a page
// cannot draw outside of it, which the popups of 1.x could.
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { openPopovers } from "../../components/ui/dialogs";

const props = withDefaults(defineProps<{ at?: HTMLElement | null; dx?: number; dy?: number; /** Without a line around it, and with an arrow. */ plain?: boolean; /** What is wrong: red. */ bad?: boolean; /** Colour, icon and date: PopupBackgroundBrush. */ grey?: boolean }>(), { dx: 0, dy: 0 });
const open = defineModel<boolean>("open", { required: true });
const box = ref<HTMLElement>();
const pos = ref({ left: 0, top: 0, up: false });
const placed = ref(false);
const id = Symbol("pop");

async function place() {
  placed.value = false;
  await nextTick();
  const [a, b] = [props.at?.getBoundingClientRect(), box.value];
  if (!a || !b) return;
  const { offsetWidth: w, offsetHeight: h } = b;
  const left = Math.max(4, Math.min(a.left + props.dx, innerWidth - w - 4));
  let top = a.bottom + props.dy;
  let up = false;
  if (top + h > innerHeight - 4) {
    up = a.top - h - props.dy >= 4;
    top = up ? a.top - h - props.dy : Math.max(4, innerHeight - h - 4);
  }
  pos.value = { left, top, up };
  placed.value = true;
}
const inside = (e: Event) => {
  const n = e.target as Node;
  return !!box.value?.contains(n) || !!props.at?.contains(n);
};
const away = (e: Event) => open.value && !inside(e) && (open.value = false);
const key = (e: KeyboardEvent) => {
  if (!open.value || e.key !== "Escape") return;
  e.stopPropagation();
  open.value = false;
};
const shut = () => (open.value = false);
watch(
  open,
  (o) => {
    if (o) openPopovers.add(id);
    else openPopovers.delete(id);
    if (o) void place();
  },
  { immediate: true },
);
onMounted(() => {
  window.addEventListener("mousedown", away, true);
  window.addEventListener("wheel", away, { capture: true, passive: true });
  window.addEventListener("keydown", key, true);
  window.addEventListener("resize", shut);
});
onBeforeUnmount(() => {
  openPopovers.delete(id);
  window.removeEventListener("mousedown", away, true);
  window.removeEventListener("wheel", away, true);
  window.removeEventListener("keydown", key, true);
  window.removeEventListener("resize", shut);
});
defineExpose({ place });
</script>

<template>
  <Teleport v-if="open" defer to="#t1-pop">
    <div ref="box" class="o-pop" :class="{ placed, plain, bad, grey, up: pos.up }" :style="{ left: `${pos.left}px`, top: `${pos.top}px` }" @contextmenu.prevent><slot /></div>
  </Teleport>
</template>

<style scoped>
.o-pop {
  visibility: hidden;
}
.o-pop.placed {
  visibility: visible;
  animation: slide 0.15s linear;
}
.t1 .o-pop.plain {
  border: 0;
  border-radius: 12px;
  box-shadow: 0 0 10px rgb(128 128 128 / 0.2);
}
.plain::before {
  content: "";
  position: absolute;
  left: 10px;
  top: -8px;
  border: 7.5px solid transparent;
  border-top: 0;
  border-bottom: 8px solid var(--o-bg);
}
.plain.up::before {
  top: 100%;
  border-top: 8px solid var(--o-bg);
  border-bottom: 0;
}
.t1 .o-pop.grey {
  background: var(--o-pop);
}
.t1 .o-pop.bad {
  --o-bg: #ff0000;
  padding: 10px;
  color: #ffffff;
  white-space: nowrap;
}
@keyframes slide {
  from {
    clip-path: inset(-12px -12px 100% -12px);
    transform: translateY(-30px);
  }
  to {
    clip-path: inset(-12px);
    transform: none;
  }
}
</style>
