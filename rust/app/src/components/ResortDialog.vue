<script setup lang="ts">
// 重新整理全部: every app and website goes into the new categories, also what has one. Left the old categories and where
// they go, right what is in one: its rules, folders and reminders, then its items. Untick what stays, pick another
// category for one, for several at once or for the whole old category. The second page says what comes out; only its
// button writes. What the changes lead to is worked out by tai-core (`resort.rs`): this page only shows it.
// Mounted in App.vue while lib/sorting.ts `resortOpen` is set.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { t as tx, tn } from "../i18n";
import {
  api,
  type CatalogKind,
  type Resolved,
  type ResortChanges,
  type ResortGroup,
  type ResortLine,
  type ResortOwned,
  type ResortPlan,
  type SortGoal,
  type SortLook,
  type SortOptions,
} from "../lib/api";
import { normalizeColor } from "../lib/charts";
import { errCode } from "../lib/err";
import { lastChoice, loadBatches, resortOpen, undoBatch, whyText } from "../lib/sorting";
import { fail, toast, toastUndo } from "../lib/store";
import { dur } from "../lib/time";
import AppIcon from "./AppIcon.vue";
import CatIcon from "./categories/CatIcon.vue";
import VirtualList from "./categories/VirtualList.vue";
import Icon from "./Icon.vue";
import { Button, Checkbox, Dialog, Popover, Segmented, Select, Skeleton, type SegOption, type SelectOption } from "./ui";

const open = ref(true);
const page = ref<1 | 2>(1);
const choice = ref({ ...lastChoice(), countSites: true });
const options = shallowRef<SortOptions | null>(null);
/** The plan and what comes out of it, always of the same moment. */
const data = shallowRef<{ p: ResortPlan; r: Resolved } | null>(null);
const loading = ref(true);
/** What is shown does not have the last change yet. */
const behind = ref(false);
const busy = ref(false);

// ------------------------------------------------------------------ what the user has changed
// By names that stay the same when the plan is made again for another set.
const groupGoals = ref(new Map<string, SortGoal>());
const lineGoals = ref(new Map<string, SortGoal>());
const ownedGoals = ref(new Map<string, SortGoal>());
const keepEmpty = ref(false);
const groupKey = (g: ResortGroup) => `${g.kind}:${g.look.id}`;
const lineKey = (l: ResortLine) => `${l.kind}:${l.id}`;
const ownedKey = (p: ResortPlan, o: ResortOwned) => `${o.what}:${groupKey(p.groups[o.group])}:${o.id}`;
function changesFor(p: ResortPlan): ResortChanges {
  const pick = <T,>(of: T[], goals: Map<string, SortGoal>, key: (x: T) => string, kind: (x: T) => CatalogKind) => {
    const out: Record<number, SortGoal> = {};
    of.forEach((x, i) => {
      const g = goals.get(key(x));
      const there = g && (g.key ? p.targets.some((t) => t.key === g.key) : p.groups.some((y) => y.kind === kind(x) && y.look.id === g.category));
      if (g && there) out[i] = g;
    });
    return out;
  };
  return {
    groups: pick(p.groups, groupGoals.value, groupKey, (g) => g.kind),
    lines: pick(p.lines, lineGoals.value, lineKey, (l) => p.groups[l.group].kind),
    owned: pick(p.owned, ownedGoals.value, (o) => ownedKey(p, o), (o) => p.groups[o.group].kind),
    countSites: choice.value.countSites,
    keepEmpty: keepEmpty.value,
  };
}

