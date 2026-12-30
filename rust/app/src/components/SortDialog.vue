<script setup lang="ts">
// 整理未分类: what the category library proposes for everything without a category. Left the categories with the number
// and the time that would go into them, right the items of one: untick, or pick another category. What the library is not
// sure of is not ticked. 让 AI 判断 finds a category for all of the rest in one go (AiStage.vue shows them arrive, AiWork.vue
// what is looked up meanwhile; both can be opened again from the list), and its answers join the list, ticked. Nothing is written before the button. Mounted in App.vue while lib/sorting.ts `sortReq` is set; opened by the switch for new items
// it also offers to leave everything as it is and begin with new ones.
import { listen } from "@tauri-apps/api/event";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { t as tx, tn } from "../i18n";
import { api, isTauri, type AiModel, type AiNews, type Decided, type SortGoal, type SortIdea, type SortItem, type SortLook, type SortPick, type SortPlan } from "../lib/api";
import { normalizeColor } from "../lib/charts";
import { errCode, errText } from "../lib/err";
import { ai, aiKeyEnd, forAi, keepOnly, kept, loadAi, loadBatches, openAiKey, REST, sortReq, undoBatch, useChoice, whyText } from "../lib/sorting";
import { emojiPng } from "../lib/emoji";
import { lookedUp } from "../lib/lookUp";
import { fail, state, toast, toastUndo } from "../lib/store";
import { dur } from "../lib/time";
import AiStage, { type Box, type Landing } from "./AiStage.vue";
import AiStartDialog from "./AiStartDialog.vue";
import AiWork from "./AiWork.vue";
import AppIcon from "./AppIcon.vue";
import CatIcon from "./categories/CatIcon.vue";
import VirtualList from "./categories/VirtualList.vue";
import Icon from "./Icon.vue";
import ItemHint from "./ItemHint.vue";
import { Button, Checkbox, Dialog, Select, Skeleton, type SelectOption } from "./ui";

const { forSwitch, ai: aiFirst } = sortReq.value ?? { forSwitch: false, ai: false };
const open = ref(true);
const { choice, loadSets } = useChoice();
const plan = shallowRef<SortPlan | null>(null);
const { decided, again, ideas, drawn, restIcon, ticks, goals } = kept;
/** Without those the set has under the same name. */
const usable = computed(() => {
  const there = new Set((plan.value?.targets ?? []).flatMap((x) => [x.app.name, x.site.name]).map((n) => n.trim().toLowerCase()));
  return ideas.value.filter((i) => !there.has(i.name.toLowerCase()));
});
/** Only the other half of a category can be new. */
const halfOf = (kind: SortItem["kind"], { name, color, iconFile }: SortIdea): SortLook =>
  ownCats(kind).find((c) => c.name.trim().toLowerCase() === name.toLowerCase()) ?? { id: 0, name, color, iconFile };
/** That for the rest is always the last one. */
const targets = computed(() => {
  const withIcon = (l: SortLook) => (l.id || l.iconFile ? l : { ...l, iconFile: restIcon.value });
  const own = (plan.value?.targets ?? []).map((x) => (x.key === REST ? { ...x, app: withIcon(x.app), site: withIcon(x.site) } : x));
  return [...usable.value.map((i) => ({ key: i.key, app: halfOf("app", i), site: halfOf("site", i) })), ...own];
});
const noPicture = () => plan.value?.targets.some((x) => x.key === REST && [x.app, x.site].some((l) => !l.id && !l.iconFile)) ?? false;
const ideaOf = (key: string) => usable.value.find((i) => i.key === key);
const loading = ref(true);
const busy = ref<"" | "sort" | "switch">("");

