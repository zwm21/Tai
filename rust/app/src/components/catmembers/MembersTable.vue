<script setup lang="ts">
// 成员页中上 · 成员表 (design 16 §8.3, mock p3.py members_cards mcard + gen.py dedupe_members_card).
// Columns: ☐ | 应用 | 本周 | 上周同期 | 近 30 天 | 一共 | 最近用 | 操作; rows 32 px. Same display name (+ 接替 pairs) = one
// row. 刚加入 rows get a green tag + a pale green row until the page is left. Hover shows × (移出 → 未分类, undo toast via
// the page). Below the members: "和成员在同一个程序目录里，可能也是X" (sites: 同一个域名下) with + per row and 全部加入,
// as many rows as the card has room for. Selection turns the footer into 已选 N 个 · 移出 · 移到… · 取消.
// The whole card is a drop target for rows dragged from 从未分类里加.
import { computed, ref, watch } from "vue";
import type { CatalogKind } from "../../lib/api";
import { recentText, type CatWords } from "../../lib/categories";
import { durShort, normText } from "../../lib/catalog";
import { itemColor } from "../../lib/iconColor";
import AppIcon from "../AppIcon.vue";
import Icon from "../Icon.vue";
import { Button, Checkbox, SearchInput } from "../ui";
import { narrow } from "../appdetail/geo";
import { useSize } from "../overview/useSize";
import MCard from "./MCard.vue";
import { DRAG_MIME, prevHeader, type DragLoad, type MRow, type NearRow } from "./members";

const props = defineProps<{
  kind: CatalogKind;
  catName: string;
  rows: MRow[];
  near: NearRow[];
  /** 30 daily seconds per record id (oldest first). */
  sparks: Map<number, number[]>;
  words: CatWords;
  /** Merge keys of rows added on this page visit (刚加入). */
  added: Set<string>;
  /** 未分类 has no 移出 / no candidates. */
  isUnc: boolean;
  busy?: boolean;
}>();
const emit = defineEmits<{
  open: [id: number];
  menu: [ev: MouseEvent, id: number];
  remove: [ids: number[], label: string];
  moveTo: [ev: MouseEvent, ids: number[], label: string];
  add: [ids: number[], label: string];
  drop: [load: DragLoad];
}>();

const noun = computed(() => (props.kind === "app" ? "应用" : "网站"));
const q = ref("");
const shown = computed(() => {
  const t = normText(q.value);
  if (!t) return props.rows;
  return props.rows.filter((r) => normText([r.name, r.sub, ...r.items.map((i) => i.key)].join(" ")).includes(t));
});
const records = computed(() => props.rows.reduce((s, r) => s + r.ids.length, 0));

// ------------------------------------------------------------------ selection
const sel = ref(new Set<string>());
watch(
  () => props.rows.map((r) => r.key).join("|"),
  () => {
    const keys = new Set(props.rows.map((r) => r.key));
    sel.value = new Set([...sel.value].filter((k) => keys.has(k)));
  },
);
function toggle(key: string, on: boolean) {
  const s = new Set(sel.value);
  if (on) s.add(key);
  else s.delete(key);
  sel.value = s;
}
const picked = computed(() => props.rows.filter((r) => sel.value.has(r.key)));
const pickedIds = computed(() => picked.value.flatMap((r) => r.ids));
const pickedLabel = computed(() => (picked.value.length === 1 ? picked.value[0].short : `${picked.value.length} 个${noun.value}`));
const pickedSecs = computed(() => picked.value.reduce((s, r) => s + r.period, 0));
const allOn = computed(() => shown.value.length > 0 && shown.value.every((r) => sel.value.has(r.key)));
const someOn = computed(() => !allOn.value && shown.value.some((r) => sel.value.has(r.key)));
function toggleAll() {
  sel.value = allOn.value ? new Set() : new Set(shown.value.map((r) => r.key));
}
function clearSel() {
  sel.value = new Set();
}
function removePicked() {
  emit("remove", pickedIds.value, pickedLabel.value);
  clearSel();
}
function movePicked(ev: MouseEvent) {
  emit("moveTo", ev, pickedIds.value, pickedLabel.value);
}