// ------------------------------------------------------------------ the plan
let calls = 0;
async function load() {
  const mine = ++calls;
  loading.value = true;
  try {
    const p = await api.resortPlan(choice.value);
    if (mine !== calls) return;
    const r = await api.resortPreview(p.id, changesFor(p));
    if (mine === calls && r) data.value = { p, r };
  } catch (e) {
    if (mine === calls) fail(e);
  } finally {
    if (mine === calls) {
      loading.value = false;
      behind.value = false;
    }
  }
}
/** Something was changed: what comes out now? */
async function preview() {
  const p = data.value?.p;
  // `load` takes the changes along.
  if (!p || loading.value) return;
  const mine = ++calls;
  behind.value = true;
  try {
    const r = await api.resortPreview(p.id, changesFor(p));
    if (mine !== calls) return;
    if (!r) return void load();
    data.value = { p, r };
    behind.value = false;
  } catch (e) {
    if (mine === calls) fail(e);
  }
}
watch([groupGoals, lineGoals, ownedGoals, keepEmpty, () => choice.value.countSites], preview);
onMounted(async () => {
  try {
    options.value = await api.sortOptions();
    if (!options.value.sets.some((s) => s.id === choice.value.set)) choice.value.set = options.value.sets[0].id;
  } catch (e) {
    fail(e);
  }
  await load();
});
onBeforeUnmount(() => {
  calls++;
  if (data.value) void api.resortClose(data.value.p.id).catch(() => {});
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

// ------------------------------------------------------------------ goals as values of a Select
// `own` = the old category of the group, `k:key` = a new one, `c:id` = another old one.
const homeId = (p: ResortPlan, kind: CatalogKind, key: string) => p.targets.find((t) => t.key === key)?.[kind].id ?? 0;
function valueOf(p: ResortPlan, g: ResortGroup, goal: SortGoal): string {
  const id = goal.key ? homeId(p, g.kind, goal.key) : goal.category;
  if (goal.key ? id !== 0 && id === g.look.id : id === g.look.id) return "own";
  return goal.key ? `k:${goal.key}` : `c:${id}`;
}
function goalOf(g: ResortGroup, v: string): SortGoal {
  if (v === "own") return { key: "", category: g.look.id };
  return v.startsWith("k:") ? { key: v.slice(2), category: 0 } : { key: "", category: Number(v.slice(2)) };
}
function lookOf(p: ResortPlan, g: ResortGroup, v: string): SortLook {
  const t = v.startsWith("k:") ? p.targets.find((x) => x.key === v.slice(2)) : undefined;
  return t?.[g.kind] ?? (v === "own" ? g.look : p.groups.find((x) => x.kind === g.kind && `c:${x.look.id}` === v)?.look) ?? g.look;
}
const nameOf = (g: ResortGroup) => (g.look.id ? g.look.name : tx("cat.uncategorized"));

// ------------------------------------------------------------------ left: the old categories
interface Row {
  key: string;
  g: ResortGroup;
  at: number;
  lines: number[];
  owned: number[];
  moving: number;
  secs: number;
  /** Where it goes. */
  to: string;
}
const rows = computed<Row[]>(() => {
  if (!data.value) return [];
  const { p, r } = data.value;
  const lines: number[][] = p.groups.map(() => []);
  const owned: number[][] = p.groups.map(() => []);
  p.lines.forEach((l, i) => lines[l.group].push(i));
  p.owned.forEach((o, i) => owned[o.group].push(i));
  const all = p.groups.map((g, at): Row => {
    const on = lines[at].filter((i) => r.lines[i].moves);
    const goals = [...new Set(lines[at].map((i) => valueOf(p, g, r.lines[i].goal)))];
    const to = !on.length ? tx("resort.stay") : goals.length === 1 ? `→ ${lookOf(p, g, goals[0]).name}` : tn("resort.split", goals.length);
    const secs = (on.length ? on : lines[at]).reduce((s, i) => s + p.lines[i].seconds, 0);
    return { key: groupKey(g), g, at, lines: lines[at], owned: owned[at], moving: on.length, secs, to };
  });
  const time = (x: Row) => x.lines.reduce((s, i) => s + p.lines[i].seconds, 0);
  return all
    .filter((x) => x.lines.length || x.owned.length)
    .sort((a, b) => Number(a.g.kind === "site") - Number(b.g.kind === "site") || Number(!a.g.look.id) - Number(!b.g.look.id) || time(b) - time(a));
});
const picked = ref("");
const row = computed(() => rows.value.find((x) => x.key === picked.value) ?? rows.value[0]);
/** The first row of apps and of websites gets a heading. */
const heading = (i: number) => {
  const kind = rows.value[i].g.kind;
  if (i && rows.value[i - 1].g.kind === kind) return "";
  return tx(kind === "app" ? "common.apps" : "common.sites");
};

// ------------------------------------------------------------------ right: what is in one
interface Entry {
  key: string;
  head?: string;
  line?: number;
  owned?: number;
}
/** Where a line stands in the list. It does not move while it is ticked: only the plan counts. */
function sectionOf(p: ResortPlan, l: ResortLine): "" | "unsure" | "unknown" | "fine" {
  const stays = valueOf(p, p.groups[l.group], l.goal) === "own";
  if (l.sure) return stays ? "fine" : "";
  return stays ? "unknown" : "unsure";
}
const entries = computed<Entry[]>(() => {
  const p = data.value?.p;
  if (!p || !row.value) return [];
  const out: Entry[] = [];
  if (row.value.owned.length) out.push({ key: "h:own", head: tx("resort.sec.own") });
  for (const i of row.value.owned) out.push({ key: `o${ownedKey(p, p.owned[i])}`, owned: i });
  const by = (s: string) => row.value.lines.filter((i) => sectionOf(p, p.lines[i]) === s);
  for (const s of ["", "unsure", "unknown", "fine"] as const) {
    const v = by(s);
    if (!v.length) continue;
    if (s) out.push({ key: `h:${s}`, head: tx(`resort.sec.${s}`) });
    else if (out.length) out.push({ key: "h:items", head: tn("sort.nItems", v.length) });
    for (const i of v) out.push({ key: lineKey(p.lines[i]), line: i });
  }
  return out;
});
const lineOf = (i: number) => data.value!.p.lines[i];
const placed = (i: number) => data.value!.r.lines[i];
const ownedOf = (i: number) => data.value!.p.owned[i];

const catOptions = computed<SelectOption<string>[]>(() => {
  const d = data.value;
  if (!d || !row.value) return [];
  const g = row.value.g;
  const targets = d.p.targets.filter((t) => !t[g.kind].id || t[g.kind].id !== g.look.id);
  const homes = new Set(d.p.targets.map((t) => t[g.kind].id));
  const color = (l: SortLook) => normalizeColor(l.color) || "var(--chart-uncategorized)";
  return [
    { value: "own", label: nameOf(g), color: color(g.look), description: tx("resort.stay") },
    ...targets.map((t) => ({ value: `k:${t.key}`, label: t[g.kind].name, color: color(t[g.kind]), description: t[g.kind].id ? undefined : tx("sort.new") })),
    ...d.p.groups
      .filter((x) => x.kind === g.kind && x.look.id && x.look.id !== g.look.id && !homes.has(x.look.id))
      .map((x) => ({ value: `c:${x.look.id}`, label: x.look.name, color: color(x.look) })),
  ];
});

// ------------------------------------------------------------------ changes
const setGoal = (of: typeof lineGoals, key: string, goal: SortGoal | null) => {
  const m = new Map(of.value);
  if (goal) m.set(key, goal);
  else m.delete(key);
  of.value = m;
};
function setLines(ids: number[], v: string) {
  const m = new Map(lineGoals.value);
  for (const i of ids) m.set(lineKey(lineOf(i)), goalOf(row.value.g, v));
  lineGoals.value = m;
}
function setOwned(i: number, v: string) {
  setGoal(ownedGoals, ownedKey(data.value!.p, ownedOf(i)), goalOf(row.value.g, v));
}
/** Where a line goes without a choice for itself. */
function fallback(i: number): string {
  const l = lineOf(i);
  const g = row.value.g;
  const goal = l.follows !== null && l.sure ? data.value!.r.owned[l.follows].goal : (groupGoals.value.get(groupKey(g)) ?? (l.sure ? l.goal : null));
  return goal ? valueOf(data.value!.p, g, goal) : "own";
}
const proposed = (i: number) => valueOf(data.value!.p, row.value.g, lineOf(i).goal);
const canTick = (i: number) => placed(i).moves || fallback(i) !== "own" || proposed(i) !== "own";
function tick(i: number, on: boolean) {
  const key = lineKey(lineOf(i));
  if (!on) setGoal(lineGoals, key, goalOf(row.value.g, "own"));
  else if (fallback(i) !== "own") setGoal(lineGoals, key, null);
  else setGoal(lineGoals, key, lineOf(i).goal);
}

/** For the whole old category. */
const groupValue = computed(() => {
  const g = groupGoals.value.get(row.value?.key ?? "");
  return g && data.value ? valueOf(data.value.p, row.value.g, g) : "plan";
});
const groupOptions = computed<SelectOption<string>[]>(() => {
  const plan: SelectOption<string> = { value: "plan", label: tx(row.value?.g.whole ? "resort.asPlanned" : "resort.each") };
  const [own, ...rest] = catOptions.value;
  if (!own) return [plan];
  const stay = { ...own, label: tx("resort.stay"), description: undefined };
  return row.value.g.look.id ? [plan, stay, ...rest] : [plan, stay];
});
function setGroup(v: string) {
  setGoal(groupGoals, row.value.key, v === "plan" ? null : goalOf(row.value.g, v));
}

// ------------------------------------------------------------------ several at once
const sel = ref(new Set<string>());
watch(() => row.value?.key, () => (sel.value = new Set()));
const selected = computed(() => (row.value?.lines ?? []).filter((i) => sel.value.has(lineKey(lineOf(i)))));
function toggle(i: number) {
  const s = new Set(sel.value);
  const k = lineKey(lineOf(i));
  if (!s.delete(k)) s.add(k);
  sel.value = s;
}
const selectAll = () => (sel.value = new Set(row.value.lines.map((i) => lineKey(lineOf(i)))));
function moveSelected(v: string) {
  setLines(selected.value, v);
  sel.value = new Set();
}

// ------------------------------------------------------------------ texts
function lineText(l: ResortLine): string {
  return [l.about, l.kind === "share" ? tx("resort.share") : "", whyText(l.reason)].filter(Boolean).join(" · ");
}
function ownedText(o: ResortOwned): { icon: string; name: string; text: string } {
  const text = tx(`resort.own.${o.what}`);
  if (o.what === "reminder") return { icon: "bell", name: dur(o.minutes * 60), text: o.active ? text : `${text} · ${tx("resort.own.off")}` };
  if (o.what === "folder") return { icon: "folder", name: o.text, text: o.active ? text : `${text} · ${tx("resort.own.off")}` };
  return { icon: o.what === "title" ? "app" : "filter", name: o.text, text: o.what === "title" ? `${text} · ${o.process}` : text };
}

// ------------------------------------------------------------------ the second page
const items = computed(() => data.value?.r.items ?? 0);
const changes = computed(() => {
  const r = data.value?.r;
  return !!r && (r.items > 0 || r.renamed.length > 0 || r.owned.some((o) => o.moves));
});
const summary = computed(() => (items.value ? tn("resort.sum", items.value, { dur: dur(data.value!.r.seconds) }) : ""));
interface Change {
  key: string;
  old?: SortLook;
  now?: SortLook;
  /** Only for apps or only for websites, while the other kind has a category of that name. */
  only?: string;
}
const renamed = computed<Change[]>(() => {
  const d = data.value;
  return (d?.r.renamed ?? []).map((x) => {
    const g = d!.p.groups[x.group];
    return { key: groupKey(g), old: g.look, now: lookOf(d!.p, g, `k:${x.key}`) };
  });
});
const removed = computed<Change[]>(() => (data.value?.r.removed ?? []).map((i) => ({ key: groupKey(data.value!.p.groups[i]), old: data.value!.p.groups[i].look })));
const made = computed<Change[]>(() =>
  (data.value?.r.made ?? []).map((key) => {
    const { p, r } = data.value!;
    const t = p.targets.find((x) => x.key === key)!;
    const there = (kind: CatalogKind) => t[kind].id !== 0 || r.renamed.some((x) => x.key === key && p.groups[x.group].kind === kind);
    if (there("app")) return { key, now: t.site, only: tx("common.sites") };
    return { key, now: t.app, only: there("site") ? tx("common.apps") : "" };
  }),
);
/** Old categories without items after this that stay all the same: something else still belongs to them. */
const kept = computed<Change[]>(() => {
  if (!data.value || keepEmpty.value) return [];
  const { p, r } = data.value;
  const gone = new Set([...r.removed, ...r.renamed.map((x) => x.group)]);
  const goes = (g: ResortGroup) => (x: { kind: CatalogKind; goal: SortGoal }) => x.kind === g.kind && valueOf(p, g, x.goal) === "own";
  const lines = p.lines.map((l, i) => ({ kind: p.groups[l.group].kind, goal: r.lines[i].goal }));
  const owned = p.owned.map((o, i) => ({ kind: p.groups[o.group].kind, goal: r.owned[i].goal, dropped: r.owned[i].dropped })).filter((o) => !o.dropped);
  return rows.value.filter((x) => x.g.look.id && x.lines.length && !gone.has(x.at) && !lines.some(goes(x.g)) && owned.some(goes(x.g))).map((x) => ({ key: x.key, old: x.g.look }));
});
const parts = computed(() =>
  [
    { key: "renamed", title: tn("resort.renamed", renamed.value.length), list: renamed.value },
    { key: "made", title: tn("resort.made", made.value.length), list: made.value },
    { key: "removed", title: tn("resort.removed", removed.value.length), list: removed.value },
    { key: "kept", title: tn("resort.kept", kept.value.length), list: kept.value },
  ].filter((x) => x.list.length),
);
const dropped = computed(() => data.value?.r.owned.filter((o) => o.dropped).length ?? 0);

async function apply() {
  const p = data.value?.p;
  if (!p) return;
  busy.value = true;
  try {
    const r = await api.resortApply(p.id, changesFor(p));
    open.value = false;
    void loadBatches();
    const text = [r.items ? tn("resort.done", r.items) : tx("resort.none"), r.skipped ? tn("resort.done.skipped", r.skipped) : ""].filter(Boolean).join(tx("common.clauseSep"));
    if (r.batch) toastUndo(r.items ? text : tx("resort.title"), () => undoBatch(r.batch));
    else toast(text);
  } catch (e) {
    fail(e);
    if (errCode(e)?.code === "resortChanged") {
      page.value = 1;
      void load();
    }
  } finally {
    busy.value = false;
  }
}
function onClosed() {
  // let the leave transition play before App.vue unmounts us
  setTimeout(() => (resortOpen.value = false), 140);
}
</script>

<template>
  <Dialog v-model:open="open" :title="tx('resort.title')" :description="tx('resort.lead')" :width="800" :busy="busy" :close-on-mask="false" @close="onClosed">
    <template v-if="page === 1">
      <div class="opts">
        <span class="ol">{{ tx("sort.set") }}</span>
        <Segmented v-if="sets.length" v-model="set" :options="sets" size="sm" />
        <Popover align="end" padding="md">
          <template #trigger="{ toggle: show }">
            <Button size="sm" icon-right="down" @click="show">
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
        <template v-if="!data">
          <Skeleton v-if="loading" class="wait" :radius="6" />
          <div v-else class="none">{{ tx("common.loadFailed") }}</div>
        </template>
        <div v-else-if="!row" class="none">
          <Icon name="check-circle" :size="20" />
          <span>{{ tx("resort.none") }}</span>
        </div>
        <template v-else>
          <div class="cats" :class="{ dim: loading }">
            <template v-for="(x, i) in rows" :key="x.key">
              <div v-if="heading(i)" class="ch">{{ heading(i) }}</div>
              <div class="cat" :class="{ on: x === row, off: !x.moving }" @click="picked = x.key">
                <CatIcon :id="x.g.look.id" :icon-file="x.g.look.iconFile" :color="normalizeColor(x.g.look.color)" :size="16" />
                <button type="button" class="cn" :title="`${nameOf(x.g)} ${x.to}`">
                  <span class="truncate">{{ nameOf(x.g) }}</span>
                  <span class="to truncate">{{ x.to }}</span>
                </button>
                <Icon v-if="x.g.choose && !groupGoals.has(x.key)" class="ask" name="help" :size="13" :title="tx('resort.choose')" />
                <span class="cs">
                  <b>{{ x.moving === x.lines.length ? x.moving : `${x.moving}/${x.lines.length}` }}</b>
                  <span>{{ dur(x.secs, true) }}</span>
                </span>
              </div>
            </template>
          </div>
          <div class="right" :class="{ dim: loading }">
            <div class="gh">
              <span class="gn truncate">{{ nameOf(row.g) }}</span>
              <span class="ol">{{ tx("resort.group") }}</span>
              <Select :model-value="groupValue" :options="groupOptions" size="sm" :width="168" placement="bottom-end" searchable @update:model-value="setGroup(String($event))" />
            </div>
            <p v-if="row.g.choose && groupValue === 'plan'" class="hint">{{ tx("resort.choose") }}</p>
            <VirtualList :key="row.key" class="items" :items="entries" :row-height="40" :item-key="(e: Entry) => e.key">
              <template #default="{ item: e }">
                <div v-if="e.head" class="head">{{ e.head }}</div>
                <div v-else-if="e.owned !== undefined" class="it">
                  <span class="oi"><Icon :name="ownedText(ownedOf(e.owned)).icon" :size="14" /></span>
                  <span class="tx">
                    <span class="nm truncate" :title="ownedText(ownedOf(e.owned)).name">{{ ownedText(ownedOf(e.owned)).name }}</span>
                    <span class="sb truncate">{{ data.r.owned[e.owned].dropped ? tx("resort.own.dropped") : ownedText(ownedOf(e.owned)).text }}</span>
                  </span>
                  <Select
                    :model-value="valueOf(data.p, row.g, data.r.owned[e.owned].goal)"
                    :options="catOptions"
                    size="sm"
                    :width="148"
                    placement="bottom-end"
                    searchable
                    @update:model-value="setOwned(e.owned, String($event))"
                  />
                </div>
                <div v-else-if="e.line !== undefined" class="it li" :class="{ off: !placed(e.line).moves, sel: sel.has(e.key) }" @click="toggle(e.line)">
                  <span class="tk" @click.stop><Checkbox v-if="canTick(e.line)" :model-value="placed(e.line).moves" @update:model-value="tick(e.line, $event)" /></span>
                  <AppIcon :file="lineOf(e.line).iconFile" :name="lineOf(e.line).name" :size="20" :radius="lineOf(e.line).kind === 'app' ? 4 : 10" outline />
                  <span class="tx">
                    <span class="nm truncate" :title="lineOf(e.line).name">{{ lineOf(e.line).name }}</span>
                    <span class="sb truncate" :title="lineText(lineOf(e.line))">{{ lineText(lineOf(e.line)) }}</span>
                  </span>
                  <span class="tt">{{ dur(lineOf(e.line).seconds, true) }}</span>
                  <span @click.stop>
                    <Select
                      :model-value="valueOf(data.p, row.g, placed(e.line).goal)"
                      :options="catOptions"
                      size="sm"
                      :width="148"
                      placement="bottom-end"
                      searchable
                      @update:model-value="setLines([e.line], String($event))"
                    />
                  </span>
                </div>
              </template>
            </VirtualList>
            <div class="bar">
              <template v-if="selected.length">
                <b>{{ tx("common.nSelected", { n: selected.length }) }}</b>
                <span class="sp" />
                <Button size="sm" variant="ghost" @click="sel = new Set()">{{ tx("common.cancel") }}</Button>
                <Select :model-value="null" :options="catOptions" :placeholder="tx('menu.moveTo')" size="sm" :width="148" placement="bottom-end" searchable @update:model-value="moveSelected(String($event))" />
              </template>
              <template v-else>
                <span class="ol truncate">{{ tx("resort.pick") }}</span>
                <span class="sp" />
                <Button v-if="row.lines.length" size="sm" variant="ghost" @click="selectAll">{{ tx("resort.selectAll") }}</Button>
              </template>
            </div>
          </div>
        </template>
      </div>

      <Checkbox v-model="choice.countSites" class="share">
        <span>{{ tx("sort.share") }}</span>
        <span class="sd">{{ tx("sort.share.d") }}</span>
      </Checkbox>
    </template>

    <template v-else-if="data">
      <b class="sum">{{ summary || tx("resort.title") }}</b>
      <div v-if="parts.length || dropped || data.p.unknown" class="chg">
        <section v-for="x in parts" :key="x.key">
          <h4>{{ x.title }}</h4>
          <div class="chips">
            <span v-for="c in x.list" :key="c.key" class="chip">
              <template v-if="c.old">
                <CatIcon :id="c.old.id || -1" :icon-file="c.old.iconFile" :color="normalizeColor(c.old.color)" :size="14" />
                <span>{{ c.old.name }}</span>
              </template>
              <span v-if="c.old && c.now" class="ol">→</span>
              <template v-if="c.now">
                <CatIcon :id="-1" :icon-file="c.now.iconFile" :color="normalizeColor(c.now.color)" :size="14" />
                <span>{{ c.now.name }}</span>
              </template>
              <span v-if="c.only" class="ol">{{ c.only }}</span>
            </span>
          </div>
        </section>
        <p v-if="dropped">{{ tn("resort.reminders", dropped) }}</p>
        <p v-if="data.p.unknown">{{ tn("resort.unknown", data.p.unknown) }}</p>
      </div>
      <Checkbox v-if="removed.length || keepEmpty" class="share" :model-value="!keepEmpty" @update:model-value="keepEmpty = !$event">{{ tx("resort.removeEmpty") }}</Checkbox>
      <ul class="notes">
        <li>{{ tx("resort.note.copy") }}</li>
        <li>{{ tx("resort.note.past") }}</li>
        <li>{{ tx("resort.note.undo") }}</li>
      </ul>
    </template>

    <template #footer>
      <template v-if="page === 1">
        <span v-if="data && !loading" class="fs truncate">{{ changes ? summary : tx("resort.none") }}</span>
        <Button @click="open = false">{{ tx("common.cancel") }}</Button>
        <Button variant="primary" :disabled="loading || behind || !changes" @click="page = 2">{{ tx("resort.next") }}</Button>
      </template>
      <template v-else>
        <Button :disabled="busy" @click="page = 1">{{ tx("catEdit.back") }}</Button>
        <Button variant="primary" :loading="busy" :disabled="busy || loading || behind || !changes" @click="apply">
          {{ items ? tn("resort.go", items) : tx("resort.goCats") }}
        </Button>
      </template>
    </template>
  </Dialog>
</template>

<style scoped>
.opts {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
  /* room for the focus ring, the dialog cuts off what is above */
  padding-top: 3px;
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
  height: clamp(200px, calc(100vh - 300px), 400px);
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
.ch {
  padding: 6px 8px 3px;
  font-size: 11px;
  color: var(--muted-foreground);
}
.cat {
  height: 36px;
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
  line-height: 15px;
  font-weight: 500;
  text-align: left;
}
.to {
  line-height: 14px;
  font-size: 11px;
  font-weight: 400;
  color: var(--muted-foreground);
}
.cat.off .cn,
.cat.off .cs b {
  color: var(--muted-foreground);
}
.ask {
  flex: none;
  color: var(--muted-foreground);
}
.cs {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: 14px;
  font-size: 10.5px;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.cs b {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--foreground);
}
.right {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.gh,
.bar {
  flex: none;
  height: 38px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
}
.gh {
  border-bottom: 1px solid var(--border);
}
.bar {
  border-top: 1px solid var(--border);
  font-size: 11.5px;
}
.gn {
  flex: 1;
  min-width: 0;
  font-weight: 600;
}
.sp {
  flex: 1;
}
.hint {
  flex: none;
  padding: 7px 10px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border-soft);
}
.items {
  flex: 1;
  min-height: 0;
}
.it,
.head {
  height: 40px;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 10px;
}
.head {
  align-items: flex-end;
  padding-bottom: 5px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border-soft);
}
.li {
  cursor: pointer;
}
.li:hover {
  background: var(--hover);
}
.it.sel {
  background: var(--muted);
}
.tk {
  flex: none;
  width: 14px;
}
.oi {
  flex: none;
  width: 20px;
  margin-left: 23px;
  display: grid;
  place-items: center;
  color: var(--muted-foreground);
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
.fs {
  flex: 1;
  min-width: 0;
  align-self: center;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.sum {
  flex: none;
  font-weight: 600;
}
.chg {
  flex: 0 1 auto;
  min-height: 80px;
  max-height: 300px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}
.chg h4 {
  margin-bottom: 6px;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted-foreground);
}
.chg p {
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
.notes {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 3px;
  margin: 0;
  padding-left: 16px;
  list-style: disc;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
</style>
