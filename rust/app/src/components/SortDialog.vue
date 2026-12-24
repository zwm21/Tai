<script setup lang="ts">
// 整理未分类: what the category library proposes for everything without a category. Left the categories with the number
// and the time that would go into them, right the items of one: untick, or pick another category. What the library is not
// sure of is not ticked. Nothing is written before the button. Mounted in App.vue while lib/sorting.ts `sortReq` is set;
// opened by the switch for new items it also offers to leave everything as it is and begin with new ones.
import { computed, onMounted, ref, shallowRef } from "vue";
import { t as tx, tn } from "../i18n";
import { api, type SortGoal, type SortItem, type SortLook, type SortOptions, type SortPick, type SortPlan } from "../lib/api";
import { normalizeColor } from "../lib/charts";
import { lastChoice, loadBatches, sortReq, undoBatch, whyText } from "../lib/sorting";
import { fail, state, toast, toastUndo } from "../lib/store";
import { dur } from "../lib/time";
import AppIcon from "./AppIcon.vue";
import CatIcon from "./categories/CatIcon.vue";
import VirtualList from "./categories/VirtualList.vue";
import Icon from "./Icon.vue";
import { Button, Checkbox, Dialog, Popover, Segmented, Select, Skeleton, type SegOption, type SelectOption } from "./ui";

const forSwitch = sortReq.value?.forSwitch ?? false;
const open = ref(true);
const choice = ref(lastChoice());
const options = shallowRef<SortOptions | null>(null);
const plan = shallowRef<SortPlan | null>(null);
const loading = ref(true);
const busy = ref<"" | "sort" | "switch">("");

// ------------------------------------------------------------------ the plan
let calls = 0;
async function load() {
  const mine = ++calls;
  loading.value = true;
  try {
    const p = await api.sortPlan(choice.value);
    if (mine === calls) plan.value = p;
  } catch (e) {
    if (mine === calls) fail(e);
  } finally {
    if (mine === calls) loading.value = false;
  }
}
onMounted(async () => {
  try {
    options.value = await api.sortOptions();
    if (!options.value.sets.some((s) => s.id === choice.value.set)) choice.value.set = options.value.sets[0].id;
  } catch (e) {
    fail(e);
  }
  await load();
});
const sets = computed<SegOption[]>(() => (options.value?.sets ?? []).map((s) => ({ value: s.id, label: s.name, count: s.categories.length })));
const set = computed({
  get: () => choice.value.set,
  set: (v) => {
    choice.value.set = v;
    void load();
  },
});
function setOwn(id: string, on: boolean) {
  choice.value.own = on ? [...choice.value.own, id] : choice.value.own.filter((x) => x !== id);
  void load();
}

// ------------------------------------------------------------------ what the user has changed in it
const keyOf = (i: SortItem) => `${i.kind}${i.id}`;
/** Ticked or not, where it differs from the plan. */
const ticks = ref(new Map<string, boolean>());
/** Another category than the one of the plan. */
const goals = ref(new Map<string, SortGoal>());
const ownCats = (kind: SortItem["kind"]) => (kind === "app" ? state.categories : state.webCategories);
/** A goal of before that this plan does not have falls back to the plan. */
function goalOf(i: SortItem): SortGoal {
  const g = goals.value.get(keyOf(i));
  if (!g) return i.goal;
  const there = g.key ? plan.value?.targets.some((x) => x.key === g.key) : ownCats(i.kind).some((c) => c.id === g.category);
  return there ? g : i.goal;
}
const ticked = (i: SortItem) => ticks.value.get(keyOf(i)) ?? i.sure;
function tick(items: SortItem[], on: boolean) {
  const m = new Map(ticks.value);
  for (const i of items) m.set(keyOf(i), on);
  ticks.value = m;
}

// ------------------------------------------------------------------ groups
interface Group {
  key: string;
  look: SortLook;
  /** It is made when something goes into it. */
  isNew: boolean;
  /** Sure ones first, most time first. */
  items: SortItem[];
  on: SortItem[];
  secs: number;
}
const targetOf = (kind: SortItem["kind"], g: SortGoal) =>
  plan.value?.targets.find((x) => (g.key ? x.key === g.key : x[kind].id === g.category));