// ------------------------------------------------------------------ the plan
let calls = 0;
async function load() {
  const mine = ++calls;
  loading.value = true;
  try {
    const p = await api.sortPlan(choice.value);
    if (mine !== calls) return;
    keepOnly(p);
    plan.value = p;
    if (noPicture()) void drawRest();
  } catch (e) {
    if (mine === calls) fail(e);
  } finally {
    if (mine === calls) loading.value = false;
  }
}
async function drawRest() {
  if (restIcon.value) return;
  const png = await emojiPng("\u{1f4e6}").catch(() => null);
  if (!png || restIcon.value) return;
  drawn.set(REST, png);
  restIcon.value = URL.createObjectURL(png);
}
onMounted(async () => {
  try {
    await loadSets();
  } catch (e) {
    fail(e);
  }
  await load();
  if (aiFirst && left.value) void askAi();
});
/** Closed, or about to be: nothing is asked any more. */
let gone = false;
const isOpen = () => open.value && !gone;

// ------------------------------------------------------------------ what the user has changed in it
const keyOf = (i: SortItem) => `${i.kind}${i.id}`;
const ownCats = (kind: SortItem["kind"]) => (kind === "app" ? state.categories : state.webCategories);
const isThere = (kind: SortItem["kind"], g: SortGoal) => (g.key ? targets.value.some((x) => x.key === g.key) : ownCats(kind).some((c) => c.id === g.category));
/** A goal of before that this plan does not have falls back to the plan. */
function goalOf(i: SortItem): SortGoal {
  const g = goals.value.get(keyOf(i));
  return g && isThere(i.kind, g) ? g : i.goal;
}
const byAi = (i: SortItem) => i.reason.startsWith("ai:");
/** From 让 AI 判断, whoever has found it. */
const ofRun = (i: SortItem) => !!answerOf(i)?.goal;
const ticked = (i: SortItem) => ticks.value.get(keyOf(i)) ?? (i.sure || ofRun(i));
function tick(items: SortItem[], on: boolean) {
  const m = new Map(ticks.value);
  for (const i of items) m.set(keyOf(i), on);
  ticks.value = m;
}

