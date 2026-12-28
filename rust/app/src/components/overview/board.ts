// The overview as the user built it (discussion 450): which cards, where, how large, and the recipes of the own ones.
// Untouched, Overview.vue keeps its own grid; the first change takes the cards over from the places they have on screen.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Ref } from "vue";
import { t as tx } from "../../i18n";
import { api } from "../../lib/api";
import { mergeGen } from "../../lib/mergeApps";
import { fail, state, toastUndo, undoToast } from "../../lib/store";
import { add, drop, hole, N, readBoxes, reflow, remove, resize, rowsOf, type Box, type Drop, type Rect, type Side } from "./layout";
import { LIKE, readRecipe, type Recipe } from "./recipe";

export type BlockId = "a" | "i" | "b" | "e" | "f" | "d" | "n" | "t";
export const BLOCKS: BlockId[] = ["a", "i", "b", "e", "f", "d", "n", "t"];
export const isBlock = (id: string): id is BlockId => (BLOCKS as string[]).includes(id);
/** `l` / `s` = the places in wide / narrow windows; a missing one follows from the other. */
interface Saved { cards: Record<string, Recipe>; l?: Box[]; s?: Box[] }

const GAP = 8;
const PAD = 12;
/** Least height of a row: less than 96 of them fit into the smallest window. */
const MIN_U = 5.2;
/** Least size in px at which a card can still be read. */
const LEAST: Record<BlockId, [number, number]> = { a: [270, 150], i: [230, 120], b: [210, 140], e: [290, 150], f: [170, 120], d: [190, 150], n: [260, 140], t: [420, 72] };
const leastOf = (id: string, cards: Record<string, Recipe>): [number, number] => (isBlock(id) ? LEAST[id] : cards[id]?.form === "number" ? [120, 66] : [170, 104]);

const NOTHING: Saved = { cards: {} };
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
/** What the settings hold, without what this version does not know. */
function read(v: unknown): Saved {
  const o = (v && typeof v === "object" ? clone(v) : {}) as Record<string, unknown>;
  const cards: Record<string, Recipe> = {};
  for (const [id, x] of Object.entries(o.cards && typeof o.cards === "object" ? o.cards : {})) {
    const r = !isBlock(id) && readRecipe(x);
    if (r) cards[id] = r;
  }
  const [l, s] = [o.l, o.s].map((x) => readBoxes(x, (id) => isBlock(id) || id in cards));
  return { cards, ...(l && { l }), ...(s && { s }) };
}
/** The order of the keys does not count: it is another one in the file. */
const text = (v: unknown) => JSON.stringify(v, (_, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x));

// ------------------------------------------------------------------ kept while the page is away
/** `Overview` in the settings. */
const saved = shallowRef<Saved>(NOTHING);
/** What the file gets: nothing for the overview as it comes. */
const kept = (v: Saved) => (v.l || v.s ? v : null);
const past: Saved[] = [];
const next: Saved[] = [];
const steps = ref(0);
/** 撤销 after deleting a card: gone with the next change, it takes back the last one. */
let notice: typeof undoToast.value = null;
function dropNotice() {
  if (notice && undoToast.value === notice) undoToast.value = null;
  notice = null;
}
function forgetSteps() {
  past.length = next.length = steps.value = 0;
  dropNotice();
}
let writing = false;
/** Written one after the other; of several that wait, the last one. */
async function write() {
  if (writing) return;
  writing = true;
  for (let v: Saved | null = null; v !== saved.value; ) {
    v = saved.value;
    try {
      await api.setOverview(kept(v));
      if (state.config) state.config.Overview = kept(v);
    } catch (e) {
      if (v === saved.value) fail(e);
    }
  }
  writing = false;
}
function put(v: Saved) {
  dropNotice();
  saved.value = v;
  void write();
}
// The settings are read again after an import, and when a category or an app has another name.
watch(
  () => state.config?.Overview,
  (v) => {
    if (writing || text(v ?? null) === text(kept(saved.value))) return;
    saved.value = read(v);
    forgetSteps();
  },
  { immediate: true },
);
// The steps back have the old name of a category or an app in them.
watch(
  () => [state.categories, state.webCategories].map((l) => new Map(l.map((c) => [c.id, c.name]))),
  (now, was) => now.some((m, i) => [...was[i]].some(([id, name]) => m.has(id) && m.get(id) !== name)) && forgetSteps(),
);
watch(mergeGen, forgetSteps);
/** 设置 › 外观 opens the overview with the panel. */
export const askEdit = ref(false);