/** Apps and websites of one target are together, also when a rule names its category. */
const groupKey = (i: SortItem) => {
  const g = goalOf(i);
  const target = targetOf(i.kind, g);
  return target ? `t:${target.key}` : `${i.kind}:${g.category}`;
};
function lookOf(i: SortItem): SortLook {
  const g = goalOf(i);
  const c = targetOf(i.kind, g)?.[i.kind] ?? ownCats(i.kind).find((x) => x.id === g.category);
  return c ?? { id: 0, name: tx("cat.uncategorized"), color: "", iconFile: "" };
}
const groups = computed<Group[]>(() => {
  const by = new Map<string, SortItem[]>();
  for (const i of plan.value?.items ?? []) {
    const k = groupKey(i);
    const v = by.get(k);
    if (v) v.push(i);
    else by.set(k, [i]);
  }
  return [...by]
    .map(([key, items]) => {
      const on = items.filter(ticked);
      const from = on.length ? on : items;
      const lead = from.find((i) => i.kind === "app") ?? from[0];
      const target = key.startsWith("t:") ? plan.value?.targets.find((x) => `t:${x.key}` === key) : undefined;
      const isNew = !!target && (from.some((i) => !target[i.kind].id) || (choice.value.countSites && !target.app.id));
      const sorted = [...items].sort((a, b) => Number(b.sure) - Number(a.sure));
      return { key, look: lookOf(lead), isNew, items: sorted, on, secs: on.reduce((s, i) => s + i.seconds, 0) };
    })
    .sort((a, b) => b.secs - a.secs || b.items.length - a.items.length);
});
const picked = ref("");
const group = computed(() => groups.value.find((g) => g.key === picked.value) ?? groups.value[0]);
interface Line {
  key: string;
  item?: SortItem;
}
const lines = computed<Line[]>(() => {
  const items = group.value?.items ?? [];
  const firstUnsure = items.findIndex((i) => !i.sure);
  const v: Line[] = items.map((item) => ({ key: keyOf(item), item }));
  if (firstUnsure >= 0) v.splice(firstUnsure, 0, { key: "unsure" });
  return v;
});

// ------------------------------------------------------------------ another category for one item
const catOptions = computed(() => {
  const of = (kind: SortItem["kind"]): SelectOption<string>[] => {
    const targets = plan.value?.targets ?? [];
    const used = new Set(targets.map((x) => x[kind].id));
    return [
      ...targets.map((x) => ({
        value: `k:${x.key}`,
        label: x[kind].name,
        color: normalizeColor(x[kind].color),
        description: x[kind].id ? undefined : tx("sort.new"),
      })),
      ...ownCats(kind)
        .filter((c) => !used.has(c.id))
        .map((c) => ({ value: `c:${c.id}`, label: c.name, color: normalizeColor(c.color) || "var(--chart-uncategorized)" })),
    ];
  };
  return { app: of("app"), site: of("site") };
});
function catValue(i: SortItem): string {
  const g = goalOf(i);
  const target = targetOf(i.kind, g);
  return target ? `k:${target.key}` : `c:${g.category}`;
}
function setCat(i: SortItem, v: string) {
  const goal: SortGoal = v.startsWith("k:") ? { key: v.slice(2), category: 0 } : { key: "", category: Number(v.slice(2)) };
  goals.value = new Map(goals.value).set(keyOf(i), goal);
  tick([i], true);
}