// ------------------------------------------------------------------ 让 AI 判断
/** The user has picked a category for it here. */
const byHand = (i: SortItem) => {
  const g = goals.value.get(keyOf(i));
  return !!g && isThere(i.kind, g);
};
/** What the library does not know or is not sure of, most time first. Not what the user ignores or has decided already. */
const open4ai = computed(() => {
  const p = plan.value;
  return p ? forAi(p).filter((i) => !byHand(i)).sort((a, b) => b.seconds - a.seconds) : [];
});
/** An answer counts as long as its category is one of the plan. */
const answerOf = (i: SortItem) => {
  const d = decided.value.get(keyOf(i));
  return d && (!d.goal || isThere(i.kind, d.goal)) ? d : undefined;
};
const waits = (i: SortItem) => !answerOf(i) || again.value.has(keyOf(i));
const left = computed(() => open4ai.value.filter(waits).length);
function reasonOf(d: Decided, i: SortItem) {
  if (d.by === "library") return i.reason;
  if (d.by === "rest") return { other: "nofit", unknown: "unknown", unsent: "local" }[d.nothing ?? "unknown"];
  return d.by === "local" || d.by === "withheld" ? d.by : `ai:${d.percent}`;
}
/** The list: what the library proposes, and what has come back for the rest. */
const items = computed<SortItem[]>(() => {
  const p = plan.value;
  if (!p) return [];
  const answer = (i: SortItem): SortItem | undefined => {
    const d = i.sure ? undefined : answerOf(i);
    return d?.goal ? { ...i, goal: d.goal, sure: d.sure, class: d.by === "library" ? i.class : "", reason: reasonOf(d, i) } : undefined;
  };
  const all = [...p.items.map((i) => answer(i) ?? i), ...p.unknown.flatMap((i) => answer(i) ?? (byHand(i) ? i : []))];
  return all.sort((a, b) => b.seconds - a.seconds);
});
/** `ai`: what arrives in the categories, `work`: what is looked up. */
const view = ref<"list" | "ai" | "work">("list");
/** The view goes along with the run until the user has chosen one. */
let follows = true;
function show(v: "ai" | "work") {
  follows = false;
  if (v === "ai" && !hasStage.value) fill();
  view.value = v;
}
const running = ref(false);
/** The icons are still flying. */
const moving = ref(false);
const wrong = ref("");
/** What to do with another key, when the key is wrong. */
const retry = shallowRef<(() => void) | null>(null);
/** The service that `retry` changes is one of the user's own. */
const isOwn = ref(false);
const asked = shallowRef<SortItem[]>([]);
/** Those that are in their category from the start. */
const arrived = shallowRef<Landing[]>([]);
const stage = ref<InstanceType<typeof AiStage>>();
/** Of the run that is shown: answers of another one are late. */
const run = ref(0);
/** Answers of it. */
const landed = ref(0);
/** What it asks, by key. */
let byKey = new Map<string, SortItem>();
/** Answers the list does not have yet: with thousands of items it is not worked out again for every ten. */
let fresh: Decided[] = [];
let flushing = 0;
const boxOf = (kind: SortItem["kind"], g: SortGoal) => {
  const target = targetOf(kind, g);
  return target ? `t:${target.key}` : `${kind}:${g.category}`;
};
const isRest = (x: { key: string }) => x.key === `t:${REST}`;
const restLast = <T extends { key: string }>(all: T[]) => [...all.filter((x) => !isRest(x)), ...all.filter(isRest)];
const boxes = computed<Box[]>(() => {
  const all = targets.value;
  const extra = (kind: SortItem["kind"]) => ownCats(kind).filter((c) => !all.some((x) => x[kind].id === c.id)).map((c) => ({ key: `${kind}:${c.id}`, look: c }));
  const why = (x: (typeof all)[number]) => (x.app.id || x.site.id ? undefined : ideaOf(x.key)?.why);
  const own = all.map((x) => ({ key: `t:${x.key}`, look: x.app.id ? x.app : x.site, why: why(x) }));
  return restLast([...own, ...extra("app"), ...extra("site")]);
});
/** Also what the user has moved since then. */
const answered = computed(() => (plan.value ? forAi(plan.value).filter(answerOf) : []));
const noFit = computed(() => answered.value.filter((i) => (byHand(i) ? groupKey(i) === `t:${REST}` : answerOf(i)?.by === "rest")).length);
const fits = computed(() => answered.value.length - noFit.value);
/** The answers that a new run replaces. */
let before = new Map<string, Decided>();
/** The question before it: it costs money. */
const asking = ref(false);
async function askAi() {
  if (running.value || !isOpen()) return;
  await loadAi();
  if (running.value || !isOpen()) return;
  if (!ai.value || aiKeyEnd.value === undefined) return openAiKey(() => void askAi());
  asking.value = true;
}
/** The model has said which categories are missing. */
const hasIdeas = ref(false);
/** With these the service has to be changed first. */
const KEY_ERRORS = ["aiKey", "aiNoKey", "aiNoModel", "aiModelName", "aiAddress", "aiForm"];
/** Goes on with what has no answer yet. With an answer for all of them it begins again. */
async function decide(model: AiModel) {
  if (running.value || !isOpen()) return;
  // Until there is a new answer the one of before counts.
  before = new Map();
  if (!left.value) [before, decided.value, again.value, kept.thought] = [decided.value, new Map(), new Set(), false];
  const all = [...(plan.value?.items ?? []), ...(plan.value?.unknown ?? [])];
  const done = all.filter((i) => !waits(i) || byHand(i)).map((i): [SortItem["kind"], number] => [i.kind, i.id]);
  const mine = Math.floor(Math.random() * 2 ** 31);
  asked.value = open4ai.value.filter(waits);
  byKey = new Map(asked.value.map((i) => [keyOf(i), i]));
  [step.value, wrong.value, retry.value] = [null, "", null];
  [run.value, view.value, running.value, moving.value] = [mine, "ai", true, true];
  [landed.value, hasStage.value, follows, hasIdeas.value] = [0, true, true, false];
  arrived.value = [];
  lookedUp.reset(asked.value, mine);
  await nextTick();
  try {
    await api.aiSort(mine, choice.value, done, usable.value, kept.thought, model);
    if (mine === run.value && running.value) kept.thought = false;
  } catch (e) {
    // Stopped, or there is a newer run.
    if (mine !== run.value || !running.value) return;
    wrong.value = errText(e);
    const { code, args } = errCode(e) ?? {};
    // The model that writes can be one of another service than the one that decides.
    const at = args?.writer ? (ai.value?.writer ?? "openai") : ai.value?.provider;
    isOwn.value = at === "custom";
    // Of the user's own service the model is chosen there as well.
    if (code && (KEY_ERRORS.includes(code) || (isOwn.value && code === "aiModel"))) retry.value = () => openAiKey(() => void askAi(), args?.writer && at ? [at] : undefined);
  }
  await new Promise((r) => setTimeout(r, 60)); // the last answers can come after the end
  if (mine === run.value && running.value) ended();
}
function ended() {
  running.value = false;
  lookedUp.end();
  flush();
  const none = [...before].filter(([k]) => !decided.value.has(k));
  if (none.length) {
    decided.value = new Map([...none, ...decided.value]);
    again.value = new Set(none.map(([k]) => k).filter((k) => byKey.has(k)));
  }
  before = new Map();
  if (stage.value?.quiet() ?? true) moving.value = false;
  if (!landed.value) view.value = "list";
  else if (follows) view.value = "ai";
}
/** At once: what is on its way is not waited for. */
function stopAi() {
  void api.aiStop(run.value).catch(() => {});
  ended();
  stage.value?.hurry();
}

