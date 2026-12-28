<script setup lang="ts">
// 让 AI 判断 while it runs: left the pile of what has no category, right the categories. With every answer an icon flies
// from its place in the pile into its category and is counted there, and the next one takes the place. A click on a category
// shows what is in it. The parent hands the answers to `land`. With reduced motion nothing flies. Afterwards it shows the
// same again: everything is there from the start.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, triggerRef } from "vue";
import { t } from "../i18n";
import type { SortItem, SortLook } from "../lib/api";
import { normalizeColor } from "../lib/charts";
import { whyText } from "../lib/sorting";
import AppIcon from "./AppIcon.vue";
import CatIcon from "./categories/CatIcon.vue";
import VirtualList from "./categories/VirtualList.vue";
import ItemHint from "./ItemHint.vue";

export interface Box {
  key: string;
  look: SortLook;
  /** A new category: why. */
  why?: string;
}
export interface Landing {
  item: SortItem;
  box: string;
  /** 0: nobody was asked. */
  percent: number;
  sure: boolean;
  /** For `whyText`. */
  reason: string;
  /** What it is. */
  what: string;
}
const props = defineProps<{ items: SortItem[]; boxes: Box[]; running: boolean; /** What is where it belongs already. */ start: Landing[] }>();
const emit = defineEmits<{ /** The last icon is where it belongs. */ rest: [] }>();

const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
const FLIGHT = 520;
/** So many icons are drawn in the pile at most, in rows of so many, and in the air at one time. */
const PILE = 72;
const PER_ROW = 6;
const AIR = 24;
const TICK = 30;
/** However many are waiting, they are where they belong after so many ticks. */
const TICKS = 40;
let perTick = 1;

const keyOf = (i: SortItem) => `${i.kind}${i.id}`;
/** What has arrived, by category, in this order. Changed in place: there can be thousands. */
const inside = shallowRef(new Map<string, Landing[]>());
/** Out of the pile. */
const gone = shallowRef(new Set<string>());
for (const l of props.start) {
  gone.value.add(keyOf(l.item));
  const all = inside.value.get(l.box);
  if (all) all.push(l);
  else inside.value.set(l.box, [l]);
}
const waiting = computed(() => props.items.length - gone.value.size);
/** Only to look at, and nothing is left. */
const alone = computed(() => !!props.start.length && !waiting.value);

// ------------------------------------------------------------------ the pile
/** Nothing moves up when an icon has left: the next one comes into its place. */
interface Place {
  item: SortItem | null;
  /** The number of the change that has brought it, 0 = it was there from the start. */
  came: number;
}
const places = shallowRef<Place[]>([]);
const placeOf = new Map<string, number>();
const shown = computed(() => places.value.filter((p) => p.item).length);
let changes = 0;
/** Here it looks for the next one. */
let at = 0;
function nextUp(): SortItem | null {
  const all = props.items;
  if (all.length - gone.value.size <= placeOf.size) return null;
  for (let n = 0; n < all.length; n++) {
    const i = all[at++ % all.length];
    if (!gone.value.has(keyOf(i)) && !placeOf.has(keyOf(i))) return i;
  }
  return null;
}
function fill(n: number, came: number) {
  const item = nextUp();
  places.value[n] = { item, came };
  if (item) placeOf.set(keyOf(item), n);
}
/** As many places as there is room for. */
function furnish() {
  const height = stage.value?.clientHeight;
  if (!height) return;
  const count = Math.min(PILE, Math.max(1, Math.floor((height - 61) / 30)) * PER_ROW);
  const all = places.value;
  if (all.length === count) return;
  for (const { item } of all.splice(count)) if (item) placeOf.delete(keyOf(item));
  while (all.length < count) all.push({ item: null, came: 0 });
  all.forEach((p, n) => p.item || fill(n, 0));
  triggerRef(places);
}
function come(n: number) {
  const el = icons.value?.children[n]?.firstElementChild;
  el?.animate([{ opacity: 0, transform: "scale(0.3)" }, { opacity: 1, transform: "none" }], { duration: 260, delay: 60, easing: "ease-out", fill: "backwards" });
}
/** Where one that is not seen takes off: anywhere, rather where nothing has happened for a while. */
function anyPlace(not: Set<number>) {
  const all = places.value;
  let best = -1;
  for (let i = 0; i < 4; i++) {
    const n = Math.floor(Math.random() * all.length);
    if (all[n]?.item && !not.has(n) && (best < 0 || all[n].came < all[best].came)) best = n;
  }
  return best;
}