// ------------------------------------------------------------------ apply
const chosen = computed(() => groups.value.flatMap((g) => g.on));
const secs = computed(() => chosen.value.reduce((s, i) => s + i.seconds, 0));
const newCats = computed(() => groups.value.filter((g) => g.on.length && g.isNew).length);
const unknown = computed(() => (plan.value ? plan.value.unknownApps + plan.value.unknownSites : 0));
const summary = computed(() => {
  const n = chosen.value.length;
  if (!n) return tx("sort.sum.none");
  return [tn("sort.sum", n, { dur: dur(secs.value) }), newCats.value ? tn("sort.sum.new", newCats.value) : ""].filter(Boolean).join(tx("common.clauseSep"));
});
async function turnOn() {
  const s = await api.setSorting(true, choice.value);
  if (state.config) state.config.Sorting = s;
}
async function sort() {
  busy.value = "sort";
  try {
    const picks: SortPick[] = chosen.value.map((i) => {
      const goal = goalOf(i);
      const same = goal.key === i.goal.key && goal.category === i.goal.category;
      return { kind: i.kind, id: i.id, name: i.about, goal, class: i.class, reason: i.reason, byHand: !same };
    });
    const r = picks.length ? await api.sortApply(choice.value, picks) : null;
    if (forSwitch) await turnOn();
    open.value = false;
    void loadBatches();
    const text = [r?.items ? tn("sort.done", r.items) : "", r?.skipped ? tn("sort.done.skipped", r.skipped) : "", forSwitch ? tx("sort.auto.on") : ""];
    const all = text.filter(Boolean).join(tx("common.clauseSep"));
    if (r?.batch) toastUndo(all, () => undoBatch(r.batch));
    else toast(all || tx("sort.done.nothing"));
  } catch (e) {
    fail(e);
  } finally {
    busy.value = "";
  }
}
async function onlyNew() {
  busy.value = "switch";
  try {
    await turnOn();
    toast(tx("sort.auto.on"));
    open.value = false;
  } catch (e) {
    fail(e);
  } finally {
    busy.value = "";
  }
}
function onClosed() {
  // let the leave transition play before App.vue unmounts us
  setTimeout(() => (sortReq.value = null), 140);
}
</script>

<template>
  <Dialog
    v-model:open="open"
    :title="tx(forSwitch ? 'sort.auto' : 'sort.title')"
    :description="tx(forSwitch ? 'sort.auto.lead' : 'sort.lead')"
    :width="744"
    :busy="!!busy"
    :close-on-mask="false"
    @close="onClosed"
  >
    <div class="opts">
      <span class="ol">{{ tx("sort.set") }}</span>
      <Segmented v-if="sets.length" v-model="set" :options="sets" size="sm" />
      <Popover align="end" padding="md">
        <template #trigger="{ toggle }">
          <Button size="sm" icon-right="down" @click="toggle">
            {{ choice.own.length ? tx("sort.own.n", { n: choice.own.length }) : tx("sort.own") }}
          </Button>
        </template>
        <div class="own">
          <p>{{ tx("sort.own.d") }}</p>
          <Checkbox v-for="o in options?.own ?? []" :key="o.id" :model-value="choice.own.includes(o.id)" @update:model-value="setOwn(o.id, $event)">{{ o.name }}</Checkbox>
        </div>
      </Popover>
    </div>

    <div class="cols">
      <template v-if="!plan">
        <Skeleton v-if="loading" class="wait" :radius="6" />
        <div v-else class="none">{{ tx("common.loadFailed") }}</div>
      </template>
      <div v-else-if="!groups.length" class="none">
        <Icon name="check-circle" :size="20" />
        <span>{{ tx("sort.none") }}</span>
      </div>
      <template v-else>
        <div class="cats" :class="{ dim: loading }">
          <div v-for="g in groups" :key="g.key" class="cat" :class="{ on: g === group, off: !g.on.length }" @click="picked = g.key">
            <span @click.stop>
              <Checkbox :model-value="g.on.length === g.items.length" :indeterminate="g.on.length > 0 && g.on.length < g.items.length" @update:model-value="tick(g.items, $event)" />
            </span>
            <CatIcon :id="g.look.id || -1" :icon-file="g.look.iconFile" :color="normalizeColor(g.look.color)" :size="16" />
            <button type="button" class="cn" :title="g.look.name">
              <span class="truncate">{{ g.look.name }}</span>
              <span v-if="g.isNew" class="new">{{ tx("sort.new") }}</span>
            </button>
            <span class="cs">
              <b>{{ g.on.length === g.items.length ? g.on.length : `${g.on.length}/${g.items.length}` }}</b>
              <span>{{ dur(g.secs, true) }}</span>
            </span>
          </div>
        </div>
        <VirtualList :key="group.key" class="items" :class="{ dim: loading }" :items="lines" :row-height="40" :item-key="(l: Line) => l.key">
          <template #default="{ item: l }">
            <div v-if="!l.item" class="unsure">{{ tx("sort.unsure") }}</div>
            <div v-else class="it" :class="{ off: !ticked(l.item) }">
              <Checkbox :model-value="ticked(l.item)" @update:model-value="tick([l.item], $event)" />
              <AppIcon :file="l.item.iconFile" :name="l.item.name" :size="20" :radius="l.item.kind === 'site' ? 10 : 4" outline />
              <span class="tx">
                <span class="nm truncate" :title="l.item.name">{{ l.item.name }}</span>
                <span class="sb truncate" :title="`${l.item.about}\n${whyText(l.item.reason)}`">{{ l.item.about }} · {{ whyText(l.item.reason) }}</span>
              </span>
              <span class="tt">{{ dur(l.item.seconds, true) }}</span>
              <Select
                :model-value="catValue(l.item)"
                :options="catOptions[l.item.kind]"
                size="sm"
                :width="132"
                placement="bottom-end"
                searchable
                @update:model-value="setCat(l.item, String($event))"
              />
            </div>
          </template>
        </VirtualList>
      </template>
    </div>

    <Checkbox v-model="choice.countSites" class="share">
      <span>{{ tx("sort.share") }}</span>
      <span class="sd">{{ tx("sort.share.d") }}</span>
    </Checkbox>
    <div class="sum">
      <b v-if="plan && !loading">{{ summary }}</b>
      <p>{{ tx("sort.note") }}<template v-if="unknown">{{ tn("sort.unknown", unknown) }}</template></p>
    </div>

    <template #footer>
      <Button :disabled="!!busy" @click="open = false">{{ tx("common.cancel") }}</Button>
      <Button v-if="forSwitch && chosen.length" :disabled="!!busy" :loading="busy === 'switch'" @click="onlyNew">{{ tx("sort.auto.only") }}</Button>
      <Button variant="primary" :loading="busy === 'sort'" :disabled="!!busy || (!forSwitch && !chosen.length) || (loading && !!chosen.length)" @click="sort">
        {{ !chosen.length ? tx(forSwitch ? "sort.auto.go" : "sort.go") : tn(forSwitch ? "sort.auto.both" : "sort.goN", chosen.length) }}
      </Button>
    </template>
  </Dialog>