/** The part of the run it is in. */
const step = shallowRef<Extract<AiNews, { step: "decide" | "pages" | "describe" | "think" }> | null>(null);
/** The categories with what has flown into them are there until the list is shown. */
const hasStage = ref(false);
watch(view, (v) => {
  if (v === "list") hasStage.value = false;
});
/** There is something to see of a run about what is in the list. */
const ofBefore = computed(() => asked.value.length > 0 || answered.value.length > 0);
const others = computed(() => {
  const v: ("ai" | "work")[] = [];
  if (view.value !== "ai" && (hasStage.value || answered.value.length)) v.push("ai");
  if (view.value !== "work" && lookedUp.has.value && ofBefore.value) v.push("work");
  return v;
});
const landingOf = (d: Decided, item: SortItem): Landing[] =>
  d.goal && isThere(d.kind, d.goal) ? [{ item, box: boxOf(d.kind, d.goal), percent: d.percent, sure: d.sure, reason: reasonOf(d, item), what: d.what ?? "" }] : [];
/** The same view again, with what the user has moved in the list since then. */
function fill() {
  const all = plan.value ? forAi(plan.value).filter((i) => answerOf(i) || !byHand(i)) : [];
  asked.value = all.sort((a, b) => b.seconds - a.seconds);
  arrived.value = asked.value.flatMap((i) => {
    const d = answerOf(i);
    const v = d ? landingOf(d, i) : [];
    const box = byHand(i) ? boxOf(i.kind, goalOf(i)) : "";
    return box ? v.map((l) => (l.box === box ? l : { ...l, box, percent: 0, reason: "" })) : v;
  });
  hasStage.value = true;
}
async function addIdeas(all: SortIdea[]) {
  ideas.value = [...all, ...ideas.value];
  for (const i of all) {
    if (i.iconFile) continue;
    const png = await emojiPng(i.emoji).catch(() => null);
    if (!png) continue;
    drawn.set(i.key, png);
    const iconFile = URL.createObjectURL(png);
    ideas.value = ideas.value.map((x) => (x.key === i.key ? { ...x, iconFile } : x));
  }
}
function onNews(v: AiNews) {
  if (v.run !== run.value || !running.value) return;
  if (!v.step && v.items) return land(v.items);
  if (!v.step && v.ideas) {
    hasIdeas.value = kept.thought = true;
    return void addIdeas(v.ideas);
  }
  lookedUp.take(v);
  if (v.step !== "decide" && v.step !== "pages" && v.step !== "describe" && v.step !== "think") return;
  step.value = v;
  if (v.step !== "think" && v.done) return;
  if (follows) view.value = v.step === "decide" ? "ai" : "work";
}
/** The category for the rest only gets its picture this way. */
const restIdea = (): SortIdea[] => (noPicture() && drawn.has(REST) ? [{ key: REST, name: "", color: "", iconFile: "", emoji: "", about: "", why: "" }] : []);
const savedIdeas = () =>
  Promise.all(
    [...usable.value, ...restIdea()]
      .filter((i) => chosen.value.some((x) => goalOf(x).key === i.key))
      .map(async (i) => ({ ...i, iconFile: drawn.has(i.key) ? await api.saveCategoryIcon(drawn.get(i.key)!) : i.iconFile })),
  );
