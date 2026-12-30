// Sorting by the category library (tai-core `sorter.rs`, `resort.rs`): 整理未分类, the switch for new apps and websites,
// 重新整理全部, 换成系统分类, 撤销, and the key for 让 AI 判断 (`decide.rs`). Any page opens the dialogs mounted in App.vue
// with `openSort()`, `openResort()`, `openSystemCats()` and `openAiKey()`.
import { listen } from "@tauri-apps/api/event";
import { computed, ref, shallowRef } from "vue";
import type { Router } from "vue-router";
import { t, tn } from "../i18n";
import { dateText } from "../i18n/fmt";
import { api, isTauri, type AiProvider, type AiStatus, type Decided, type SortBatch, type SortChoice, type SortGoal, type SortIdea, type SortPlan } from "./api";
import { logError } from "./errlog";
import { lookedUp } from "./lookUp";
import { fail, state, toast } from "./store";
import { confirm } from "./ui";

/** Set while the dialog is open. `forSwitch`: it was opened by turning the switch on. `ai`: it begins with 让 AI 判断. */
export const sortReq = ref<{ forSwitch: boolean; ai: boolean } | null>(null);
export function openSort(forSwitch = false, ai = false) {
  sortReq.value = { forSwitch, ai };
}

/** Set while the dialog of 重新整理全部 is open. */
export const resortOpen = ref(false);
export function openResort() {
  resortOpen.value = true;
}
/** Set while the question of 换成系统分类 is open. */
export const systemCatsOpen = ref(false);
export function openSystemCats() {
  systemCatsOpen.value = true;
}

/** What the dialogs begin with: the choice of the last time. */
export function useChoice() {
  const s = state.config?.Sorting;
  const choice = ref<SortChoice>({ set: s?.Set ?? "", own: [], countSites: !!s?.CountSites });
  async function loadSets() {
    const all = await api.sortOptions();
    const x = all.find((o) => o.id === choice.value.set) ?? all[0];
    choice.value = { ...choice.value, set: x.id, own: x.own };
  }
  return { choice, loadSets };
}

// ------------------------------------------------------------------ 让 AI 判断
/** What it has found, and what the user has changed in the list. It is paid for: closing the dialog does not lose it. By
 * kind and id of the item. */
export const kept = {
  decided: shallowRef(new Map<string, Decided>()),
  /** The run that asks for these once more was stopped: they still have the answer of before. */
  again: shallowRef(new Set<string>()),
  /** New categories a model has thought of. */
  ideas: shallowRef<SortIdea[]>([]),
  /** Their pictures, and that of `REST`, are saved with the list. */
  drawn: new Map<string, Blob>(),
  restIcon: shallowRef(""),
  /** The run that was stopped had thought of them: the next one goes on with it. */
  thought: false,
  /** Ticked or not, where it differs from the plan. */
  ticks: ref(new Map<string, boolean>()),
  /** Another category than the one of the plan. */
  goals: ref(new Map<string, SortGoal>()),
  names: new Map<string, string>(),
};
/** After a backup is put back an id can be the one of another item. */
export function keepOnly(p: SortPlan) {
  const others: string[] = [];
  for (const i of [...p.items, ...p.unknown]) {
    const k = i.kind + i.id;
    if ((kept.names.get(k) ?? i.about) !== i.about) others.push(k);
    kept.names.set(k, i.about);
  }
  if (!others.length) return;
  lookedUp.reset();
  const without = <T>(m: Map<string, T>) => new Map([...m].filter(([k]) => !others.includes(k)));
  kept.decided.value = without(kept.decided.value);
  kept.ticks.value = without(kept.ticks.value);
  kept.goals.value = without(kept.goals.value);
  kept.again.value = new Set([...kept.again.value].filter((k) => !others.includes(k)));
}

