// Sorting by the category library (tai-core `sorter.rs`, `resort.rs`): 整理未分类, the switch for new apps and websites,
// 重新整理全部, 撤销. Any page opens the dialogs mounted in App.vue with `openSort()` and `openResort()`.
import { ref } from "vue";
import { t, tn } from "../i18n";
import { dateText } from "../i18n/fmt";
import { api, isTauri, type SortBatch, type SortChoice } from "./api";
import { fail, state, toast } from "./store";
import { confirm } from "./ui";

/** Set while the dialog is open. `forSwitch`: it was opened by turning the switch on. */
export const sortReq = ref<{ forSwitch: boolean } | null>(null);
export function openSort(forSwitch = false) {
  sortReq.value = { forSwitch };
}

/** Set while the dialog of 重新整理全部 is open. */
export const resortOpen = ref(false);
export function openResort() {
  resortOpen.value = true;
}

/** The choice of the last time. */
export function lastChoice(): SortChoice {
  const s = state.config?.Sorting;
  return { set: s?.Set ?? "", own: [...(s?.Own ?? [])], countSites: !!s?.CountSites };
}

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
  toast([r.items ? tn("sort.undone", r.items) : t("common.undone"), r.kept ? tn("sort.undone.kept", r.kept) : ""].filter(Boolean).join(t("common.clauseSep")));
  await loadBatches();
}
export async function askUndo(b: SortBatch) {
  const text = [batchFacts(b), t("sort.undo.ask"), b.kind === "all" ? t("sort.undo.all.d") : "", b.kind === "auto" && state.config?.Sorting?.IsEnabled ? t("sort.undo.off") : ""].filter(Boolean).join("\n");
  if (!(await confirm(t(`sort.undo.${b.kind}`), text, { ok: t("common.undo") }))) return;
  try {
    await undoBatch(b.id);
  } catch (e) {
    fail(e);
  }
}

const WHY = ["name", "folder", "product", "similar", "engine", "domain", "word", "rule", "follow", "with"] as const;
/** Why an item goes into its category; `reason` = `code` or `code:text` from tai-core. */
export function whyText(reason: string): string {
  const i = reason.indexOf(":");
  const code = WHY.find((w) => w === (i < 0 ? reason : reason.slice(0, i)));
  return code ? t(`sort.why.${code}`, { x: i < 0 ? "" : reason.slice(i + 1) }) : "";
}
