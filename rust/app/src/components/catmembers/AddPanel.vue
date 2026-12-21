<script setup lang="ts">
// 成员页右栏 · 从未分类里加 (design 16 §8.5, mock p3.py candcard). Segmented `本周用过 21 | 全部 573`, a search row, then
// the 未分类 rows (§3.2 row + a ⋮⋮ drag handle): checkbox · icon 16 · short name · hint (§3.3; `在 QQ 目录下` when the
// row is also in the members table's 同目录 list) · `11/22 起` · period time. 本周用过 view: used rows, then (≥ 50 px left)
// `本周没用，但近 30 天用过` + pale rows. 全部 view: every listable row by all-time seconds (windowed list), `上次 M/D`.
// Rows drag onto the members table (DRAG_MIME). Footer (always there): ☑ 已选 N 个 · → 加入 社交 · 移到… ▾.
import { computed, ref, watch } from "vue";
import type { CatalogKind } from "../../lib/api";
import { hintWord, lastText, sinceText, type Backlog, type UncRow } from "../../lib/categories";
import { durShort, normText } from "../../lib/catalog";
import AppIcon from "../AppIcon.vue";
import Icon from "../Icon.vue";
import { Button, Checkbox, SearchInput, Segmented } from "../ui";
import { narrow } from "../appdetail/geo";
import { useSize } from "../overview/useSize";
import MCard from "./MCard.vue";
import { DRAG_MIME, type DragLoad } from "./members";

const props = defineProps<{
  kind: CatalogKind;
  backlog: Backlog | null;
  /** This category's name (加入 X); "" on the 未分类 page (no 加入, only 移到…). */
  target: string;
  pw: string;
  catName: (id: number) => string;
  lookup: (id: number) => { name: string; iconFile: string };
  /** Record id → short name of the member whose folder it shares (§8.5 `在 QQ 目录下`). */
  via: Map<number, string>;
  /** Rows reserved at the bottom for the undo toast. */
  reserve?: number;
  busy?: boolean;
}>();
const emit = defineEmits<{
  open: [id: number];
  menu: [ev: MouseEvent, id: number];
  add: [ids: number[], label: string];
  moveTo: [ev: MouseEvent, ids: number[], label: string];
}>();

const noun = computed(() => (props.kind === "app" ? "应用" : "网站"));
type View = "used" | "all";
const view = ref<View>("used");
const q = ref("");

/** Sites: local addresses used in the period fold into one row (§3.2) when there are >= 2. */
const localRow = computed<UncRow | null>(() => {
  const b = props.backlog;
  if (props.kind !== "site" || !b || b.localUsed.length < 2) return null;
  return {
    ids: b.localUsed,
    name: "本机地址",
    short: "本机地址",
    period: 0,
    total: 0,
    recent: 0,
    first: "",
    last: "",
    hint: { id: b.localUsed[0], name: "本机地址", total: 0, recent: 0, first: "", last: "", installer: false, local: true },
  };
});
const used = computed(() => props.backlog?.used ?? []);
const recent = computed(() => props.backlog?.recent ?? []);
const all = computed(() => props.backlog?.all ?? []);
const usedCount = computed(() => used.value.length + (localRow.value ? 1 : 0));
const options = computed(() => [
  { value: "used", label: `${props.pw}用过`, count: usedCount.value },
  { value: "all", label: "全部", count: props.backlog?.allCount ?? 0 },
]);

const match = (r: UncRow) => {
  const t = normText(q.value);
  return !t || normText(r.name).includes(t) || normText(props.lookup(r.ids[0]).name).includes(t);
};
const usedRows = computed(() => used.value.filter(match));
const recentRows = computed(() => recent.value.filter(match));
const allRows = computed(() => all.value.filter(match));

