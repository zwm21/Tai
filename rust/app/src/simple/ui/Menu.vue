<script setup lang="ts">
// The context menu of 1.x with its submenus.
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { Entry, Item } from "../msg";

const props = defineProps<{ x: number; y: number; items: Entry[] }>();
const emit = defineEmits<{ close: [] }>();

const box = ref<HTMLElement>();
const subBox = ref<HTMLElement>();
const pos = ref({ left: 0, top: 0, ready: false });
const cur = ref(-1);
const sub = ref<{ at: number; items: Item[]; left: number; top: number; min: number; ready: boolean } | null>(null);
const subCur = ref(-1);

async function place() {
  sub.value = null;
  cur.value = -1;
  pos.value = { left: 0, top: 0, ready: false };
  await nextTick();
  const b = box.value;
  if (!b) return;
  const [w, h] = [b.offsetWidth, b.offsetHeight];
  const left = props.x + 10 + w > innerWidth - 4 ? Math.max(4, props.x - w) : props.x + 10;
  const top = Math.max(4, Math.min(props.y + 10, innerHeight - h - 4));
  pos.value = { left, top, ready: true };
}
watch(() => [props.x, props.y, props.items], place, { immediate: true });

let timer: ReturnType<typeof setTimeout> | undefined;
function over(i: number) {
  cur.value = i;
  clearTimeout(timer);
  const it = props.items[i];
  if (it === "-" || (sub.value && sub.value.at === i)) return;
  timer = setTimeout(() => (it.sub && !it.off ? openSub(i) : (sub.value = null)), sub.value || it.sub ? 200 : 0);
}
async function openSub(i: number) {
  const it = props.items[i] as Item;
  const row = box.value!.querySelectorAll<HTMLElement>(":scope > .it, :scope > hr")[i].getBoundingClientRect();
  subCur.value = -1;
  sub.value = { at: i, items: it.sub!, left: 0, top: 0, min: box.value!.offsetWidth, ready: false };
  await nextTick();
  const b = subBox.value;
  if (!b || !sub.value) return;
  const [w, h] = [b.offsetWidth, b.offsetHeight];
  const right = row.right + 10;
  const left = right + w > innerWidth - 4 ? Math.max(4, row.left - 10 - w) : right;
  sub.value = { ...sub.value, left, top: Math.max(4, Math.min(row.top + 11, innerHeight - h - 4)), ready: true };
}
function pick(it: Item, i: number) {
  if (it.off) return;
  if (it.sub) return void openSub(i);
  emit("close");
  it.run?.();
}
function pickSub(it: Item) {
  if (it.off) return;
  emit("close");
  it.run?.();
}

const usable = (e: Entry | undefined) => !!e && e !== "-" && !e.off;
function step(list: Entry[], from: number, d: 1 | -1): number {
  for (let k = 1; k <= list.length; k++) {
    const i = (from + d * k + list.length * 2) % list.length;
    if (usable(list[i])) return i;
  }
  return from;
}
function key(e: KeyboardEvent) {
  const s = sub.value;
  const inSub = !!s && subCur.value >= 0;
  const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
  if (d && inSub) subCur.value = step(s.items, subCur.value, d);
  else if (d) cur.value = step(props.items, cur.value < 0 && d < 0 ? 0 : cur.value, d);
  else if (e.key === "ArrowRight" && !inSub && cur.value >= 0 && (props.items[cur.value] as Item).sub) void openSub(cur.value).then(() => (subCur.value = 0));
  else if (e.key === "ArrowLeft" && s) sub.value = null;
  else if (e.key === "Escape") emit("close");
  else if (e.key === "Enter" || e.key === " ") {
    if (inSub) pickSub(s.items[subCur.value]);
    else if (cur.value >= 0) pick(props.items[cur.value] as Item, cur.value);
  } else if (e.key !== "Tab") return;
  e.preventDefault();
  e.stopPropagation();
}
const away = (e: Event) => {
  const n = e.target as Node;
  if (!box.value?.contains(n) && !subBox.value?.contains(n)) emit("close");
};
const shut = () => emit("close");
onMounted(() => {
  window.addEventListener("mousedown", away, true);
  window.addEventListener("wheel", away, { capture: true, passive: true });
  window.addEventListener("keydown", key, true);
  window.addEventListener("blur", shut);
  window.addEventListener("resize", shut);
});
onBeforeUnmount(() => {
  clearTimeout(timer);
  window.removeEventListener("mousedown", away, true);
  window.removeEventListener("wheel", away, true);
  window.removeEventListener("keydown", key, true);
  window.removeEventListener("blur", shut);
  window.removeEventListener("resize", shut);
});
</script>

<template>
  <div class="o-shade" @contextmenu.prevent />
  <div ref="box" class="o-menu" role="menu" :style="{ left: `${pos.left}px`, top: `${pos.top}px`, visibility: pos.ready ? 'visible' : 'hidden' }" @contextmenu.prevent>
    <template v-for="(it, i) in items" :key="i">
      <hr v-if="it === '-'" />
      <div v-else class="it" role="menuitem" :class="{ on: cur === i || sub?.at === i, off: it.off }" :aria-disabled="it.off || undefined" @mouseenter="over(i)" @click="pick(it, i)">
        <i v-if="it.on" class="dot" />
        <span>{{ it.label }}</span>
        <svg v-if="it.sub" width="4" height="7" viewBox="0 0 4 7"><path d="M0 0L0 7L4 3.5Z" /></svg>
      </div>
    </template>
  </div>
  <div v-if="sub" ref="subBox" class="o-menu in" role="menu" :style="{ left: `${sub.left}px`, top: `${sub.top}px`, minWidth: `${sub.min}px`, visibility: sub.ready ? 'visible' : 'hidden' }" @contextmenu.prevent>
    <div v-for="(it, i) in sub.items" :key="i" class="it" role="menuitem" :class="{ on: subCur === i, off: it.off }" @mouseenter="subCur = i" @click="pickSub(it)">
      <i v-if="it.on" class="dot" />
      <span>{{ it.label }}</span>
    </div>
  </div>
</template>

<style scoped>
.o-shade {
  position: fixed;
  z-index: 59;
  inset: 0;
}
.o-menu {
  position: fixed;
  z-index: 60;
  max-height: calc(100% - 8px);
  overflow: hidden auto;
  scrollbar-width: none;
  padding: 5px;
  border: 1px solid var(--o-menu-line);
  border-radius: 8px;
  background: var(--o-pop);
  box-shadow: 0 0 10px rgb(0 0 0 / 0.1);
}
.o-menu.in {
  z-index: 61;
  border-radius: 5px;
  box-shadow: 0 0 15px rgb(0 0 0 / 0.3);
  animation: fade 0.15s linear;
}
@keyframes fade {
  from {
    opacity: 0;
  }
}
.it {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 150px;
  padding: 6px 23px 6px 50px;
  border-radius: 5px;
  color: var(--o-default);
  white-space: nowrap;
}
.it.on {
  background: var(--o-hover);
}
.it.off {
  color: #cccccc;
}
svg {
  margin: 0 -14px 0 10px;
  fill: var(--o-theme);
}
.dot {
  position: absolute;
  left: 37.5px;
  top: 11.5px;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--o-theme);
}
hr {
  height: 1px;
  margin: 5px 15px 5px 45px;
  border: 0;
  background: var(--o-separator);
}
</style>