// ------------------------------------------------------------------ what is in one of them
const opened = ref("");
const columns = ref(3);
const area = ref<HTMLElement>();
function measure() {
  if (area.value) columns.value = getComputedStyle(area.value).gridTemplateColumns.split(" ").length || 1;
  furnish();
}
let ro: ResizeObserver | null = null;
onMounted(() => {
  measure();
  ro = new ResizeObserver(measure);
  if (area.value) ro.observe(area.value);
});
async function toggle(key: string) {
  opened.value = opened.value === key ? "" : key;
  if (!opened.value) return;
  await nextTick();
  area.value?.querySelector(".what")?.scrollIntoView({ block: "nearest", behavior: reduced ? "auto" : "smooth" });
}
const openAt = computed(() => props.boxes.findIndex((b) => b.key === opened.value));
/** It opens below the row of its category. */
const after = computed(() => (openAt.value < 0 ? -1 : Math.min(props.boxes.length, (Math.floor(openAt.value / columns.value) + 1) * columns.value) - 1));
/** The most likely ones first. */
const list = computed(() => [...(inside.value.get(opened.value) ?? [])].sort((a, b) => b.percent - a.percent || b.item.seconds - a.item.seconds));
const rows = computed(() => Array.from({ length: Math.ceil(list.value.length / columns.value) }, (_, i) => list.value.slice(i * columns.value, (i + 1) * columns.value)));
const more = (l: Landing) => [whyText(l.reason), l.what];

// ------------------------------------------------------------------ in the air
interface Flight {
  id: number;
  landing: Landing;
  from: { x: number; y: number };
  to: { x: number; y: number };
}
const flights = shallowRef<Flight[]>([]);
const stage = ref<HTMLElement>();
const icons = ref<HTMLElement>();
let queue: Landing[] = [];
let timer = 0;
let flown = 0;

/** The middle of an element, seen from the stage. `within`: not outside of that one, which scrolls. */
function middle(el: Element | null | undefined, within?: Element | null) {
  const s = stage.value?.getBoundingClientRect();
  const r = el?.getBoundingClientRect();
  // Without a width it is not on the screen.
  if (!s?.width || !r) return null;
  const w = within?.getBoundingClientRect();
  const y = r.top + r.height / 2;
  return { x: r.left + r.width / 2 - s.left, y: (w ? Math.min(Math.max(y, w.top + 8), w.bottom - 8) : y) - s.top };
}
const find = (attr: string, key: string) => stage.value?.querySelector(`[${attr}="${CSS.escape(key)}"]`);