// ------------------------------------------------------------------ layout: rows that fit (used view) / window (all view)
const ROW = 28;
const box = ref<HTMLElement>();
const { h: boxH } = useSize(box);
const avail = computed(() => Math.max(0, boxH.value - (props.reserve ?? 0)));
const usedFit = computed(() => {
  const n = Math.max(3, Math.floor(avail.value / ROW));
  const loc = localRow.value && !q.value ? 1 : 0;
  return usedRows.value.length + loc <= n ? Infinity : n - 1 - loc;
});
const usedShown = computed(() => (usedFit.value === Infinity ? usedRows.value : usedRows.value.slice(0, Math.max(0, usedFit.value))));
const usedMore = computed(() => usedRows.value.length - usedShown.value.length);
const expanded = ref(false);
watch([view, q], () => (expanded.value = false));
const recentFit = computed(() => {
  if (usedFit.value !== Infinity || expanded.value) return [];
  const left = avail.value - ROW * (usedShown.value.length + (localRow.value && !q.value ? 1 : 0));
  if (left < 50) return [];
  return recentRows.value.slice(0, Math.floor((left - 24) / ROW));
});
const scrollTop = ref(0);
const allWindow = computed(() => {
  const list = view.value === "all" ? allRows.value : usedRows.value;
  const a = Math.max(0, Math.floor(scrollTop.value / ROW) - 8);
  const b = Math.min(list.length, Math.ceil((scrollTop.value + boxH.value) / ROW) + 8);
  return { list, a, b, rows: list.slice(a, b) };
});
const scrolling = computed(() => view.value === "all" || expanded.value);
function onScroll(e: Event) {
  scrollTop.value = (e.target as HTMLElement).scrollTop;
}
watch([view, q, expanded], () => {
  scrollTop.value = 0;
  if (box.value) box.value.scrollTop = 0;
});

// ------------------------------------------------------------------ selection
const rkey = (r: UncRow) => r.ids[0];
const sel = ref(new Map<number, UncRow>());
watch(
  () => props.backlog,
  (b) => {
    if (!b) return;
    const live = new Set([...b.used, ...b.recent, ...b.all].map(rkey));
    if (localRow.value) live.add(rkey(localRow.value));
    const m = new Map([...sel.value].filter(([k]) => live.has(k)));
    if (m.size !== sel.value.size) sel.value = m;
  },
);
function toggle(r: UncRow, on: boolean) {
  const m = new Map(sel.value);
  if (on) m.set(rkey(r), r);
  else m.delete(rkey(r));
  sel.value = m;
}
const picked = computed(() => [...sel.value.values()]);
const pickedIds = computed(() => picked.value.flatMap((r) => r.ids));
const pickedLabel = computed(() => (picked.value.length === 1 ? picked.value[0].short : `${picked.value.length} 个${noun.value}`));
const visible = computed(() => (scrolling.value ? allWindow.value.list : [...usedShown.value, ...recentFit.value]));
const allOn = computed(() => picked.value.length > 0 && visible.value.every((r) => sel.value.has(rkey(r))));
function toggleAll() {
  if (picked.value.length) sel.value = new Map();
  else sel.value = new Map(visible.value.map((r) => [rkey(r), r]));
}
function addPicked() {
  if (!pickedIds.value.length) return;
  emit("add", pickedIds.value, pickedLabel.value);
  sel.value = new Map();
}
function movePicked(ev: MouseEvent) {
  if (!pickedIds.value.length) return;
  emit("moveTo", ev, pickedIds.value, pickedLabel.value);
}
/** The page calls this after a successful move from the footer menu. */
function clearSel() {
  sel.value = new Map();
}
defineExpose({ clearSel });

// ------------------------------------------------------------------ rows
function hintOf(r: UncRow): string {
  if (r === localRow.value) return `${r.ids.length} 个${props.pw}用过`;
  return hintWord(props.kind, r, props.catName, (id) => props.lookup(id).name, narrow.value, props.via.get(r.ids[0]));
}
function dateOf(r: UncRow, dim: boolean): string {
  if (dim) return "近 30 天";
  if (view.value === "all") return lastText(r.last);
  return sinceText(r.first);
}
function timeOf(r: UncRow, dim: boolean): string {
  const v = dim ? r.recent : view.value === "all" ? r.total : r.period;
  return v > 0 ? durShort(v) : "—";
}
function dragStart(r: UncRow, e: DragEvent) {
  const rows = sel.value.has(rkey(r)) ? picked.value : [r];
  const load: DragLoad = { ids: rows.flatMap((x) => x.ids), label: rows.length === 1 ? rows[0].short : `${rows.length} 个${noun.value}` };
  e.dataTransfer?.setData(DRAG_MIME, JSON.stringify(load));
  e.dataTransfer?.setData("text/plain", load.label);
  if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
}
const iconOf = (r: UncRow) => (r === localRow.value ? "" : props.lookup(r.ids[0]).iconFile);
</script>