/** The key of the category for what fits nowhere, tai-core `sorter.rs`. */
export const REST = "rest";
/** What is left for it: the library does not know it or is not sure of it, and the user does not ignore it. */
export const forAi = (p: SortPlan) => [...p.items.filter((i) => !i.sure), ...p.unknown].filter((i) => !i.ignored);
export const aiName = (p: AiProvider) => ({ openai: "OpenAI", jev: "Jev", custom: t("ai.own") })[p];
export const ai = ref<AiStatus | null>(null);
/** Last characters of the key that is used, "" = it needs none; undefined = there is no service. */
export const aiKeyEnd = computed(() => ai.value?.keys[ai.value.provider]);
export async function loadAi() {
  if (!isTauri) return;
  try {
    ai.value = await api.aiStatus();
  } catch (e) {
    fail(e);
  }
}
/** Set while the dialog for the key is open. `then`: when there is a key that works. `only`: it has to be of one of these services. */
export const aiKeyReq = shallowRef<{ then?: () => void; only?: AiProvider[] } | null>(null);
export function openAiKey(then?: () => void, only?: AiProvider[]) {
  aiKeyReq.value = { then, only };
}
/** The row in the settings. */
export const aiText = () => {
  const s = ai.value;
  if (!s || aiKeyEnd.value === undefined) return t("set.sort.ai.off");
  return s.provider === "custom" ? t("set.sort.ai.own", { x: s.own?.model ?? "" }) : t("set.sort.ai.on", { name: aiName(s.provider), x: aiKeyEnd.value || "…" });
};

/** The switch. On: the list of what has no category comes first, and turns it on when it is confirmed. */
export async function setAutoSort(on: boolean) {
  if (on) return openSort(true);
  try {
    const s = await api.setSorting(false);
    if (state.config) state.config.Sorting = s;
  } catch (e) {
    fail(e);
  }
}

export async function setSortNotice(on: boolean) {
  try {
    const s = await api.setSortNotice(on);
    if (state.config) state.config.Sorting = s;
  } catch (e) {
    fail(e);
  }
}
/** A notification was clicked: the page of what it was about. It may have waited for this window. */
export async function watchOpen(router: Router) {
  const go = async () => {
    const path = await api.takeOpen();
    if (path) void router.push(path);
  };
  try {
    await listen("tai://open", () => void go().catch((e) => logError("open", e)));
    await go();
  } catch (e) {
    logError("open", e);
  }
}

/** The runs that can be taken back, newest first. */
export const batches = ref<SortBatch[]>([]);
let calls = 0;
export async function loadBatches() {
  if (!isTauri) return;
  const mine = ++calls;
  try {
    const v = await api.sortBatches();
    if (mine === calls) batches.value = v;
  } catch (e) {
    fail(e);
  }
}
export const undoTitle = (b: SortBatch) => t(b.fresh ? "sort.undo.fresh" : `sort.undo.${b.kind}`);
/** Date and number of a run. */
export function batchFacts(b: SortBatch): string {
  const [day, time] = b.at.split(" ");
  const n = tn("sort.nItems", b.items);
  if (b.kind === "auto") return t("sort.batch.since", { date: dateText("date.iso", day), n });
  return t("sort.batch.at", { date: dateText("date.iso", day), time: (time ?? "").slice(0, 5), n });
}

/** Take a run back, without a question. */
export async function undoBatch(id: number) {
  const r = await api.sortUndo(id);
  const text = [r.items ? tn("sort.undone", r.items) : t("common.undone"), r.later ? tn("sort.undone.later", r.later) : "", r.kept ? tn("sort.undone.kept", r.kept) : ""];
  toast(text.filter(Boolean).join(t("common.clauseSep")));
  await loadBatches();
}
export async function askUndo(b: SortBatch) {
  const text = [batchFacts(b), t("sort.undo.ask"), b.kind === "all" ? t(b.fresh ? "sort.undo.fresh.d" : "sort.undo.all.d") : "", b.kind === "auto" && state.config?.Sorting?.IsEnabled ? t("sort.undo.off") : ""].filter(Boolean).join("\n");
  if (!(await confirm(undoTitle(b), text, { ok: t("common.undo") }))) return;
  try {
    await undoBatch(b.id);
  } catch (e) {
    fail(e);
  }
}

const WHY = ["name", "folder", "product", "similar", "engine", "domain", "word", "rule", "follow", "with", "local", "withheld", "browser", "installer", "unknown", "nofit", "ai"] as const;
/** Why an item goes into its category; `reason` = `code` or `code:text` from tai-core. */
export function whyText(reason: string): string {
  const i = reason.indexOf(":");
  const code = WHY.find((w) => w === (i < 0 ? reason : reason.slice(0, i)));
  return code ? t(`sort.why.${code}`, { x: i < 0 ? "" : reason.slice(i + 1) }) : "";
}
