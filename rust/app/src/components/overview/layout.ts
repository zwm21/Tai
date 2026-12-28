// Cards on the overview as the user arranged them (discussion 450): rectangles on a fine grid, 96 columns wide and 96 rows
// for one screen (more rows scroll). Cards that touch share their border: moving it changes both sides, so the board stays
// filled. Pure functions, each returns a new list.

export interface Rect { x: number; y: number; w: number; h: number }
export interface Box extends Rect { id: string }
/** Least size of a card, in cells. */
export type Min = (id: string) => [w: number, h: number];
export type Side = "l" | "r" | "t" | "b";

export const N = 96;

const copy = <T extends Box>(l: T[]) => l.map((b) => ({ ...b }));
/** x and y exchanged: what is written for the width also does the height. */
const flip = <T extends Box>(l: T[]) => l.map((b) => ({ ...b, x: b.y, y: b.x, w: b.h, h: b.w }));
const flipMin = (min: Min): Min => (id) => [min(id)[1], min(id)[0]];
const beside = (a: Rect, b: Rect) => a.y < b.y + b.h && b.y < a.y + a.h;
const hits = (a: Rect, b: Rect) => beside(a, b) && a.x < b.x + b.w && b.x < a.x + a.w;
export const rowsOf = (l: Rect[]) => Math.max(0, ...l.map((b) => b.y + b.h));

/** Moves the border `seed` has on its left or right to `to`, with every card on it. Cards in the way become narrower; at
 *  their least width they push the next border on. false = there is no room (the list is then half changed). */
function shift(list: Box[], seed: Box, side: "l" | "r", to: number, min: Min, limit: number): boolean {
  const e = side === "r" ? seed.x + seed.w : seed.x;
  if (to === e) return true;
  if (to < 0 || to > limit) return false;
  const L = new Set<Box>();
  const R = new Set<Box>();
  (side === "r" ? L : R).add(seed);
  for (let more = true; more; ) {
    more = false;
    for (const b of list)
      for (const [own, other, on] of [[L, R, b.x + b.w === e], [R, L, b.x === e]] as const)
        if (on && !own.has(b) && [...other].some((o) => beside(o, b))) {
          own.add(b);
          more = true;
        }
  }
  const right = to > e;
  for (const b of right ? R : L) {
    const least = min(b.id)[0];
    if ((right ? b.x + b.w - to : to - b.x) < least && !shift(list, b, right ? "r" : "l", right ? to + least : to - least, min, limit)) return false;
  }
  // the growing cards may reach over an empty place to cards that are not on this border
  for (;;) {
    const far = list.find((b) => !L.has(b) && !R.has(b) && [...(right ? L : R)].some((o) => beside(o, b)) && (right ? b.x > e && b.x < to : b.x + b.w < e && b.x + b.w > to));
    if (!far) break;
    if (!shift(list, far, right ? "l" : "r", to, min, limit)) return false;
  }
  for (const b of L) b.w = to - b.x;
  for (const b of R) {
    b.w += b.x - to;
    b.x = to;
  }
  return true;
}

/** Cards that lie on others move down; `first` keeps its place. */
function settle<T extends Box>(list: T[], first?: Box): T[] {
  const done: Box[] = first ? [first] : [];
  for (const b of list.filter((x) => x !== first).sort((p, q) => p.y - q.y || p.x - q.x)) {
    for (let on; (on = done.find((d) => hits(d, b))); ) b.y = on.y + on.h;
    done.push(b);
  }
  return close(list);
}
/** Rows without any card go. */
function close<T extends Box>(list: T[]): T[] {
  let end = 0;
  let off = 0;
  for (const b of [...list].sort((p, q) => p.y - q.y)) {
    if (b.y - off > end) off = b.y - end;
    b.y -= off;
    end = Math.max(end, b.y + b.h);
  }
  return list;
}

/** A list from the settings file. Cards `is` does not know go; what cannot be a board is none. */
export function readBoxes(v: unknown, is: (id: string) => boolean): Box[] | undefined {
  if (!Array.isArray(v)) return;
  const list: Box[] = [];
  for (const b of v) {
    if (typeof b?.id !== "string" || !is(b.id) || list.some((k) => k.id === b.id)) continue;
    const [x, y, w, h] = [b.x, b.y, b.w, b.h].map((n) => (Number.isInteger(n) ? (n as number) : -1));
    if (x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= N && y + h <= 100 * N) list.push({ id: b.id, x, y, w, h });
  }
  if (v.length && !list.length) return;
  return list.some((a, i) => list.some((b, k) => k > i && hits(a, b))) ? settle(list) : list;
}

