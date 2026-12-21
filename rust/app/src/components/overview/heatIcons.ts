// 时段热力 icon mode model (design/13-header-insights.md §9.8.4): from the batched `insight_hour_tops` rows, pick each
// cell's item (leader, ≥ 120 s per day, sticky rule for near-ties), join same-item hours into runs (capsules) and runs
// on adjacent rows whose hours overlap into regions (union-find), then place one icon per region at the left of its
// largest rectangle, plus an unlabelled icon on any other rectangle of ≥ 2 rows × 3 hours. Pure functions, no DOM.
import type { TopCell } from "../../lib/api";

/** below this many seconds per day of the row the cell gets no item (faint heat only) */
export const MIN_ITEM_PER_DAY = 120;
/** rows of many days (week / month / quarter): a per-day average of 2 min would blank most cells of a 年 view, so a
 *  bucket row needs ≥ 20 s per day of the row (≥ 2 min in total) — e.g. 10 min over a 30-day month */
export const MIN_ITEM_PER_BUCKET_DAY = 20;
/** least seconds the leader needs for a cell of `row` to get an item */
export const minItemSeconds = (days: number) => (days <= 1 ? MIN_ITEM_PER_DAY : Math.max(MIN_ITEM_PER_DAY, MIN_ITEM_PER_BUCKET_DAY * days));
/** sticky rule: a neighbour's item with ≥ this share of the leader's seconds keeps the block together */
export const STICKY = 0.8;

export interface HeatRow {
  key: string;
  /** first / last day of the row (inclusive) */
  from: string;
  to: string;
  days: number;
  /** 24 cells; null = no usage. Always null for future rows. */
  hours: (TopCell | null)[];
  future: boolean;
}

export interface Cell {
  /** chosen item, or 0 (none) */
  id: number;
  /** the chosen item's seconds in the cell (summed over the row's days) */
  seconds: number;
  /** all items in the cell (summed over the row's days; apps: each app-hour capped, so the sum may pass 3600 × days) */
  total: number;
}

export interface Run {
  row: number;
  /** hours [a, b) */
  a: number;
  b: number;
  id: number;
  region: number;
}

export interface Rect {
  row: number;
  rows: number;
  a: number;
  b: number;
}

export interface Region {
  idx: number;
  id: number;
  runs: Run[];
  /** chosen-item seconds over every cell of the region */
  seconds: number;
  /** cells in the region */
  cells: number;
  /** where the labelled icon sits (the largest rectangle) */
  main: Rect;
  /** other rectangles of ≥ 2 rows × 3 hours that get a bare icon */
  extra: Rect[];
}

export interface HeatModel {
  cells: Cell[][];
  runs: Run[];
  regions: Region[];
  /** chosen-cell counts per item, most first */
  counts: { id: number; n: number }[];
  /** cells with any usage */
  recorded: number;
}

const secOf = (c: TopCell, id: number) => c.top.find((t) => t[0] === id)?.[1] ?? (c.id === id ? c.seconds : 0);

/** Each cell's item: the leader (≥ minItemSeconds), unless the left or upper neighbour's item has ≥ 80% of the leader's
 *  seconds in this cell (then the neighbour's item; both qualify → more seconds, then lower id). */
export function chooseCells(rows: HeatRow[]): Cell[][] {
  const out: Cell[][] = [];
  rows.forEach((row, r) => {
    const line: Cell[] = [];
    for (let h = 0; h < 24; h++) {
      const c = row.future ? null : row.hours[h];
      if (!c) {
        line.push({ id: 0, seconds: 0, total: 0 });
        continue;
      }
      const lead = c.seconds;
      if (lead < minItemSeconds(row.days)) {
        line.push({ id: 0, seconds: 0, total: c.total });
        continue;
      }
      let id = c.id;
      let secs = lead;
      const cands: { id: number; s: number }[] = [];
      for (const n of [h > 0 ? line[h - 1].id : 0, r > 0 ? out[r - 1][h].id : 0]) {
        if (!n || n === c.id) continue;
        const s = secOf(c, n);
        if (s >= STICKY * lead) cands.push({ id: n, s });
      }
      // a neighbour that is the leader itself keeps the leader; otherwise the best qualifying neighbour
      const leaderIsNeighbour = (h > 0 && line[h - 1].id === c.id) || (r > 0 && out[r - 1][h].id === c.id);
      if (!leaderIsNeighbour && cands.length) {
        cands.sort((x, y) => y.s - x.s || x.id - y.id);
        id = cands[0].id;
        secs = cands[0].s;
      }
      line.push({ id, seconds: secs, total: c.total });
    }
    out.push(line);
  });
  return out;
}