export interface Ghost { x: number; y: number; name: string }

export function useBoard(o: { root: Ref<HTMLElement | undefined>; board: Ref<HTMLElement | undefined>; scroller: Ref<HTMLElement | undefined>; w: Ref<number>; fullW: Ref<number>; h: Ref<number>; name: (id: string) => string }) {
  /** What is shown: the gallery to add from, or the card that is edited. */
  const panel = ref<"add" | { id: string } | null>(null);
  const small = computed(() => o.fullW.value < 1200);
  /** Beside the panel the cards keep the width they need: in small windows the board then scrolls sideways. */
  const least = computed(() => Math.min(o.fullW.value, 1100));
  const key = computed(() => (small.value ? "s" : "l"));
  const custom = computed(() => !!(saved.value.l || saved.value.s));

  // ---------------------------------------------------------------- cells and px
  const cw = computed(() => (o.w.value - 2 * PAD + GAP) / N);
  const u = computed(() => Math.max(MIN_U, (o.h.value - 2 * PAD + GAP) / N));
  const cells = (px: [number, number]): [number, number] => [Math.min(N, Math.ceil((px[0] + GAP) / ((o.fullW.value - 2 * PAD + GAP) / N))), Math.ceil((px[1] + GAP) / u.value)];
  const min = (id: string) => cells(leastOf(id, saved.value.cards));
  const px = (r: Rect) => ({ left: PAD + r.x * cw.value, top: PAD + r.y * u.value, width: r.w * cw.value - GAP, height: r.h * u.value - GAP });
  const css = (r: Rect) => Object.fromEntries(Object.entries(px(r)).map(([k, v]) => [k, `${Math.round(v * 10) / 10}px`]));

  /** While something is dragged. */
  const live = shallowRef<Box[] | null>(null);
  const settled = computed<Box[] | null>(() => {
    const own = saved.value[key.value] ?? saved.value.l ?? saved.value.s;
    if (!own) return null;
    const tight = own.some((b) => b.w < 0.8 * min(b.id)[0] || b.h < 0.8 * min(b.id)[1]);
    return tight ? reflow(own, min) : own;
  });
  const boxes = computed(() => live.value ?? settled.value);
  const on = computed(() => !!boxes.value);
  const height = computed(() => Math.floor(PAD * 2 - GAP + Math.max(N, rowsOf(boxes.value ?? [])) * u.value));

  /** The default grid in cells, read from the screen. `exact`: not rounded, it does not lie on the cells. */
  function capture(exact = false): Box[] {
    const box = o.board.value;
    if (!box) return [];
    const b0 = box.getBoundingClientRect();
    const near = exact ? (n: number) => n : Math.round;
    return [...box.querySelectorAll<HTMLElement>("[data-card]")].map((el) => {
      const r = el.getBoundingClientRect();
      const [x, y] = [near((r.left - b0.left - PAD) / cw.value), near((r.top - b0.top - PAD) / u.value)];
      return { id: el.dataset.card!, x, y, w: near((r.right - b0.left - PAD + GAP) / cw.value) - x, h: near((r.bottom - b0.top - PAD + GAP) / u.value) - y };
    });
  }
  const now = () => boxes.value ?? capture();
  /** Places of the default grid for the handles; read again when the pointer comes to the board and when its size changes. */
  const measured = shallowRef<Box[]>([]);
  const measure = () => !on.value && (measured.value = capture(true));
  watch([panel, on, o.w, o.h], () => requestAnimationFrame(() => requestAnimationFrame(measure)), { flush: "post" });
  const places = computed(() => boxes.value ?? measured.value);

  // ---------------------------------------------------------------- saving and undoing
  let typed = { id: "", at: 0 };
  /** `title`: the card whose title is being typed, one step for all of it. */
  function commit(v: Saved, title = "") {
    const more = !!title && title === typed.id && Date.now() - typed.at < 2000;
    typed = { id: title, at: Date.now() };
    if (!more) past.push(saved.value);
    if (past.length > 80) past.shift();
    next.length = 0;
    steps.value = past.length;
    put(clone(v));
  }
  function travel(from: Saved[], to: Saved[]) {
    const v = from.pop();
    if (!v) return;
    typed.id = "";
    to.push(saved.value);
    put(v);
    steps.value = past.length;
    const p = panel.value;
    if (p && p !== "add" && !(boxes.value ? boxes.value.some((b) => b.id === p.id) : isBlock(p.id))) panel.value = "add";
  }
  const undo = () => travel(past, next);
  const redo = () => travel(next, past);
  const place = (list: Box[], cards = saved.value.cards) => commit({ ...saved.value, cards, [key.value]: list });
  /** Adding and deleting also concerns the places kept for the other window width. */
  function both(list: Box[], other: (l: Box[]) => Box[], cards: Record<string, Recipe>) {
    const k = key.value === "l" ? "s" : "l";
    const own = saved.value[k];
    commit({ cards, [key.value]: list, ...(own ? { [k]: other(own) } : {}) });
  }

  // ---------------------------------------------------------------- cards
  const recipeOf = (id: string): Recipe | undefined => saved.value.cards[id] ?? LIKE[id];
  function fresh(): string {
    let n = 1;
    while (saved.value.cards[`c${n}`]) n++;
    return `c${n}`;
  }
  const sized = (id: string, r?: Recipe): Box => {
    const [w, h] = r?.form === "number" ? [16, 16] : r ? [32, 30] : [Math.round(N * 0.4), 28];
    return { id, x: 0, y: 0, w: Math.max(w, cells(leastOf(id, r ? { [id]: r } : {}))[0]), h: Math.max(h, cells(leastOf(id, r ? { [id]: r } : {}))[1]) };
  };
  /** A new card (a recipe, or a card of the default overview that was deleted) at a place, or where there is room. */
  function insert(what: Recipe | BlockId, at?: Drop): string {
    const id = typeof what === "string" ? what : fresh();
    const r = typeof what === "string" ? undefined : clone(what);
    const cards = r ? { ...saved.value.cards, [id]: r } : saved.value.cards;
    const least = (k: string) => cells(leastOf(k, cards));
    const b = sized(id, r);
    const from = now();
    const list = at && from.length ? drop(from, b, at, least) : add(from, b, least);
    both(list, (l) => add(l, b, least), cards);
    if (!at) requestAnimationFrame(() => reveal(id));
    return id;
  }
  function reveal(id: string) {
    const b = boxes.value?.find((x) => x.id === id);
    const s = o.scroller.value;
    if (!b || !s) return;
    const r = px(b);
    const into = (from: number, size: number, at: number, room: number) => (from >= at && from + size <= at + room ? at : Math.max(0, from - Math.max(12, (room - size) / 2)));
    s.scrollTo({ top: into(r.top, r.height, s.scrollTop, s.clientHeight), left: into(r.left, r.width, s.scrollLeft, s.clientWidth), behavior: "smooth" });
  }
  watch(panel, (p) => p && p !== "add" && setTimeout(() => reveal(p.id), 60));
  function del(id: string) {
    const cards = { ...saved.value.cards };
    delete cards[id];
    const name = o.name(id);
    const from = now();
    both(remove(from, id), (l) => (l.some((b) => b.id === id) ? remove(l, id) : l), cards);
    const p = panel.value;
    if (p && p !== "add" && p.id === id) panel.value = "add";
    toastUndo(tx("bd.deleted", { name }), async () => undo());
    notice = undoToast.value;
  }
  function copy(id: string) {
    const r = recipeOf(id);
    const b = now().find((x) => x.id === id);
    if (!r || !b) return;
    const s = px(b);
    return insert(r, { on: id, side: s.width > s.height ? "r" : "b" });
  }
  /** Changes a card; one of the default overview becomes a card of the user's own at the same place. */
  function edit(id: string, r: Recipe) {
    if (text(r) === text(recipeOf(id))) return;
    if (!isBlock(id)) {
      const was = saved.value.cards[id];
      const typing = was && was.title !== r.title && JSON.stringify({ ...was, title: 0 }) === JSON.stringify({ ...r, title: 0 });
      return commit({ ...saved.value, cards: { ...saved.value.cards, [id]: r } }, typing ? id : "");
    }
    const n = fresh();
    const rename = (l: Box[]) => l.map((b) => (b.id === id ? { ...b, id: n } : b));
    both(rename(now()), rename, { ...saved.value.cards, [n]: r });
    panel.value = { id: n };
  }
  function reset() {
    commit(NOTHING);
    panel.value = panel.value && "add";
  }

  // ---------------------------------------------------------------- pointer
  const ghost = ref<Ghost | null>(null);
  /** The card that is moved or resized. */
  const held = ref<string | null>(null);
  /** Where the dragged card would go, in px. */
  const target = shallowRef<Rect | null>(null);
  const point = (e: { clientX: number; clientY: number }) => {
    const b = o.board.value!.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top };
  };
  /** Follows the pointer until it is released (`end(true)`) or Esc is pressed; near the upper / lower edge the page goes on. */
  function follow(ev: PointerEvent, step: (e: PointerEvent) => void, end: (ok: boolean) => void) {
    let last = ev;
    let moved = false;
    const run = () => {
      if (!moved && Math.hypot(last.clientX - ev.clientX, last.clientY - ev.clientY) < 4) return;
      moved = true;
      step(last);
    };
    const onMove = (e: PointerEvent) => {
      last = e;
      run();
    };
    const timer = setInterval(() => {
      const s = o.scroller.value;
      if (!s || !moved) return;
      const b = s.getBoundingClientRect();
      const by = (v: number, from: number, to: number) => (v < from + 28 ? -8 : v > to - 28 ? 8 : 0);
      const [dx, dy] = [by(last.clientX, b.left, b.right), by(last.clientY, b.top, b.bottom)];
      if ((!dx && !dy) || last.clientX > b.right + 40) return;
      const was = [s.scrollLeft, s.scrollTop];
      s.scrollBy(dx, dy);
      if (s.scrollLeft !== was[0] || s.scrollTop !== was[1]) run();
    }, 16);
    const stop = (ok: boolean) => {
      clearInterval(timer);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", esc, true);
      document.documentElement.style.cursor = "";
      end(ok && moved);
    };
    const up = () => stop(true);
    const cancel = () => stop(false);
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      stop(false);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", esc, true);
  }

  /** Pulls a side or corner. The borders of the other cards attract it. */
  function pull(ev: PointerEvent, id: string, dx: number, dy: number) {
    if (ev.button !== 0) return;
    ev.preventDefault();
    ev.stopPropagation();
    const from = now();
    const b = from.find((x) => x.id === id)!;
    const p0 = point(ev);
    const e0 = [dx > 0 ? b.x + b.w : b.x, dy > 0 ? b.y + b.h : b.y];
    const lines = (a: "x" | "y", s: "w" | "h") => from.filter((k) => k !== b).flatMap((k) => [k[a], k[a] + k[s]]);
    const [xs, ys] = [lines("x", "w"), lines("y", "h")];
    const snap = (v: number, list: number[], cell: number) => {
      const near = list.reduce((m, k) => (Math.abs(k - v) < Math.abs(m - v) ? k : m), Infinity);
      return Math.abs(near - v) * cell < 9 ? near : Math.round(v);
    };
    held.value = id;
    follow(
      ev,
      (e) => {
        const p = point(e);
        live.value = resize(from, id, dx, dy, snap(e0[0] + (p.x - p0.x) / cw.value, xs, cw.value), snap(e0[1] + (p.y - p0.y) / u.value, ys, u.value), min);
      },
      (ok) => {
        const list = live.value;
        if (ok && list && JSON.stringify(list) !== JSON.stringify(from)) place(list);
        live.value = null;
        held.value = null;
      },
    );
  }

  function dropAt(e: PointerEvent, own: string | null, list: Box[]): { at: Drop; show: Rect } | null {
    const s = o.scroller.value!;
    const v = s.getBoundingClientRect();
    if (e.clientX < v.left || e.clientX > v.left + s.clientWidth || e.clientY < v.top || e.clientY > v.top + s.clientHeight) return null;
    const p = point(e);
    const rest = list.filter((b) => b.id !== own);
    const whole = { x: 0, y: 0, w: N, h: Math.max(N, rowsOf(list)) };
    const part = (b: Rect, side: Side | "c", k = 0.5): Rect =>
      side === "l" ? { ...b, w: b.w * k } : side === "r" ? { ...b, x: b.x + b.w * (1 - k), w: b.w * k } : side === "t" ? { ...b, h: b.h * k } : side === "b" ? { ...b, y: b.y + b.h * (1 - k), h: b.h * k } : b;
    const bottom = PAD + rowsOf(list) * u.value;
    const edge: Side | null = p.x < PAD + 4 ? "l" : p.x > o.w.value - PAD - 4 ? "r" : p.y < PAD + 4 ? "t" : p.y > bottom - GAP - 4 && p.y < bottom + 40 ? "b" : null;
    if (edge && rest.length) return { at: { edge }, show: part(whole, edge, 0.18) };
    const cell = { x: (p.x - PAD) / cw.value, y: (p.y - PAD) / u.value };
    const b = list.find((k) => cell.x >= k.x && cell.x < k.x + k.w && cell.y >= k.y && cell.y < k.y + k.h);
    if (!b) {
      const free = hole(rest, Math.floor(cell.x), Math.floor(cell.y), Math.max(N, rowsOf(list)));
      return free && { at: { place: free }, show: free };
    }
    if (b.id === own) return null;
    const [fx, fy] = [(cell.x - b.x) / b.w, (cell.y - b.y) / b.h];
    let side: Side | "c" = "c";
    if (own === null || Math.abs(fx - 0.5) > 0.22 || Math.abs(fy - 0.5) > 0.22) {
      const d: [number, Side][] = [[fx, "l"], [1 - fx, "r"], [fy, "t"], [1 - fy, "b"]];
      side = d.sort((p, q) => p[0] - q[0])[0][1];
    }
    return { at: { on: b.id, side }, show: part(b, side) };
  }
  /** Drags a card of the board (`id`), or a new one from the gallery. */
  function carry(ev: PointerEvent, name: string, id: string | null, done: (at: Drop) => void) {
    if (ev.button !== 0) return;
    const from = now();
    let hit: ReturnType<typeof dropAt> = null;
    follow(
      ev,
      (e) => {
        held.value = id;
        document.documentElement.style.cursor = "grabbing";
        ghost.value = { x: e.clientX, y: e.clientY, name };
        hit = dropAt(e, id, from);
        target.value = hit?.show ?? null;
      },
      (ok) => {
        ghost.value = null;
        target.value = null;
        held.value = null;
        if (ok && hit) done(hit.at);
      },
    );
  }
  const move = (ev: PointerEvent, id: string) => carry(ev, o.name(id), id, (at) => place(drop(now(), now().find((b) => b.id === id)!, at, min)));

  // ---------------------------------------------------------------- keyboard
  function key1(e: KeyboardEvent, id: string) {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    const list = now();
    const b = list.find((x) => x.id === id);
    if (!b) return;
    if (e.key === "Delete") del(id);
    else if (e.key === "Enter" && recipeOf(id)) panel.value = { id };
    else if (d && e.shiftKey) {
      const to = resize(list, id, d[0] ? 1 : 0, d[1] ? 1 : 0, b.x + b.w + 2 * d[0], b.y + b.h + 2 * d[1], min);
      if (JSON.stringify(to) !== JSON.stringify(list)) place(to);
    } else if (d) {
      const c = [d[0] > 0 ? b.x + b.w : d[0] ? b.x - 1 : b.x, d[1] > 0 ? b.y + b.h : d[1] ? b.y - 1 : b.y];
      const other = list.find((k) => c[0] >= k.x && c[0] < k.x + k.w && c[1] >= k.y && c[1] < k.y + k.h);
      if (other) place(drop(list, b, { on: other.id, side: "c" }, min));
    } else return;
    e.preventDefault();
    // the arrows also turn the period of the page
    e.stopPropagation();
  }
  const typing = (e: Event) => (e.target as HTMLElement | null)?.closest?.("input, textarea, [contenteditable]");
  function keys(e: KeyboardEvent) {
    if (typing(e) || document.querySelector("[role=dialog]")) return;
    const k = e.key.toLowerCase();
    if (e.ctrlKey && !e.altKey && (k === "z" || k === "y")) {
      if (k === "y" || e.shiftKey) redo();
      else undo();
      e.preventDefault();
    }
  }
  onMounted(() => window.addEventListener("keydown", keys));
  onBeforeUnmount(() => window.removeEventListener("keydown", keys));

  return {
    panel, custom, on, least, boxes, places, height, u, held, ghost, target, steps, small,
    css, measure, pull, move, carry, insert, del, copy, edit, reset, undo, redo, recipeOf, key: key1,
    cards: computed(() => (boxes.value ?? []).filter((b) => !isBlock(b.id) && saved.value.cards[b.id]).map((b) => ({ id: b.id, recipe: saved.value.cards[b.id] }))),
    isShown: (id: BlockId) => !boxes.value || boxes.value.some((b) => b.id === id),
    gone: computed(() => BLOCKS.filter((id) => boxes.value && !boxes.value.some((b) => b.id === id))),
    at: (id: string) => {
      const b = boxes.value?.find((x) => x.id === id);
      return b && css(b);
    },
  };
}
export type Board = ReturnType<typeof useBoard>;
