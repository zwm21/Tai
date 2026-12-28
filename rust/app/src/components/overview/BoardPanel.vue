<script setup lang="ts">
// The panel beside the overview: ready cards drawn with the user's own records, or the parts of the card that is edited.
// Every change is on the card at once.
import { computed } from "vue";
import { t as tx } from "../../i18n";
import Icon from "../Icon.vue";
import { Button, IconButton, Input, Select, Switch } from "../ui";
import type { BlockId, Board } from "./board";
import type { CRange } from "./data";
import OnlyPicker from "./OnlyPicker.vue";
import { autoTitle, BLANK, canPrev, DIMS, dimName, dimsFor, fitting, formName, formsFor, isCount, isTime, isWeb, measureName, MEASURES, mend, RANGES, rangeName, READY, type Datum, type Dim, type Form, type Measure, type Recipe } from "./recipe";
import RecipeCard from "./RecipeCard.vue";

const props = defineProps<{ board: Board; page: CRange; web: boolean; name: (id: string) => string }>();
const b = props.board;
const id = computed(() => (b.panel.value && b.panel.value !== "add" ? b.panel.value.id : null));
const r = computed<Recipe | null>(() => (id.value ? (b.recipeOf(id.value) ?? null) : null));
const pageDays = computed(() => props.page.elapsed.length);
/** Changes nothing else: the page can just have too few days for the card. */
const only = (p: Partial<Recipe>) => id.value && r.value && b.edit(id.value, { ...r.value, ...p });
const set = (p: Partial<Recipe>) => id.value && r.value && b.edit(id.value, mend({ ...r.value, ...p }, pageDays.value));

const measures = computed(() => MEASURES.filter((m) => props.web || !isWeb(m)));
const ready = computed(() => READY.filter((x) => props.web || !x.data.some((d) => isWeb(d.m))));
const m0 = computed(() => r.value!.data[0].m);
const byOpts = computed(() => (r.value!.data.length > 1 ? DIMS.filter(isTime) : dimsFor(m0.value)).map((d) => ({ value: d, label: d === "none" ? tx("bd.by.sum") : dimName(d, m0.value) })));
const splitOpts = computed(() => dimsFor(m0.value).filter((d) => d !== r.value!.by).map((d) => ({ value: d, label: dimName(d, m0.value) })));
const rangeOpts = computed(() => RANGES.map((x) => ({ value: x, label: rangeName(x) })));
/** What the card shows on this page. */
const drawn = computed(() => fitting(r.value!, pageDays.value));
const forms = computed(() => (r.value ? formsFor(r.value, r.value.range === "page" ? pageDays.value : r.value.range) : []));
/** Entries of the largest list, when the list can be longer than what is shown. */
const long = computed(() => ["item", "cat"].includes(r.value!.by) && drawn.value.form !== "donut");
const TOPS = [0, 5, 10, 20, 50];
const canAvg = computed(() => !r.value!.data.some((d) => isCount(d.m)) && r.value!.by !== "day" && r.value!.split !== "day" && (r.value!.range === "page" ? pageDays.value : r.value!.range) > 1);

function setDatum(i: number, d: Partial<Datum>) {
  const data = r.value!.data.map((x, k) => (k === i ? { ...x, ...d } : x));
  // categories, apps and websites are different lists
  if (d.m && isWeb(d.m) !== isWeb(r.value!.data[i].m)) data[i] = { m: d.m };
  (d.m ? set : only)({ data });
}
function addDatum() {
  const used = r.value!.data.map((d) => d.m);
  set({ data: [...r.value!.data, { m: measures.value.find((m) => !used.includes(m)) ?? "app" }] });
}
function create() {
  b.panel.value = { id: b.insert(BLANK) };
}
let down = { x: 0, y: 0 };
function press(e: PointerEvent, x: Recipe | BlockId) {
  down = { x: e.clientX, y: e.clientY };
  b.carry(e, typeof x === "string" ? props.name(x) : autoTitle(x), null, (at) => b.insert(x, at));
}
function pick(e: MouseEvent, x: Recipe | BlockId) {
  if (e.detail === 0 || Math.hypot(e.clientX - down.x, e.clientY - down.y) < 4) b.insert(x);
}
</script>