/** Runs per row and regions over rows (union-find over same-item runs whose hours overlap on adjacent rows). */
export function buildModel(rows: HeatRow[], keep = 0): HeatModel {
  const cells = chooseCells(rows);
  if (keep > 0) limitItems(rows, cells, keep);
  const runs: Run[] = [];
  const byRow: Run[][] = cells.map(() => []);
  cells.forEach((line, r) => {
    let h = 0;
    while (h < 24) {
      const id = line[h].id;
      if (!id) {
        h++;
        continue;
      }
      let b = h + 1;
      while (b < 24 && line[b].id === id) b++;
      const run: Run = { row: r, a: h, b, id, region: runs.length };
      runs.push(run);
      byRow[r].push(run);
      h = b;
    }
  });
  // union-find
  const parent = runs.map((_, i) => i);
  const find = (i: number): number => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  for (let r = 1; r < byRow.length; r++)
    for (const x of byRow[r])
      for (const y of byRow[r - 1]) if (x.id === y.id && x.a < y.b && y.a < x.b) parent[find(x.region)] = find(y.region);
  const groups = new Map<number, Run[]>();
  runs.forEach((run, i) => {
    const g = find(i);
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g)!.push(run);
  });
  const regions: Region[] = [];
  for (const list of groups.values()) {
    const idx = regions.length;
    for (const run of list) run.region = idx;
    let seconds = 0;
    let n = 0;
    const inReg = new Set<string>();
    for (const run of list)
      for (let h = run.a; h < run.b; h++) {
        seconds += cells[run.row][h].seconds;
        n++;
        inReg.add(`${run.row}:${h}`);
      }
    const rects = rectangles(inReg);
    regions.push({ idx, id: list[0].id, runs: list, seconds, cells: n, main: rects[0], extra: rects.slice(1).filter((x) => x.rows >= 2 && x.b - x.a >= 3).slice(0, 3) });
  }
  const cnt = new Map<number, number>();
  let recorded = 0;
  cells.forEach((line, r) =>
    line.forEach((c, h) => {
      if (rows[r].future) return;
      if (c.total > 0 || rows[r].hours[h]) recorded++;
      if (c.id) cnt.set(c.id, (cnt.get(c.id) ?? 0) + 1);
    }),
  );
  const counts = [...cnt.entries()].map(([id, n]) => ({ id, n })).sort((a, b) => b.n - a.n || a.id - b.id);
  return { cells, runs, regions, counts, recorded };
}

/** Dense views (年 / long 自定义): only the `keep` items that lead the most cells keep their own blocks, so a year of
 *  sites does not turn into confetti of one-off letter avatars. A cell led by any other item takes the best kept item
 *  among its top entries when that one has ≥ half the leader's seconds (and the cell minimum); otherwise the cell
 *  shows no item (the quiet "a little use" fill; the tooltip still lists its top 3). */
function limitItems(rows: HeatRow[], cells: Cell[][], keep: number) {
  const cnt = new Map<number, number>();
  for (const line of cells) for (const c of line) if (c.id) cnt.set(c.id, (cnt.get(c.id) ?? 0) + 1);
  if (cnt.size <= keep) return;
  const kept = new Set([...cnt.entries()].sort((a, b) => b[1] - a[1] || a[0] - b[0]).slice(0, keep).map(([id]) => id));
  cells.forEach((line, r) =>
    line.forEach((c, h) => {
      if (!c.id || kept.has(c.id)) return;
      const src = rows[r].hours[h];
      const min = minItemSeconds(rows[r].days);
      const alt = src?.top.filter(([id, s]) => kept.has(id) && s >= 0.5 * c.seconds && s >= min).sort((a, b) => b[1] - a[1] || a[0] - b[0])[0];
      if (alt) {
        c.id = alt[0];
        c.seconds = alt[1];
      } else {
        c.id = 0;
        c.seconds = 0;
      }
    }),
  );
}

/** Greedy rectangle cover of a cell set ("row:hour"): repeatedly take the largest rectangle (grow right, then down;
 *  ties → the squarer one), largest first; after the first, only blocks of ≥ 2 rows × 3 hours (bare icons). */
function rectangles(set: Set<string>): Rect[] {
  let maxR = 0;
  for (const k of set) maxR = Math.max(maxR, Number(k.split(":")[0]));
  const R = maxR + 2;
  const g = new Uint8Array(R * 24);
  for (const k of set) {
    const [r, h] = k.split(":").map(Number);
    g[r * 24 + h] = 1;
  }
  const has = (r: number, h: number) => r < R && h < 24 && g[r * 24 + h] === 1;
  const out: Rect[] = [];
  let left = set.size;
  while (left > 0) {
    let best: Rect | null = null;
    let bestArea = 0;
    let bestSq = 0;
    for (let r = 0; r < R; r++)
      for (let h = 0; h < 24; h++) {
        if (!has(r, h)) continue;
        let b = h;
        while (has(r, b)) b++;
        // every width from the full run down, each grown downwards as far as the whole width allows
        for (let w = b - h; w >= 1; w--) {
          let rows = 1;
          for (;;) {
            let ok = true;
            for (let x = h; x < h + w; x++) if (!has(r + rows, x)) { ok = false; break; }
            if (!ok) break;
            rows++;
          }
          const area = rows * w;
          const sq = Math.min(rows, w) / Math.max(rows, w);
          if (area > bestArea || (area === bestArea && sq > bestSq)) {
            best = { row: r, rows, a: h, b: h + w };
            bestArea = area;
            bestSq = sq;
          }
        }
      }
    if (!best || (out.length && bestArea < 6)) break;
    out.push(best);
    for (let r = best.row; r < best.row + best.rows; r++)
      for (let h = best.a; h < best.b; h++) {
        g[r * 24 + h] = 0;
        left--;
      }
  }
  return out;
}

/** Fill step 1..3 by seconds per day of the cell (all items). */
export function stepOf(total: number, days: number): 1 | 2 | 3 {
  const v = total / Math.max(1, days);
  return v < 20 * 60 ? 1 : v < 45 * 60 ? 2 : 3;
}