const filled = (l: Rect[]) => l.reduce((s, b) => s + b.w * b.h, 0) === N * rowsOf(l);
/** A board without empty places does not get any: the cards next to one grow into it, `keep` last. */
function mend<T extends Box>(before: T[], list: T[], keep?: string): T[] {
  if (!filled(before) || filled(list)) return list;
  const rows = rowsOf(list);
  const free = (r: Rect) => r.x >= 0 && r.y >= 0 && r.x + r.w <= N && r.y + r.h <= rows && !list.some((b) => hits(b, r));
  const grow = (b: Box) => {
    let any = false;
    if (free({ x: b.x + b.w, y: b.y, w: 1, h: b.h })) any = !!++b.w;
    if (free({ x: b.x - 1, y: b.y, w: 1, h: b.h })) [b.x, b.w, any] = [b.x - 1, b.w + 1, true];
    if (free({ x: b.x, y: b.y + b.h, w: b.w, h: 1 })) any = !!++b.h;
    if (free({ x: b.x, y: b.y - 1, w: b.w, h: 1 })) [b.y, b.h, any] = [b.y - 1, b.h + 1, true];
    return any;
  };
  const own = list.filter((b) => b.id === keep);
  const others = list.filter((b) => b.id !== keep);
  while (others.map(grow).some(Boolean) || own.map(grow).some(Boolean));
  return list;
}

/** Pulls the right / left (`dx` 1 / -1) and the lower / upper (`dy`) border of a card to `x` / `y`. */
export function resize<T extends Box>(from: T[], id: string, dx: number, dy: number, x: number, y: number, min: Min): T[] {
  const along = (list: T[], d: number, to: number, m: Min, limit: number): T[] => {
    const b = list.find((k) => k.id === id)!;
    const least = m(id)[0];
    const at = d > 0 ? Math.min(limit, Math.max(b.x + least, to)) : Math.max(0, Math.min(b.x + b.w - least, to));
    const next = copy(list);
    const own = next.find((k) => k.id === id)!;
    if (shift(next, own, d > 0 ? "r" : "l", at, m, limit)) return next;
    // no room on this line although all are at their least width: the others go below
    const grows = d > 0 ? at > b.x + b.w : at < b.x;
    if (!grows || limit !== N) return list;
    const free = copy(list);
    const me = free.find((k) => k.id === id)!;
    me.w = d > 0 ? at - me.x : me.x + me.w - at;
    if (d < 0) me.x = at;
    for (const k of free) {
      const left = d > 0 ? k.x + k.w - at : at - k.x;
      if (k === me || !hits(k, me) || left < m(k.id)[0]) continue;
      if (d > 0) k.x = at;
      k.w = left;
    }
    return mend(list, settle(free, me), id);
  };
  let list = from;
  if (dx) list = along(list, dx, x, min, N);
  if (dy) list = flip(along(flip(list), dy, y, flipMin(min), Infinity));
  return list;
}