</template>

<style scoped>
.opts {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
.ol {
  color: var(--muted-foreground);
}
.own {
  display: flex;
  flex-direction: column;
  gap: 9px;
  max-width: 250px;
}
.own p {
  font-size: 11px;
  color: var(--muted-foreground);
}
.cols {
  flex: none;
  display: grid;
  grid-template-columns: 256px minmax(0, 1fr);
  height: clamp(160px, calc(100vh - 340px), 336px);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}
.cols > .wait,
.cols > .none {
  grid-column: 1 / -1;
  width: 100%;
  height: 100%;
}
.none {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: var(--muted-foreground);
}
.dim {
  opacity: 0.55;
}
.cats {
  overflow-y: auto;
  padding: 4px;
  border-right: 1px solid var(--border);
}
.cat {
  height: 32px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  cursor: pointer;
}
.cat:hover {
  background: var(--hover);
}
.cat.on {
  background: var(--muted);
}
.cn {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  line-height: 14px;
  font-weight: 500;
  text-align: left;
}
.new {
  line-height: 12px;
  font-size: 10.5px;
  font-weight: 400;
  color: var(--muted-foreground);
}
.cat.off .cn,
.cat.off .cs b {
  color: var(--muted-foreground);
}
.cs {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: 13px;
  font-size: 10.5px;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.cs b {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--foreground);
}
.items {
  height: 100%;
}
.it,
.unsure {
  height: 40px;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 10px;
}
.unsure {
  align-items: flex-end;
  padding-bottom: 5px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border-soft);
}
.tx {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.nm {
  font-weight: 500;
}
.sb {
  font-size: 11px;
  color: var(--muted-foreground);
}
.it.off .nm {
  font-weight: 400;
  color: var(--muted-foreground);
}
.tt {
  flex: none;
  font-variant-numeric: tabular-nums;
}
.share {
  flex: none;
  align-items: flex-start;
}
.sd {
  display: block;
  font-size: 11px;
  color: var(--muted-foreground);
}
.sum {
  flex: none;
}
.sum b {
  font-weight: 600;
}
.sum p {
  margin-top: 2px;
  font-size: 11px;
  color: var(--muted-foreground);
}
</style>