<template>
  <MCard :desc="`${pw}用过、还没归类的 · 拖过去或勾选`" foot-bar>
    <template #title><span>从未分类里加</span></template>
    <template #tools>
      <Segmented v-model="view" size="sm" :options="options" />
    </template>
    <div class="srch">
      <SearchInput v-model="q" size="sm" width="100%" :placeholder="`搜索未分类的${noun}`" />
    </div>
    <div ref="box" class="rows" :class="{ scroll: scrolling, busy }" @scroll="onScroll">
      <template v-if="scrolling">
        <div :style="{ height: allWindow.list.length * ROW + 'px', position: 'relative' }">
          <div :style="{ transform: `translateY(${allWindow.a * ROW}px)` }">
            <template v-for="r in allWindow.rows" :key="rkey(r)">
              <div
                class="ur"
                :class="{ on: sel.has(rkey(r)) }"
                draggable="true"
                :title="lookup(r.ids[0]).name"
                @dragstart="dragStart(r, $event)"
                @click="emit('open', r.ids[0])"
                @contextmenu.prevent="emit('menu', $event, r.ids[0])"
              >
                <span class="grip"><Icon name="grip" :size="12" /></span>
                <span @click.stop><Checkbox :model-value="sel.has(rkey(r))" @change="(v: boolean) => toggle(r, v)" /></span>
                <AppIcon :file="iconOf(r)" :name="r.name" :size="16" :radius="4" outline />
                <span class="un">{{ r.short }}</span>
                <span class="uh" :class="{ like: !!r.hint.like }">{{ hintOf(r) }}</span>
                <span class="sp" />
                <span class="uf">{{ dateOf(r, false) }}</span>
                <b class="ut">{{ timeOf(r, false) }}</b>
              </div>
            </template>
          </div>
        </div>
        <div v-if="!allWindow.list.length" class="empty">{{ q ? "没有匹配的" : `没有未分类的${noun}` }}</div>
      </template>
      <template v-else>
        <div
          v-if="localRow && !q"
          class="ur"
          :class="{ on: sel.has(rkey(localRow)) }"
          draggable="true"
          @dragstart="dragStart(localRow, $event)"
        >
          <span class="grip"><Icon name="grip" :size="12" /></span>
          <span @click.stop><Checkbox :model-value="sel.has(rkey(localRow))" @change="(v: boolean) => toggle(localRow!, v)" /></span>
          <span class="loc"><Icon name="monitor" :size="12" /></span>
          <span class="un">本机地址</span>
          <span class="uh">{{ hintOf(localRow) }}</span>
          <span class="sp" />
        </div>
        <div
          v-for="r in usedShown"
          :key="rkey(r)"
          class="ur"
          :class="{ on: sel.has(rkey(r)) }"
          draggable="true"
          :title="lookup(r.ids[0]).name"
          @dragstart="dragStart(r, $event)"
          @click="emit('open', r.ids[0])"
          @contextmenu.prevent="emit('menu', $event, r.ids[0])"
        >
          <span class="grip"><Icon name="grip" :size="12" /></span>
          <span @click.stop><Checkbox :model-value="sel.has(rkey(r))" @change="(v: boolean) => toggle(r, v)" /></span>
          <AppIcon :file="iconOf(r)" :name="r.name" :size="16" :radius="4" outline />
          <span class="un">{{ r.short }}</span>
          <span class="uh" :class="{ like: !!r.hint.like }">{{ hintOf(r) }}</span>
          <span class="sp" />
          <span class="uf">{{ dateOf(r, false) }}</span>
          <b class="ut">{{ timeOf(r, false) }}</b>
        </div>
        <button v-if="usedMore > 0" type="button" class="ur more" @click="expanded = true">
          还有 {{ usedMore }} 个 · {{ durShort(usedRows.slice(usedShown.length).reduce((s, r) => s + r.period, 0)) }} ›
        </button>
        <div v-if="!usedRows.length && !localRow" class="empty">{{ q ? "没有匹配的" : `${pw}没有用过未分类的${noun}` }}</div>
        <template v-if="recentFit.length">
          <div class="udiv">{{ pw }}没用，但近 30 天用过</div>
          <div
            v-for="r in recentFit"
            :key="'r' + rkey(r)"
            class="ur dim"
            :class="{ on: sel.has(rkey(r)) }"
            draggable="true"
            :title="lookup(r.ids[0]).name"
            @dragstart="dragStart(r, $event)"
            @click="emit('open', r.ids[0])"
            @contextmenu.prevent="emit('menu', $event, r.ids[0])"
          >
            <span class="grip"><Icon name="grip" :size="12" /></span>
            <span @click.stop><Checkbox :model-value="sel.has(rkey(r))" @change="(v: boolean) => toggle(r, v)" /></span>
            <AppIcon :file="iconOf(r)" :name="r.name" :size="16" :radius="4" outline />
            <span class="un">{{ r.short }}</span>
            <span class="uh">{{ hintOf(r) }}</span>
            <span class="sp" />
            <span class="uf">{{ dateOf(r, true) }}</span>
            <b class="ut">{{ timeOf(r, true) }}</b>
          </div>
        </template>
      </template>
    </div>
    <template #foot>
      <Checkbox :model-value="allOn" :indeterminate="picked.length > 0 && !allOn" @change="toggleAll" />
      <b class="selw">{{ picked.length ? `已选 ${picked.length} 个` : "没选" }}</b>
      <span class="sp" />
      <Button v-if="target" size="sm" variant="primary" icon="arrow-right" :disabled="!picked.length" @click="addPicked">加入 {{ target }}</Button>
      <Button size="sm" icon-right="chevron-down" :disabled="!picked.length" @click="movePicked">移到…</Button>
    </template>
  </MCard>