function arrive(v: Landing[]) {
  if (!v.length) return;
  for (const l of v) {
    const all = inside.value.get(l.box);
    if (all) all.push(l);
    else inside.value.set(l.box, [l]);
  }
  triggerRef(inside);
  if (reduced) return;
  for (const box of new Set(v.map((l) => l.box))) {
    find("data-box", box)?.animate([{ transform: "scale(1)" }, { transform: "scale(1.05)" }, { transform: "scale(1)" }], { duration: 200, easing: "ease-out" });
  }
}
function rest() {
  if (!queue.length && !flights.value.length) emit("rest");
}
function next() {
  timer = 0;
  if (!queue.length) {
    perTick = 1;
    return rest();
  }
  const batch = queue.splice(0, perTick).filter((l) => !gone.value.has(keyOf(l.item)));
  const there: Landing[] = [];
  const up: Flight[] = [];
  const free = new Set<number>();
  for (const l of batch) {
    const k = keyOf(l.item);
    // With many at once only some are seen flying.
    const fly = !reduced && up.length < 2 && flights.value.length + up.length < AIR;
    const own = placeOf.get(k);
    const n = own ?? (fly ? anyPlace(free) : -1);
    const from = fly ? middle(icons.value?.children[n]) : null;
    const to = fly ? middle(find("data-box", l.box), area.value) : null;
    gone.value.add(k);
    if (from && to) up.push({ id: ++flown, landing: l, from, to });
    else there.push(l);
    if (own === undefined && !(from && to)) continue;
    const { item } = places.value[n];
    if (item) placeOf.delete(keyOf(item));
    free.add(n);
  }
  changes++;
  // Those that come next in the list are answered soon: with them always the same places would change.
  at = Math.floor(Math.random() * props.items.length);
  for (const n of free) fill(n, changes);
  triggerRef(places);
  if (!reduced) void nextTick(() => free.forEach(come));
  triggerRef(gone);
  if (up.length) flights.value = [...flights.value, ...up];
  arrive(there);
  timer = window.setTimeout(next, reduced ? 0 : Math.min(90, Math.max(TICK, 1600 / (queue.length + 1))));
}
const started = new WeakSet<Element>();
function fly(el: unknown, f: Flight) {
  if (!(el instanceof HTMLElement) || started.has(el)) return;
  started.add(el);
  const at = (p: { x: number; y: number }, scale: number) => `translate(${p.x - 11}px, ${p.y - 11}px) scale(${scale})`;
  // Not above the stage, where it would be cut off.
  const top = { x: (f.from.x + f.to.x) / 2, y: Math.max(16, Math.min(f.from.y, f.to.y) - 26) };
  const a = el.animate(
    [
      { transform: at(f.from, 1), opacity: 1 },
      { transform: at(top, 1.25), opacity: 1, offset: 0.5 },
      { transform: at(f.to, 0.6), opacity: 0.4 },
    ],
    { duration: FLIGHT, easing: "cubic-bezier(0.4, 0, 0.3, 1)", fill: "forwards" },
  );
  a.onfinish = () => {
    flights.value = flights.value.filter((x) => x.id !== f.id);
    arrive([f.landing]);
    if (!timer) rest();
  };
}
function land(v: Landing[]) {
  queue = queue.concat(v);
  perTick = Math.max(perTick, Math.ceil(queue.length / TICKS));
  if (!timer) next();
}
/** No more show. */
function hurry() {
  perTick = Math.max(1, queue.length);
  clearTimeout(timer);
  next();
}
/** Nothing is on its way. */
const quiet = () => !timer && !queue.length && !flights.value.length;
onBeforeUnmount(() => {
  clearTimeout(timer);
  ro?.disconnect();
});
defineExpose({ land, hurry, quiet });
</script>

<template>
  <div ref="stage" class="stage" :class="{ alone }">
    <div v-if="!alone" class="pile">
      <div class="ph">
        <CatIcon :id="0" :size="16" />
        <span class="truncate">{{ t("cat.uncategorized") }}</span>
        <b>{{ waiting }}</b>
      </div>
      <div v-if="waiting" ref="icons" class="icons" :class="{ busy: running }">
        <span v-for="(p, n) in places" :key="n" class="pi" :title="p.item?.name">
          <AppIcon v-if="p.item" :key="keyOf(p.item)" :file="p.item.iconFile" :name="p.item.name" :size="22" :radius="p.item.kind === 'site' ? 11 : 5" outline />
        </span>
        <span v-if="waiting > shown" class="more">+{{ waiting - shown }}</span>
      </div>
    </div>
    <div class="right">
      <div v-if="!start.length" class="bar" role="progressbar" :aria-valuenow="gone.size" :aria-valuemax="items.length" :aria-label="t('sort.ai.at.decide')">
        <i :style="{ width: `${items.length ? (gone.size / items.length) * 100 : 0}%` }" />
      </div>
      <div ref="area" class="boxes">
        <template v-for="(b, i) in boxes" :key="b.key">
          <button
            type="button"
            class="box"
            :class="{ on: inside.has(b.key), open: opened === b.key }"
            :data-box="b.key"
            :title="b.why ? `${b.look.name}\n${b.why}` : b.look.name"
            :disabled="!inside.has(b.key)"
            :aria-expanded="opened === b.key"
            @click="toggle(b.key)"
          >
            <CatIcon :id="b.look.id || -1" :icon-file="b.look.iconFile" :color="normalizeColor(b.look.color)" :size="16" />
            <span class="bn truncate">{{ b.look.name }}</span>
            <span v-if="b.why !== undefined" class="nw">{{ t("sort.new") }}</span>
            <template v-for="all in [inside.get(b.key)]" :key="0">
              <template v-if="all">
                <AppIcon :key="keyOf(all[all.length - 1].item)" class="new" :file="all[all.length - 1].item.iconFile" :name="all[all.length - 1].item.name" :size="14" :radius="all[all.length - 1].item.kind === 'site' ? 7 : 3" outline />
                <b>{{ all.length }}</b>
              </template>
            </template>
          </button>
          <div v-if="i === after" class="what" :style="{ height: `${Math.min(rows.length, 7) * 30 + 12}px` }">
            <VirtualList :key="opened" class="wl" :items="rows" :row-height="30" :item-key="(r: Landing[]) => keyOf(r[0].item)">
              <template #default="{ item: r }">
                <div class="row" :style="{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }">
                  <div v-for="l in r" :key="keyOf(l.item)" class="in">
                    <ItemHint :item="l.item" :more="more(l)">
                      <AppIcon :file="l.item.iconFile" :name="l.item.name" :size="16" :radius="l.item.kind === 'site' ? 8 : 4" outline />
                      <span class="truncate">{{ l.item.name }}</span>
                    </ItemHint>
                    <span v-if="l.percent" class="pc" :class="{ low: !l.sure }">{{ l.percent }}%</span>
                  </div>
                </div>
              </template>
            </VirtualList>
          </div>
        </template>
      </div>
    </div>
    <span v-for="f in flights" :key="f.id" :ref="(el) => fly(el, f)" class="fly" aria-hidden="true">
      <AppIcon :file="f.landing.item.iconFile" :name="f.landing.item.name" :size="22" :radius="f.landing.item.kind === 'site' ? 11 : 5" outline />
    </span>
  </div>