// ------------------------------------------------------------------ sparks
const SPW = computed(() => (narrow.value ? 50 : 72));
const SPS = computed(() => SPW.value / 30);
const sparkSum = (r: MRow) => {
  const out: number[] = Array(30).fill(0);
  for (const id of r.ids) {
    const s = props.sparks.get(id);
    if (s) s.forEach((v, i) => (out[i] += v));
  }
  return out;
};
/** Daily maximum over every member (the shared scale); the bars themselves are built only for rows on screen. */
const sparkMax = computed(() => {
  let m = 1;
  for (const r of props.rows) for (const v of sparkSum(r)) if (v > m) m = v;
  return m;
});
const sparkOf = sparkSum;
const colorOf = (r: { iconFile: string; name: string }, i: number) => itemColor(r.iconFile, null, i, r.name);

// ------------------------------------------------------------------ near rows: as many as fit
const body = ref<HTMLElement>();
const { h: bodyH } = useSize(body);
const ROW = 32;
const nearRoom = computed(() => {
  if (props.isUnc || !props.near.length || q.value) return 0;
  const left = bodyH.value - ROW * shown.value.length - 28;
  return Math.max(0, Math.floor(left / ROW));
});
const nearShown = computed(() => props.near.slice(0, nearRoom.value));
/** Only 未分类 candidates: a near row already filed elsewhere is never pulled over by 全部加入. */
const nearFree = computed(() => nearShown.value.filter((n) => n.catId === 0));

// ------------------------------------------------------------------ windowed rows (the site 未分类 page has ~4.6k)
const top = ref(0);
const OVER = 8;
const win = computed(() => {
  const n = shown.value.length;
  const a = Math.max(0, Math.floor(top.value / ROW) - OVER);
  const b = Math.min(n, Math.ceil((top.value + Math.max(bodyH.value, 400)) / ROW) + OVER);
  return { a, b, rows: shown.value.slice(a, b), before: a * ROW, after: (n - b) * ROW };
});
function onScroll(e: Event) {
  top.value = (e.target as HTMLElement).scrollTop;
}
watch(q, () => {
  top.value = 0;
  if (body.value) body.value.scrollTop = 0;
});
const nearTitle = computed(() =>
  props.kind === "app" ? `和成员在同一个程序目录里，可能也是${props.catName}` : `和成员在同一个域名下，可能也是${props.catName}`,
);
function addAll() {
  const xs = nearFree.value;
  if (!xs.length) return;
  emit("add", xs.flatMap((n) => n.ids), xs.length === 1 ? xs[0].short : `${xs.length} 个${noun.value}`);
}

// ------------------------------------------------------------------ drop target
const over = ref(0);
function hasLoad(e: DragEvent) {
  return !!e.dataTransfer?.types.includes(DRAG_MIME);
}
function onEnter(e: DragEvent) {
  if (!hasLoad(e) || props.isUnc) return;
  e.preventDefault();
  over.value++;
}
function onOver(e: DragEvent) {
  if (!hasLoad(e) || props.isUnc) return;
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
}
function onLeave() {
  over.value = Math.max(0, over.value - 1);
}
function onDrop(e: DragEvent) {
  over.value = 0;
  const raw = e.dataTransfer?.getData(DRAG_MIME);
  if (!raw || props.isUnc) return;
  e.preventDefault();
  try {
    const load = JSON.parse(raw) as DragLoad;
    if (Array.isArray(load.ids) && load.ids.length) emit("drop", load);
  } catch {
    /* foreign payload */
  }
}

const colTpl = computed(() =>
  narrow.value ? "18px minmax(96px,1fr) 46px 46px 50px 42px 40px 20px" : "18px minmax(160px,1fr) 56px 64px 80px 56px 56px 24px",
);
</script>