/** The cards that exactly fill a rectangle as wide as `hole` (its rows), next to its left or right side. */
function block(list: Box[], hole: Rect, edge: number, dir: 1 | -1): { cards: Box[]; edge: number } | null {
  let far = edge;
  for (;;) {
    const area: Rect = dir > 0 ? { x: edge, y: hole.y, w: Math.max(1, far - edge), h: hole.h } : { x: Math.min(far, edge - 1), y: hole.y, w: Math.max(1, edge - far), h: hole.h };
    const cards = list.filter((b) => hits(area, b));
    if (!cards.length || cards.some((b) => b.y < hole.y || b.y + b.h > hole.y + hole.h || (dir > 0 ? b.x < edge : b.x + b.w > edge))) return null;
    const next = dir > 0 ? Math.max(...cards.map((b) => b.x + b.w)) : Math.min(...cards.map((b) => b.x));
    if (next === far) return cards.reduce((s, b) => s + b.w * b.h, 0) === Math.abs(far - edge) * hole.h ? { cards, edge: far } : null;
    far = next;
  }
}
/** The cards of the same rows share the free place, each in proportion to its width. false = none fits exactly. */
function share(list: Box[], hole: Rect): boolean {
  const cards: Box[] = [];
  let [x0, x1] = [hole.x, hole.x + hole.w];
  for (let b; (b = block(list, hole, x0, -1)); x0 = b.edge) cards.push(...b.cards);
  for (let b; (b = block(list, hole, x1, 1)); x1 = b.edge) cards.push(...b.cards);
  if (!cards.length) return false;
  const k = (x1 - x0) / (x1 - x0 - hole.w);
  const at = (x: number) => x0 + Math.round((x <= hole.x ? x - x0 : x - x0 - hole.w) * k);
  for (const b of cards) {
    const end = at(b.x + b.w);
    b.x = at(b.x);
    b.w = end - b.x;
  }
  return true;
}
export function remove<T extends Box>(from: T[], id: string): T[] {
  const hole = from.find((b) => b.id === id)!;
  const list = copy(from.filter((b) => b.id !== id));
  if (!list.length || share(list, hole)) return close(list);
  const over = flip(list);
  return share(over, flip([hole])[0]) ? close(flip(over)) : mend(from, close(list));
}

/** `b` beside / above / below the card `on`, which gives half of its place. */
function split<T extends Box>(list: T[], b: T, on: string, side: Side, min: Min): T[] {
  if (side === "t" || side === "b") {
    // downwards there is always room
    const l = flip(list);
    const t = l.find((k) => k.id === on)!;
    const [a, c] = [min(b.id)[1], min(on)[1]];
    if (t.w < a + c) shift(l, t, "r", t.x + a + c, flipMin(min), Infinity);
    const w = Math.max(a, Math.min(t.w - c, Math.round(t.w / 2)));
    const n = { ...b, x: side === "t" ? t.x : t.x + t.w - w, y: t.y, w, h: t.h };
    if (side === "t") t.x += w;
    t.w -= w;
    return flip([...l, n]);
  }
  const [a, c] = [min(b.id)[0], min(on)[0]];
  for (const way of ["", "r", "l"] as const) {
    const l = copy(list);
    const t = l.find((k) => k.id === on)!;
    if (way && !shift(l, t, way, way === "r" ? t.x + a + c : t.x + t.w - a - c, min, N)) continue;
    if (t.w < a + c) continue;
    const w = Math.max(a, Math.min(t.w - c, Math.round(t.w / 2)));
    const n = { ...b, x: side === "l" ? t.x : t.x + t.w - w, y: t.y, w, h: t.h };
    if (side === "l") t.x += w;
    t.w -= w;
    return [...l, n];
  }
  return split(list, b, on, side === "l" ? "t" : "b", min);
}
/** `b` along a whole side of the board; the others move together, or down when they would become too small. */
function dock<T extends Box>(list: T[], b: T, side: Side, min: Min): T[] {
  const tall = side === "l" || side === "r";
  const l = tall ? copy(list) : flip(list);
  const m = tall ? min : flipMin(min);
  const all = tall ? N : Math.max(N, rowsOf(list));
  const own = Math.max(m(b.id)[0], Math.min(Math.round(all / 2), tall ? b.w : b.h));
  const first = side === "l" || side === "t";
  const at = (x: number) => (first ? own : 0) + Math.round((x * (all - own)) / all);
  const next = l.map((k) => ({ ...k, x: at(k.x), w: at(k.x + k.w) - at(k.x) }));
  const n = { ...b, x: first ? 0 : all - own, y: 0, w: own, h: tall ? Math.max(N, rowsOf(list)) : N };
  if (next.every((k) => k.w >= m(k.id)[0])) return tall ? [...next, n] : flip([...next, n]);
  if (tall) return dock(list, b, first ? "t" : "b", min);
  return flip([...l.map((k) => ({ ...k, x: k.x + (first ? own : 0) })), { ...n, x: first ? 0 : rowsOf(list) }]);
}