function land(all: Decided[]) {
  landed.value += all.length;
  fresh.push(...all);
  if (!flushing) flushing = window.setTimeout(flush, 300);
  moving.value = true;
  stage.value?.land(
    all.flatMap((d): Landing[] => {
      const item = byKey.get(`${d.kind}${d.id}`);
      return item ? landingOf(d, item) : [];
    }),
  );
}
/** The answers join the list. */
function flush() {
  clearTimeout(flushing);
  flushing = 0;
  if (!fresh.length) return;
  const [m, marks, still] = [new Map(decided.value), new Map(ticks.value), new Set(again.value)];
  for (const d of fresh) {
    const k = `${d.kind}${d.id}`;
    // A tick was for the category it had then.
    const old = (m.get(k) ?? before.get(k))?.goal ?? byKey.get(k)?.goal;
    if (d.goal && (d.goal.key !== old?.key || d.goal.category !== old?.category)) marks.delete(k);
    m.set(k, d);
    still.delete(k);
  }
  fresh = [];
  decided.value = m;
  again.value = still;
  ticks.value = marks;
}
let unlisten = () => {};
onMounted(async () => {
  if (!isTauri) return;
  unlisten = await listen<AiNews>("tai://ai", (e) => onNews(e.payload));
  if (gone) unlisten();
});
onBeforeUnmount(() => {
  gone = true;
  calls++;
  unlisten();
  if (running.value) stopAi();
  clearTimeout(flushing);
});
const restName = computed(() => targets.value.find((x) => x.key === REST)?.app.name ?? "");
const aiTitle = computed(() => {
  const s = step.value;
  if (running.value) {
    const at = tx(`sort.ai.at.${s?.step ?? "decide"}`);
    return s && s.step !== "think" ? `${at} ${tx("sort.ai.progress", { done: s.done, all: s.all })}` : at;
  }
  if (answered.value.length) return [tn("sort.ai.fit", fits.value), noFit.value ? tn("sort.ai.noFit", noFit.value, { cat: restName.value }) : ""].filter(Boolean).join(tx("common.clauseSep"));
  return tn("sort.ai.left", left.value);
});
/** Without steps to look at the cost stands here. */
const aiSub = computed(() => running.value ? "" : [subOf(), lookedUp.has.value || !ofBefore.value ? "" : lookedUp.cost.value].filter(Boolean).join(tx("common.clauseSep")));
function subOf() {
  if (wrong.value) return wrong.value;
  if (answered.value.length && left.value) return tn(again.value.size ? "sort.ai.left.again" : "sort.ai.left", left.value);
  // After 整理 they are there.
  const more = usable.value.filter((i) => !halfOf("app", i).id && !halfOf("site", i).id);
  if (more.length) return tn("sort.ai.ideas", more.length, { names: more.map((i) => i.name).join(tx("common.listSep")) });
  if (hasIdeas.value) return tx("sort.ai.ideas.none");
  return left.value ? tx("sort.ai.left.d") : "";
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
  targets.value.find((x) => (g.key ? x.key === g.key : x[kind].id === g.category));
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
/** How sure the answer is, in percent. The library is sure, or does not say how much. */
const chance = (i: SortItem) => (byAi(i) ? Number(i.reason.slice(3)) : i.sure ? 100 : 0);
const nowhere = (i: SortItem) => answerOf(i)?.by === "rest" && groupKey(i) === `t:${REST}`;
/** What is sure, what 让 AI 判断 is not sure of, what fits nowhere, what the library is not sure of. */
const rank = (i: SortItem) => (i.sure ? 0 : !ofRun(i) ? 3 : nowhere(i) ? 2 : 1);
const groups = computed<Group[]>(() => {
  const by = new Map<string, SortItem[]>();
  for (const i of items.value) {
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
      const target = key.startsWith("t:") ? targets.value.find((x) => `t:${x.key}` === key) : undefined;
      const isNew = !!target && (from.some((i) => !target[i.kind].id) || (choice.value.countSites && !target.app.id));
      const sorted = [...items].sort((a, b) => rank(a) - rank(b) || chance(b) - chance(a));
      return { key, look: lookOf(lead), isNew, items: sorted, on, secs: on.reduce((s, i) => s + i.seconds, 0) };
    })
    .sort((a, b) => Number(isRest(a)) - Number(isRest(b)) || b.secs - a.secs || b.items.length - a.items.length);
});
const picked = ref("");
const group = computed(() => groups.value.find((g) => g.key === picked.value) ?? groups.value[0]);
interface Line {
  key: string;
  item?: SortItem;
  /** Above the items it is about. */
  text?: string;
}
const lines = computed<Line[]>(() => {
  const items = group.value?.items ?? [];
  const v: Line[] = items.map((item) => ({ key: keyOf(item), item }));
  const head = (n: number, text: string) => {
    const at = v.findIndex((l) => l.item && rank(l.item) === n);
    if (at >= 0) v.splice(at, 0, { key: `rank${n}`, text });
  };
  head(1, tx("sort.unsure.ai"));
  head(2, tx("sort.unsure.rest"));
  head(3, tx("sort.unsure"));
  const why = group.value && ideaOf(group.value.key.slice(2))?.why;
  if (why) v.unshift({ key: "why", text: why });
  return v;
});