<template>
  <div class="dz" @dragenter="onEnter" @dragover="onOver" @dragleave="onLeave" @drop="onDrop">
    <MCard :desc="`同名的合成一行 · ${words.pw}用过的在前，没用的也都列着`" :drop="over > 0" :foot-bar="picked.length > 0">
      <template #title>
        <span>成员</span><span class="cnt">{{ records }}</span>
      </template>
      <template #tools>
        <SearchInput v-model="q" size="sm" :width="narrow ? 120 : 150" placeholder="搜成员" />
      </template>

      <div class="th" :style="{ gridTemplateColumns: colTpl }">
        <div class="c"><Checkbox :model-value="allOn" :indeterminate="someOn" @change="toggleAll" /></div>
        <div class="c">{{ noun }}</div>
        <div class="c r">{{ words.pw }}</div>
        <div class="c r">{{ prevHeader(words.prev) }}</div>
        <div class="c">近 30 天</div>
        <div class="c r">一共</div>
        <div class="c">最近用</div>
        <div class="c" />
      </div>
      <div ref="body" class="rows" :class="{ busy }" @scroll.passive="onScroll">
        <div v-if="win.before" :style="{ height: win.before + 'px' }" />
        <div
          v-for="(r, j) in win.rows"
          :key="r.key"
          class="tr"
          :class="{ on: sel.has(r.key), idle: r.period <= 0, new: added.has(r.key) }"
          :style="{ gridTemplateColumns: colTpl }"
          :title="r.ids.length > 1 ? r.items.map((x) => x.name + (x.sub ? ' · ' + x.sub : '')).join('\n') : r.name"
          @click="emit('open', r.ids[0])"
          @contextmenu.prevent="emit('menu', $event, r.ids[0])"
        >
          <div class="c" @click.stop><Checkbox :model-value="sel.has(r.key)" @change="(v: boolean) => toggle(r.key, v)" /></div>
          <div class="c nmc">
            <AppIcon :file="r.iconFile" :name="r.name" :size="16" :radius="4" outline />
            <span class="nm">{{ r.short }}</span>
            <span v-if="r.sub" class="sub">{{ r.sub }}</span>
            <span v-if="added.has(r.key)" class="tagn">刚加入</span>
          </div>
          <div class="c r"><b v-if="r.period > 0">{{ durShort(r.period) }}</b><span v-else class="mu">—</span></div>
          <div class="c r mu">{{ r.prev > 0 ? durShort(r.prev) : "—" }}</div>
          <div class="c">
            <svg :width="SPW" height="16" class="spk">
              <template v-for="(v, k) in sparkOf(r)" :key="k">
                <rect
                  :x="k * SPS"
                  :y="v > 0 ? 16 - Math.max(1.2, (15 * v) / sparkMax) : 15"
                  :width="SPS * 0.66"
                  :height="v > 0 ? Math.max(1.2, (15 * v) / sparkMax) : 1"
                  :fill="colorOf(r, win.a + j)"
                  :opacity="v > 0 ? 1 : 0.25"
                />
              </template>
            </svg>
          </div>
          <div class="c r">{{ r.total > 0 ? durShort(r.total) : "—" }}</div>
          <div class="c mu">{{ recentText(r.lastDay) }}</div>
          <div class="c">
            <button v-if="!isUnc" type="button" class="ib x" title="移出（回到未分类）" @click.stop="emit('remove', r.ids, r.short)">
              <Icon name="x" :size="12" />
            </button>
          </div>
        </div>
        <div v-if="win.after" :style="{ height: win.after + 'px' }" />
        <div v-if="!shown.length" class="empty">{{ q ? "没有匹配的成员" : `这个分类还没有${noun}` }}</div>

        <template v-if="nearShown.length">
          <div class="div">
            <span class="truncate">{{ nearTitle }}</span>
            <span class="sp" />
            <button v-if="nearFree.length" type="button" class="lnk" @click="addAll">全部加入</button>
          </div>
          <div
            v-for="n in nearShown"
            :key="n.key"
            class="tr cand"
            :style="{ gridTemplateColumns: colTpl }"
            :title="n.name"
            @click="emit('open', n.ids[0])"
            @contextmenu.prevent="emit('menu', $event, n.ids[0])"
          >
            <div class="c" />
            <div class="c nmc">
              <AppIcon :file="n.iconFile" :name="n.name" :size="16" :radius="4" outline />
              <span class="nm">{{ n.short }}</span>
              <span class="sub">{{ n.sub }}</span>
            </div>
            <div class="c r mu">{{ n.period > 0 ? durShort(n.period) : "—" }}</div>
            <div class="c r mu">{{ n.prev > 0 ? durShort(n.prev) : "—" }}</div>
            <div class="c" />
            <div class="c r mu">{{ n.total > 0 ? durShort(n.total) : "—" }}</div>
            <div class="c mu">{{ recentText(n.lastDay) }}</div>
            <div class="c">
              <button type="button" class="ib add" :title="`加入${catName}`" @click.stop="emit('add', n.ids, n.short)"><Icon name="plus" :size="12" /></button>
            </div>
          </div>
        </template>
      </div>

      <template #foot>
        <template v-if="picked.length">
          <b>已选 {{ picked.length }} 个</b>
          <span class="mu">{{ pickedSecs > 0 ? durShort(pickedSecs) : "" }}</span>
          <span class="sp" />
          <Button v-if="!isUnc" size="sm" @click="removePicked">移出</Button>
          <Button size="sm" icon-right="chevron-down" @click="movePicked">移到…</Button>
          <Button size="sm" variant="ghost" @click="clearSel">取消</Button>
        </template>
        <span v-else class="truncate">
          点一行看详情 · 勾选后可以{{ isUnc ? "" : "移出或" }}移到别的分类<template v-if="!isUnc"> · 把右边的{{ noun }}拖进来就加入</template>
        </span>
      </template>
    </MCard>
  </div>