/** The largest free rectangle around a cell. */
export function hole(list: Box[], x: number, y: number, rows: number): Rect | null {
  const free = (r: Rect) => r.x >= 0 && r.y >= 0 && r.x + r.w <= N && r.y + r.h <= rows && !list.some((b) => hits(b, r));
  let best: Rect | null = null;
  for (const order of ["lrtb", "tblr"]) {
    const r = { x, y, w: 1, h: 1 };
    if (!free(r)) return null;
    for (const s of order)
      for (;;) {
        const n = { ...r };
        if (s === "l" || s === "t") n[s === "l" ? "x" : "y"]--;
        n[s === "l" || s === "r" ? "w" : "h"]++;
        if (!free(n)) break;
        Object.assign(r, n);
      }
    if (!best || r.w * r.h > best.w * best.h) best = r;
  }
  return best;
}

/** Where a card is dropped: on another card (its side, or the middle: change places), on a side of the board, in an empty place. */
export type Drop = { on: string; side: Side | "c" } | { edge: Side } | { place: Rect };

export function drop<T extends Box>(from: T[], b: T, d: Drop, min: Min): T[] {
  const there = from.some((k) => k.id === b.id);
  if ("on" in d && d.side === "c" && there) {
    const list = copy(from);
    const [p, q] = [list.find((k) => k.id === b.id)!, list.find((k) => k.id === d.on)!];
    [p.x, p.y, p.w, p.h, q.x, q.y, q.w, q.h] = [q.x, q.y, q.w, q.h, p.x, p.y, p.w, p.h];
    return grown(list, min);
  }
  const rest = there ? remove(from, b.id) : copy(from);
  if (!rest.length) return [{ ...b, x: 0, y: 0 }];
  if ("place" in d) {
    const list = [...rest, { ...b, ...d.place }];
    return settle(list, list[list.length - 1]);
  }
  if ("edge" in d) return grown(dock(rest, b, d.edge, min), min);
  const t = rest.find((k) => k.id === d.on)!;
  return grown(split(rest, b, d.on, d.side === "c" ? (t.w > t.h ? "r" : "b") : d.side, min), min);
}
/** Cards that got too little get their least size. */
function grown<T extends Box>(list: T[], min: Min): T[] {
  for (const { id } of list) {
    const b = list.find((k) => k.id === id)!;
    const [w, h] = min(id);
    if (b.w < w) list = resize(list, id, b.x + w <= N ? 1 : -1, 0, b.x + w <= N ? b.x + w : b.x + b.w - w, 0, min);
    const c = list.find((k) => k.id === id)!;
    if (c.h < h) list = resize(list, id, 0, 1, 0, c.y + h, min);
  }
  return list;
}

/** A new card without a chosen place: the largest empty place, else below the others. */
export function add<T extends Box>(from: T[], b: T, min: Min): T[] {
  const rows = Math.max(N, rowsOf(from));
  const [w, h] = min(b.id);
  let best: Rect | null = null;
  // an empty place begins at the border of a card or of the board
  for (const y of new Set([0, ...from.map((k) => k.y + k.h)]))
    for (const x of new Set([0, ...from.map((k) => k.x + k.w)])) {
      const r = hole(from, x, y, rows);
      if (r && r.w >= w && r.h >= h && (!best || r.w * r.h > best.w * best.h)) best = r;
    }
  const n = best ? { ...b, x: best.x, y: best.y, w: Math.min(best.w, Math.max(b.w, w)), h: Math.min(best.h, Math.max(b.h, h)) } : { ...b, x: 0, y: rowsOf(from) };
  // what would remain too narrow for another card belongs to this one
  if (best && best.w - n.w < w) n.w = best.w;
  if (best && best.h - n.h < h) n.h = best.h;
  return [...copy(from), n];
}

/** The same cards for a window in which some would be too small: in reading order, each at the first place with room. */
export function reflow<T extends Box>(from: T[], min: Min): T[] {
  const list: T[] = [];
  for (const b of [...from].sort((p, q) => p.y - q.y || p.x - q.x)) {
    const w = Math.min(N, Math.max(b.w, min(b.id)[0]));
    const n = { ...b, w, h: Math.max(b.h, min(b.id)[1]) };
    const [xs, ys] = [[0, ...list.map((k) => k.x + k.w)], [0, ...list.map((k) => k.y + k.h)]].map((v) => [...new Set(v)].sort((p, q) => p - q));
    find: for (n.y of ys) for (n.x of xs) if (n.x + w <= N && !list.some((k) => hits(k, n))) break find;
    list.push(n);
  }
  return mend(from, list);
}
