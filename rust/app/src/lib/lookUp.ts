// What happens during 让 AI 判断 (`tai://ai`), for components/AiWork.vue: what is asked at the moment, what came out, what
// the model thinks, and the categories it is writing. It can be read again until Tai ends or the next run begins; nothing is written to the disk.
import { listen } from "@tauri-apps/api/event";
import { computed, ref, shallowRef } from "vue";
import { t } from "../i18n";
import { isTauri, type AiNews, type SortItem } from "./api";
import { logError } from "./errlog";

/** One request, or one page; there are several at one time. */
export interface Lane {
  part: number;
  items: SortItem[];
  does: "ask" | "open" | "write" | "wait";
  /** The page that is read. */
  url: string;
}
export interface Find {
  item: SortItem;
  /** "" = nobody knows. */
  what: string;
}
export interface Draft {
  name: string;
  emoji: string;
  why: string;
}

/** The categories in JSON that is still being written. */
export function drafts(json: string): Draft[] {
  const out: Draft[] = [];
  let one: Partial<Record<"name" | "emoji" | "about" | "why", string>> = {};
  const add = () => {
    if (Object.keys(one).length) out.push({ name: one.name ?? "", emoji: one.emoji ?? "", why: one.why ?? "" });
    one = {};
  };
  for (const [, key, raw] of json.matchAll(/"(name|emoji|about|why)"\s*:\s*"((?:[^"\\]|\\u[0-9a-fA-F]{4}|\\[^u])*)/g)) {
    if (one[key as "name"] !== undefined) add();
    try {
      // Of an emoji there can be only the first half yet.
      one[key as "name"] = (JSON.parse(`"${raw}"`) as string).replace(/\p{Surrogate}/gu, "");
    } catch {
      one[key as "name"] = "";
    }
  }
  add();
  return out;
}

function useLookUp() {
  let run = 0;
  /** What the run asks. */
  let asked = new Map<string, SortItem>();
  const find = (kind: string, id: number) => asked.get(kind + id);
  /** By place in the view: the others stay where they are when one is over. */
  const lanes = ref<(Lane | null)[]>([]);
  /** The newest last, each item once. */
  const finds = shallowRef<Find[]>([]);
  let known = new Map<string, Find>();
  /** Dollars. */
  const spent = ref(0);
  const thoughts = ref("");
  const json = ref("");
  const written = computed(() => drafts(json.value));
  const thinks = ref(false);
  const closed = ref(false);
  const has = computed(() => lanes.value.length > 0 || thinks.value);
  const cost = computed(() => (!spent.value ? "" : spent.value < 0.01 ? t("sort.ai.does.spent.little") : t("sort.ai.does.spent", { x: spent.value.toFixed(2) })));

  function reset(items: SortItem[] = [], of = 0) {
    run = of;
    asked = new Map(items.map((i) => [i.kind + i.id, i]));
    [lanes.value, finds.value, thoughts.value, json.value] = [[], [], "", ""];
    [known, spent.value] = [new Map(), 0];
    [thinks.value, closed.value] = [false, false];
  }
  /** What is still on its way is not waited for. */
  function end() {
    lanes.value = lanes.value.map(() => null);
  }
  function set(part: number, does: Lane["does"], url = "") {
    const l = lanes.value.find((x) => x?.part === part);
    if (l) [l.does, l.url] = [does, url];
  }
  function take(v: AiNews) {
    for (const [kind, id, what] of v.step ? [] : (v.found ?? [])) {
      const item = find(kind, id);
      if (!item) continue;
      // The model can say more than the page has said.
      known.delete(kind + id);
      known.set(kind + id, { item, what });
    }
    if (!v.step) finds.value = [...known.values()];
    switch (v.step) {
      case "ask": {
        const lane: Lane = { part: v.part, items: v.items.flatMap(([kind, id]) => find(kind, id) ?? []), does: "ask", url: "" };
        const free = lanes.value.indexOf(null);
        if (free < 0) lanes.value.push(lane);
        else lanes.value[free] = lane;
        break;
      }
      case "open":
        return set(v.part, "open", v.url);
      case "write":
      case "wait":
        return set(v.part, v.step);
      case "again":
        return set(v.part, "ask");
      case "over":
        lanes.value = lanes.value.map((l) => (l?.part === v.part ? null : l));
        break;
      case "think":
        [thinks.value, thoughts.value, json.value] = [true, "", ""];
        break;
      case "thought":
        thoughts.value += v.text;
        break;
      case "text":
        json.value += v.text;
        break;
      case "closed":
        closed.value = true;
    }
  }
  /** What was under way at a stop is paid for all the same, also when the dialog is closed. */
  function pay(v: AiNews) {
    if (v.step === "spent" && v.run === run) spent.value = v.dollars;
  }
  return { lanes, finds, cost, thoughts, written, thinks, closed, has, reset, end, take, pay };
}
export const lookedUp = useLookUp();
if (isTauri) listen<AiNews>("tai://ai", (e) => lookedUp.pay(e.payload)).catch((e) => logError("ai", e));