</template>

<style scoped>
.srch {
  flex: none;
  padding: 4px 12px 4px;
}
.rows {
  flex: 1;
  min-height: 0;
  overflow: hidden;
  padding: 0 6px;
  transition: opacity var(--dur-2, 160ms);
}
.rows.scroll {
  overflow-y: auto;
}
.rows.busy {
  opacity: 0.55;
}
.ur {
  width: 100%;
  height: 28px;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 0 6px;
  border-radius: 6px;
  white-space: nowrap;
  font-size: 12px;
  cursor: pointer;
  text-align: left;
}
.ur:hover {
  background: var(--hover);
}
.ur.on {
  background: color-mix(in oklab, var(--primary) 9%, var(--card));
}
.grip {
  flex: none;
  width: 8px;
  display: grid;
  place-items: center;
  color: var(--muted-foreground);
  opacity: 0.7;
  cursor: grab;
}
.un {
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
  flex: 0 1 auto;
}
.uh {
  font-size: 10.5px;
  color: var(--subtle-foreground);
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
  flex: 0 100 auto;
}
.uh.like {
  color: var(--muted-foreground);
}
.sp {
  flex: 1;
}
.uf {
  flex: none;
  font-size: 11px;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.nar .uf {
  display: none;
}
.ut {
  flex: none;
  width: 44px;
  text-align: right;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.ur.dim .un {
  color: var(--muted-foreground);
  font-weight: 400;
}
.ur.dim .ut {
  color: var(--muted-foreground);
  font-weight: 500;
}
.ur.more {
  color: var(--muted-foreground);
  font-size: 11.5px;
  padding-left: 29px;
}
.loc {
  flex: none;
  width: 16px;
  height: 16px;
  display: grid;
  place-items: center;
  color: var(--muted-foreground);
}
.udiv {
  height: 22px;
  margin-top: 2px;
  display: flex;
  align-items: flex-end;
  padding: 0 6px 3px;
  font-size: 11px;
  color: var(--subtle-foreground);
  border-top: 1px solid var(--border-soft);
}
.empty {
  padding: 18px 6px;
  font-size: 12px;
  color: var(--muted-foreground);
}
.selw {
  font-weight: 600;
}
</style>