// ------------------------------------------------------------------ another category for one item
const catOptions = computed(() => {
  const of = (kind: SortItem["kind"]): SelectOption<string>[] => {
    const used = new Set(targets.value.map((x) => x[kind].id));
    const one = (x: (typeof targets.value)[number]) => ({
      value: `k:${x.key}`,
      label: x[kind].name,
      color: normalizeColor(x[kind].color),
      description: x[kind].id ? undefined : tx("sort.new"),
    });
    const rest = targets.value.filter((x) => x.key === REST);
    return [
      ...targets.value.filter((x) => x.key !== REST).map(one),
      ...ownCats(kind)
        .filter((c) => !used.has(c.id))
        .map((c) => ({ value: `c:${c.id}`, label: c.name, color: normalizeColor(c.color) || "var(--chart-uncategorized)" })),
      ...rest.map(one),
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
    const r = picks.length ? await api.sortApply(choice.value, picks, await savedIdeas()) : null;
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
    :width="800"
    :busy="!!busy"
    :close-on-mask="false"
    @close="onClosed"
  >
    <div v-if="view !== 'list'" class="stagebox">
      <AiStage v-if="hasStage" v-show="view === 'ai'" :key="run" ref="stage" :items="asked" :boxes="boxes" :start="arrived" :running="running" @rest="moving = running" />
      <AiWork v-if="view === 'work'" :running="running" :deciding="step?.step === 'decide'" />
    </div>
    <div v-else class="cols">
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
            <div v-if="!l.item" class="unsure"><span class="truncate" :title="l.text">{{ l.text }}</span></div>
            <div v-else class="it" :class="{ off: !ticked(l.item) }">
              <Checkbox :model-value="ticked(l.item)" @update:model-value="tick([l.item], $event)" />
              <ItemHint :item="l.item" :more="[whyText(l.item.reason), answerOf(l.item)?.what ?? '']">
                <AppIcon :file="l.item.iconFile" :name="l.item.name" :size="20" :radius="l.item.kind === 'site' ? 10 : 4" outline />
                <span class="tx">
                  <span class="nm truncate">{{ l.item.name }}</span>
                  <span class="sb truncate">{{ [l.item.about === l.item.name ? "" : l.item.about, whyText(l.item.reason)].filter(Boolean).join(" · ") }}</span>
                </span>
              </ItemHint>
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

    <div v-if="plan && (running || left || answered.length)" class="decide">
      <Icon name="zap" :size="15" class="di" />
      <span class="dt" aria-live="polite">
        <b>{{ aiTitle }}</b>
        <span v-if="aiSub" :class="{ wrong }">{{ aiSub }}</span>
      </span>
      <Button v-if="retry" size="sm" @click="retry()">{{ tx(isOwn ? "sort.ai.go.key" : "set.sort.ai.enter") }}</Button>
      <Button v-for="v in others" :key="v" size="sm" variant="ghost" :disabled="loading" @click="show(v)">{{ tx(v === "work" ? "sort.ai.work" : "sort.ai.boxes") }}</Button>
      <Button v-if="running" size="sm" @click="stopAi">{{ tx("sort.ai.stop") }}</Button>
      <Button v-if="!running && view !== 'list'" size="sm" :disabled="moving" @click="view = 'list'">{{ tx("sort.ai.list") }}</Button>
      <Button v-else-if="!running && open4ai.length" size="sm" :variant="left ? 'outline' : 'ghost'" :disabled="loading || !!busy" @click="askAi">{{ tx(left ? "sort.ai" : "sort.ai.again") }}</Button>
    </div>

    <Checkbox v-if="view === 'list'" v-model="choice.countSites" :disabled="!plan" class="share">
      <span>{{ tx("sort.share") }}</span>
      <span class="sd">{{ tx("sort.share.d") }}</span>
    </Checkbox>

    <template #footer>
      <div class="sum">
        <b v-if="plan && !loading" class="truncate" :title="summary">{{ summary }}</b>
        <p class="truncate" :title="tx('sort.note')">{{ tx("sort.note") }}</p>
      </div>
      <Button :disabled="!!busy" @click="open = false">{{ tx("common.cancel") }}</Button>
      <Button v-if="forSwitch && chosen.length" :disabled="!!busy || running" :loading="busy === 'switch'" @click="onlyNew">{{ tx("sort.auto.only") }}</Button>
      <Button variant="primary" :loading="busy === 'sort'" :disabled="!!busy || running || (!forSwitch && !chosen.length) || (loading && !!chosen.length)" @click="sort">
        {{ !chosen.length ? tx(forSwitch ? "sort.auto.go" : "sort.go") : tn(forSwitch ? "sort.auto.both" : "sort.goN", chosen.length) }}
      </Button>
    </template>
  </Dialog>
  <AiStartDialog v-if="asking && ai" :count="left || open4ai.length" :ai="ai" :rest="restName" @go="decide" @key="openAiKey(() => void askAi(), ['openai', 'custom'])" @close="asking = false" />
</template>

<style scoped>
.cols,
.stagebox {
  flex: 0 1 336px;
  min-height: 160px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}
.cols {
  display: grid;
  grid-template: minmax(0, 1fr) / 256px minmax(0, 1fr);
}
/* With the room of what is not there meanwhile. */
.stagebox {
  flex-basis: 441px;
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
.decide {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  /* two lines, also while there is only one */
  min-height: 46px;
  padding: 5px 8px 5px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}
.di {
  flex: none;
  color: var(--muted-foreground);
}
.dt {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  font-size: 11px;
  color: var(--muted-foreground);
}
.dt b {
  font-size: var(--fs-base);
  font-weight: 500;
  color: var(--foreground);
  font-variant-numeric: tabular-nums;
}
.dt .wrong {
  color: var(--destructive);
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
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  line-height: 16px;
}
.sum b {
  font-weight: 600;
}
.sum p {
  font-size: 11px;
  color: var(--muted-foreground);
}
</style>