<template>
  <aside class="bp" :aria-label="tx('ov.edit')">
    <header>
      <IconButton v-if="r" icon="left" size="sm" :title="tx('bd.add')" @click="b.panel.value = 'add'" />
      <strong>{{ tx(r ? "bd.edit" : "bd.add") }}</strong>
      <IconButton icon="close" size="sm" :title="tx('common.close')" @click="b.panel.value = null" />
    </header>

    <div v-if="r" class="bd">
      <Input :model-value="r.title ?? ''" size="sm" :placeholder="autoTitle(r)" :maxlength="40" :aria-label="tx('bd.name')" @update:model-value="(v: string | number) => only({ title: String(v) || undefined })" />

      <div class="fs">
        <span class="lb">{{ tx("bd.f.what") }}</span>
        <div class="col">
          <div v-for="(d, i) in r.data" :key="i" class="dt">
            <Select size="sm" width="100%" :model-value="d.m" :options="measures.map((m) => ({ value: m, label: measureName(m) }))" @change="(m: Measure) => setDatum(i, { m })" />
            <OnlyPicker :datum="d" :end="page.refDay" @change="(x) => setDatum(i, x)" />
            <IconButton v-if="r.data.length > 1" icon="close" size="sm" :title="tx('common.delete')" @click="set({ data: r.data.filter((_, k) => k !== i) })" />
          </div>
          <button v-if="r.data.length < 4" type="button" class="more" @click="addDatum"><Icon name="plus" :size="12" />{{ tx("bd.f.more") }}</button>
        </div>

        <span class="lb">{{ tx("bd.f.by") }}</span>
        <Select size="sm" width="100%" :model-value="r.by" :options="byOpts" @change="(by: Dim) => set({ by })" />
        <template v-if="r.by !== 'none' && r.data.length === 1">
          <span class="lb">{{ tx("bd.f.split") }}</span>
          <Select size="sm" width="100%" :model-value="r.split" :options="splitOpts" @change="(split: Dim) => set({ split })" />
        </template>
        <span class="lb">{{ tx("bd.f.range") }}</span>
        <Select size="sm" width="100%" :model-value="r.range" :options="rangeOpts" @update:model-value="(range: any) => set({ range })" />
        <template v-if="long">
          <span class="lb">{{ tx("bd.f.top") }}</span>
          <Select size="sm" width="100%" :model-value="r.top ?? 0" :options="TOPS.map((n) => ({ value: n, label: n ? tx('bd.top', { n }) : tx('bd.top.auto') }))" @change="(n: number) => only({ top: n || undefined })" />
        </template>
        <template v-if="canAvg">
          <span class="lb">{{ tx("bd.avg") }}</span>
          <span class="sw"><Switch size="sm" :model-value="!!r.avg" @change="(v: boolean) => only({ avg: v || undefined })" /></span>
        </template>
        <template v-if="canPrev(drawn)">
          <span class="lb">{{ tx("bd.prev") }}</span>
          <span class="sw"><Switch size="sm" :model-value="!!r.prev" @change="(v: boolean) => only({ prev: v || undefined })" /></span>
        </template>
      </div>

      <div class="gl">
        <button v-for="f in forms" :key="f" type="button" class="pv" :class="{ on: drawn.form === f }" :aria-pressed="drawn.form === f" @click="only({ form: f as Form })">
          <span class="pic" inert><RecipeCard bare :recipe="{ ...r, form: f }" :page="page" /></span>
          <span class="nm">{{ formName(f) }}</span>
        </button>
      </div>
    </div>

    <div v-else class="bd">
      <Button block variant="primary" @click="create"><Icon name="plus" :size="14" />{{ tx("bd.own") }}</Button>
      <div v-if="b.gone.value.length" class="gone">
        <button v-for="x in b.gone.value" :key="x" type="button" @pointerdown="press($event, x)" @click="pick($event, x)"><Icon name="plus" :size="11" />{{ name(x) }}</button>
      </div>
      <div class="gl">
        <button v-for="(x, i) in ready" :key="i" type="button" class="pv add" @pointerdown="press($event, x)" @click="pick($event, x)">
          <span class="pic" inert><RecipeCard bare :recipe="x" :page="page" /></span>
          <span class="nm">{{ autoTitle(x) }}</span>
        </button>
      </div>
    </div>

    <footer>
      <template v-if="id">
        <Button size="sm" variant="ghost" @click="b.copy(id)">{{ tx("common.copy") }}</Button>
        <Button size="sm" variant="ghost" @click="b.del(id)">{{ tx("common.delete") }}</Button>
      </template>
      <Button v-else size="sm" variant="ghost" :disabled="!b.custom.value" @click="b.reset()">{{ tx("ov.edit.reset") }}</Button>
      <Button class="end" size="sm" variant="outline" :disabled="!b.steps.value" title="Ctrl Z" @click="b.undo()">{{ tx("common.undo") }}</Button>
    </footer>
  </aside>
</template>

<style scoped>
.bp {
  flex: none;
  width: 316px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-left: 1px solid var(--border);
  background: var(--card);
}
header,
footer {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 44px;
  padding: 0 10px 0 14px;
}
footer {
  padding: 0 14px 0 8px;
  border-top: 1px solid var(--border);
}
.end {
  margin-left: auto;
}
strong {
  flex: 1;
  font-size: 13px;
  font-weight: var(--fw-semibold);
}
.bd {
  flex: 1;
  min-height: 0;
  overflow: hidden auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 2px 14px 14px;
}
.bd > * {
  flex: none;
}
.fs {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: 8px 12px;
  align-items: center;
}
.lb {
  font-size: 12px;
  line-height: 28px;
  color: var(--muted-foreground);
  align-self: start;
}
.col {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}
.dt {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.dt > * {
  flex: 1 1 0;
  min-width: 0;
}
.dt > :last-child:not(:nth-child(2)) {
  flex: none;
}
.sw {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  height: 28px;
}
.more {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  align-self: flex-start;
  height: 24px;
  font-size: 12px;
  color: var(--muted-foreground);
}
.more:hover {
  color: var(--foreground);
}
.gl {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.pv {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
  padding: 8px 8px 6px;
  border: 1px solid var(--border);
  border-radius: 8px;
  text-align: left;
  touch-action: none;
}
.pv:hover {
  border-color: var(--input-strong);
}
.pv.on {
  border-color: var(--primary);
}
.pv:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 1px;
}
.add {
  cursor: grab;
}
.pic :deep(.tb) {
  overflow: hidden;
}
.pic :deep(.tb .nm) {
  min-width: 56px;
  max-width: 56px;
}
.pic {
  display: flex;
  height: 76px;
  min-width: 0;
  overflow: hidden;
  pointer-events: none;
}
.nm {
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
.on .nm {
  color: var(--foreground);
  font-weight: 500;
}
.gone {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.gone button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 6px;
  font-size: 12px;
  cursor: grab;
  touch-action: none;
}
.gone button:hover {
  border-color: var(--input-strong);
}
</style>