</template>

<style scoped>
.stage {
  position: relative;
  display: grid;
  grid-template-columns: 214px minmax(0, 1fr);
  height: 100%;
  overflow: hidden;
}
.stage.alone {
  grid-template-columns: minmax(0, 1fr);
}
.pile {
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--border);
}
.ph {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  padding: 0 12px;
  font-weight: 500;
}
.ph b {
  margin-left: auto;
  font-variant-numeric: tabular-nums;
}
.icons {
  flex: 0 1 auto;
  min-height: 0;
  overflow: hidden;
  display: grid;
  grid-template-columns: repeat(6, 22px);
  align-content: start;
  gap: 8px;
  padding: 4px 12px;
}
.pi {
  height: 22px;
  line-height: 0;
}
.busy .pi {
  animation: wait 1.8s ease-in-out infinite;
}
.busy .pi:nth-child(3n) {
  animation-delay: -0.6s;
}
.busy .pi:nth-child(3n + 1) {
  animation-delay: -1.2s;
}
@keyframes wait {
  50% {
    transform: translateY(-2px);
  }
}
.more {
  grid-column: 1 / -1;
  font-size: 11px;
  line-height: 17px;
  color: var(--muted-foreground);
}
.wl {
  flex: 1;
  min-width: 0;
}
.in {
  min-width: 0;
  height: 28px;
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--foreground);
}
.right {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.bar {
  flex: none;
  height: 2px;
  background: var(--muted);
}
.bar i {
  display: block;
  height: 100%;
  background: var(--btn-primary);
  transition: width 0.2s linear;
}
.boxes {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  align-content: start;
  gap: 5px;
  padding: 10px;
}
.box {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 32px;
  padding: 0 9px;
  border: 1px solid var(--border-soft);
  border-radius: var(--radius-md);
  color: var(--muted-foreground);
  transition: border-color var(--dur-2), color var(--dur-2), background var(--dur-2);
}
.box.on {
  border-color: var(--border);
  background: var(--muted);
  color: var(--foreground);
  cursor: pointer;
}
.box.on:hover {
  border-color: var(--input-strong);
}
.box.open,
.box.open:hover {
  border-color: var(--btn-primary);
  background: var(--card);
  box-shadow: inset 0 0 0 1px var(--btn-primary);
  font-weight: 600;
}
.box:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 1px;
}
.what {
  grid-column: 1 / -1;
  box-sizing: border-box;
  display: flex;
  padding: 5px 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}
.row {
  display: grid;
  gap: 5px;
  height: 30px;
  align-items: center;
}
.row .in {
  padding: 0 9px;
}
.pc {
  margin-left: auto;
  font-size: 11px;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.pc.low {
  opacity: 0.6;
}
.bn {
  flex: 1;
  min-width: 0;
  text-align: left;
}
.box b {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.nw {
  flex: none;
  font-size: 10.5px;
  color: var(--muted-foreground);
}
.fly {
  position: absolute;
  top: 0;
  left: 0;
  z-index: 1;
  line-height: 0;
  pointer-events: none;
  will-change: transform;
}
@media (prefers-reduced-motion: reduce) {
  .busy .pi {
    animation: none;
  }
}
</style>