</template>

<style scoped>
.dz {
  height: 100%;
  min-height: 0;
}
.cnt {
  font-weight: 500;
  font-size: 12px;
  color: var(--muted-foreground);
}
.th,
.tr {
  display: grid;
  column-gap: 8px;
  align-items: center;
  padding: 0 12px;
}
.th {
  flex: none;
  height: 28px;
  margin: 0 6px;
  padding: 0 6px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border);
  white-space: nowrap;
}
.c {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.r {
  text-align: right;
}
.rows {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 0 6px;
  transition: opacity var(--dur-2, 160ms);
}
.rows.busy {
  opacity: 0.55;
}
.tr {
  height: 32px;
  padding: 0 6px;
  border-radius: 6px;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  cursor: pointer;
}
.tr:hover {
  background: var(--hover);
}
.tr.on {
  background: var(--muted);
}
.tr.new {
  background: color-mix(in oklab, var(--success) 9%, var(--card));
}
.tr b {
  font-weight: 600;
}
.nmc {
  display: flex;
  align-items: center;
  gap: 8px;
}
.nm {
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  flex: none;
  max-width: 60%;
}
.tr.idle .nm,
.tr.cand .nm {
  color: var(--muted-foreground);
  font-weight: 400;
}
.sub {
  font-size: 11px;
  color: var(--subtle-foreground);
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}
.tagn {
  flex: none;
  font-size: 10.5px;
  color: var(--success);
  box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--success) 40%, transparent);
  border-radius: 4px;
  padding: 0 5px;
  line-height: 16px;
}
.mu {
  color: var(--muted-foreground);
}
.spk {
  display: block;
}
.ib {
  width: 20px;
  height: 20px;
  border-radius: 5px;
  display: grid;
  place-items: center;
  color: var(--foreground);
  background: var(--card);
  box-shadow: inset 0 0 0 1px var(--border);
}
.ib.x {
  opacity: 0;
}
.tr:hover .ib.x,
.ib.x:focus-visible {
  opacity: 1;
}
.ib:hover {
  background: var(--muted);
}
.tr :deep(.ui-cb) {
  opacity: 0.4;
}
.tr:hover :deep(.ui-cb),
.tr.on :deep(.ui-cb) {
  opacity: 1;
}
.div {
  height: 28px;
  display: flex;
  align-items: flex-end;
  gap: 8px;
  padding: 0 6px 6px;
  margin-top: 4px;
  font-size: 11px;
  color: var(--subtle-foreground);
  border-top: 1px solid var(--border-soft);
  white-space: nowrap;
}
.sp {
  flex: 1;
}
.lnk {
  flex: none;
  font-size: 11px;
  font-weight: 600;
  color: var(--foreground);
  text-decoration: underline;
  text-underline-offset: 3px;
  text-decoration-color: var(--subtle-foreground);
}
.empty {
  padding: 18px 6px;
  font-size: 12px;
  color: var(--muted-foreground);
}
</style>
