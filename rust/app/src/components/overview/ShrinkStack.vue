<script setup lang="ts">
// Dynamic column (design/13-header-insights.md §9.6): one grid area holding a list card and a companion card.
// - The list card says how much body height its content needs (`need`, px; null = "I fill whatever I get").
// - When the area minus that leaves at least `min` px (130: a one-line header + 3 lanes of ≥ 26px + axis), the list card shrinks to its content and the companion
//   card takes the freed height. Otherwise the companion is not rendered and the list card fills the area alone.
// - The companion says how much body height it can use at most (`compNeed`); what it can't use goes back to the list
//   card up to the list's own max (`needMax`, rows at full height), so neither card ends in a tall blank area.
// Card chrome (header, paddings, footer = everything around BCard's `.bc-b` content box) is measured, so any BCard
// works in either slot. Generic: use it for any column whose list can run short.
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

const props = withDefaults(
  defineProps<{
    /** body px the list needs at its base row height; null = it fills the area */
    need: number | null;
    /** body px the list can use at most (rows at their max height); default = need */
    needMax?: number | null;
    /** body px the companion can use at most; null = any */
    compNeed?: number | null;
    on?: boolean;
    min?: number;
    gap?: number;
  }>(),
  { needMax: null, compNeed: null, on: true, min: 130, gap: 8 },
);

const root = ref<HTMLElement>();
const main = ref<HTMLElement>();
const comp = ref<HTMLElement>();
const H = ref(0);
const mainChrome = ref(0);
/** companion chrome; a BCard with a one-line header until measured */
const compChrome = ref(40);
let ro: ResizeObserver | undefined;
let raf = 0;
function chromeOf(card: HTMLElement | undefined): number | null {
  const body = card?.querySelector<HTMLElement>(".bc-b");
  if (!card || !body) return null;
  const cs = getComputedStyle(body);
  const content = body.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom);
  return Math.max(0, card.getBoundingClientRect().height - content);
}
function read() {
  if (!root.value) return;
  H.value = root.value.clientHeight;
  const m = chromeOf(main.value);
  if (m != null) mainChrome.value = m;
  const c = chromeOf(comp.value);
  if (c != null) compChrome.value = c;
}
const kick = () => {
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(read);
};
onMounted(() => {
  read();
  ro = new ResizeObserver(kick);
  if (root.value) ro.observe(root.value);
  if (main.value) ro.observe(main.value);
});
watch(comp, (el, old) => {
  if (old) ro?.unobserve(old);
  if (el) ro?.observe(el);
});
onBeforeUnmount(() => {
  cancelAnimationFrame(raf);
  ro?.disconnect();
});

/** [list card height, companion height] when the column splits; null = the list card fills the area */
const split = computed<[number, number] | null>(() => {
  if (!props.on || props.need == null || !(H.value > 0) || !(mainChrome.value > 0)) return null;
  const m = Math.ceil(mainChrome.value + props.need) + 1;
  let c = H.value - props.gap - m;
  if (c < props.min) return null;
  const free = c;
  if (props.compNeed != null) c = Math.max(props.min, Math.min(c, Math.ceil(compChrome.value + props.compNeed)));
  // whatever the companion can't use goes back to the list, up to the list's max; any rest stays with the companion
  const mMax = Math.ceil(mainChrome.value + (props.needMax ?? props.need)) + 1;
  const back = Math.min(free - c, Math.max(0, mMax - m));
  c = free - back;
  return [H.value - props.gap - c, c];
});
</script>

<template>
  <div ref="root" class="ss" :style="{ gap: gap + 'px' }">
    <div ref="main" class="ss-main" :style="split ? { flex: `0 0 ${split[0]}px` } : undefined"><slot /></div>
    <div v-if="split" ref="comp" class="ss-comp" :style="{ flex: `0 0 ${split[1]}px` }"><slot name="companion" /></div>
  </div>
</template>

<style scoped>
.ss {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.ss-main,
.ss-comp {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.ss-main > :slotted(*),
.ss-comp > :slotted(*) {
  flex: 1;
}
</style>
