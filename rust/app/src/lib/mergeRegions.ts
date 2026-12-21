// Merged-block geometry (design 16 §7.2; the overview HeatCard icon-mode look, ported from the mock helpers
// tai_tools/cat_rd2/cands/_r4w/shape.py + _r5h/dayheat.py). A region = a 4-connected set of grid cells of ONE key,
// drawn as ONE SVG path: the cells plus the gaps between same-region neighbours (a gap crossing only when all four
// cells around it belong to the region, so an L gets one clean concave corner), outer corners rounded, inner square.
// Pure functions, no DOM. The overview HeatCard keeps its own per-cell drawing (unchanged look); new merged charts use this.

/** A grid cell: [row, col]. */
export type GridCell = [number, number];
/** Numeric key of a cell (cols < 1024). */
export const cellKey = (r: number, c: number) => r * 1024 + c;
const rowOf = (k: number) => Math.floor(k / 1024);
const colOf = (k: number) => k % 1024;

/** Axis boundaries for `n` cells: [a0, b0, a1, b1, …] (cell i spans a_i..b_i; gap i spans b_i..a_{i+1}). */
export function edges(n: number, start: number, cell: number, gap: number): number[] {
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const a = start + i * (cell + gap);
    out.push(a, a + cell);
  }
  return out;
}

/** SVG path of a region. `xs` / `ys` = boundaries (see `edges`, len 2 × cols / 2 × rows). One closed loop per outline
 *  (holes included, opposite direction → fill-rule evenodd or nonzero both work). `snap` aligns to half pixels so a
 *  1 px outline stays crisp. */
export function regionPath(cells: Iterable<GridCell>, xs: number[], ys: number[], rad = 4, snap = true): string {
  if (snap) {
    xs = xs.map((v) => Math.round(v) + 0.5);
    ys = ys.map((v) => Math.round(v) + 0.5);
  }
  const S = new Set<number>();
  for (const [r, c] of cells) S.add(cellKey(r, c));
  // atoms: (2r, 2c) = cell, (2r, 2c+1) = gap right of it, (2r+1, 2c) = gap below, (2r+1, 2c+1) = crossing
  const AK = (i: number, j: number) => i * 4096 + j;
  const fill = new Set<number>();
  for (const k of S) {
    const r = rowOf(k);
    const c = colOf(k);
    const R = S.has(cellKey(r, c + 1));
    const D = S.has(cellKey(r + 1, c));
    fill.add(AK(2 * r, 2 * c));
    if (R) fill.add(AK(2 * r, 2 * c + 1));
    if (D) fill.add(AK(2 * r + 1, 2 * c));
    if (R && D && S.has(cellKey(r + 1, c + 1))) fill.add(AK(2 * r + 1, 2 * c + 1));
  }
  // directed boundary edges (clockwise on screen) between atom vertices (i = row line, j = col line)
  const nxt = new Map<number, number[]>();
  const add = (ai: number, aj: number, bi: number, bj: number) => {
    const k = AK(ai, aj);
    const v = nxt.get(k);
    if (v) v.push(AK(bi, bj));
    else nxt.set(k, [AK(bi, bj)]);
  };
  for (const a of fill) {
    const i = Math.floor(a / 4096);
    const j = a % 4096;
    if (!fill.has(AK(i - 1, j))) add(i, j, i, j + 1);
    if (!fill.has(AK(i, j + 1))) add(i, j + 1, i + 1, j + 1);
    if (!fill.has(AK(i + 1, j))) add(i + 1, j + 1, i + 1, j);
    if (!fill.has(AK(i, j - 1))) add(i + 1, j, i, j);
  }
  const X = (j: number) => (j < xs.length ? xs[j] : xs[xs.length - 1]);
  const Y = (i: number) => (i < ys.length ? ys[i] : ys[ys.length - 1]);
  const f = (p: [number, number]) => `${p[0].toFixed(2)},${p[1].toFixed(2)}`;
  let d = "";
  for (;;) {
    const st = nxt.keys().next().value as number | undefined;
    if (st === undefined) break;
    const loop: number[] = [];
    let v: number | undefined = st;
    while (v !== undefined) {
      const outs = nxt.get(v);
      if (!outs || !outs.length) break;
      loop.push(v);
      const n = outs.shift()!;
      if (!outs.length) nxt.delete(v);
      v = n;
      if (v === st) break;
    }
    // vertices → points, collinear ones dropped
    const raw = loop.map((a) => [X(a % 4096), Y(Math.floor(a / 4096))] as [number, number]);
    const pts = raw.filter((q, k) => {
      const p = raw[(k - 1 + raw.length) % raw.length];
      const s = raw[(k + 1) % raw.length];
      return (q[0] - p[0]) * (s[1] - q[1]) - (q[1] - p[1]) * (s[0] - q[0]) !== 0;
    });
    const n = pts.length;
    if (n < 4) continue;
    const seg: { a: [number, number]; b: [number, number]; r: number }[] = [];
    for (let k = 0; k < n; k++) {
      const p = pts[(k - 1 + n) % n];
      const q = pts[k];
      const s = pts[(k + 1) % n];
      const l1 = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      const l2 = Math.hypot(s[0] - q[0], s[1] - q[1]) || 1;
      const u1 = [(q[0] - p[0]) / l1, (q[1] - p[1]) / l1];
      const u2 = [(s[0] - q[0]) / l2, (s[1] - q[1]) / l2];
      const cross = u1[0] * u2[1] - u1[1] * u2[0];
      const r = cross > 0 ? Math.min(rad, l1 / 2, l2 / 2) : 0; // convex (right turn on screen) only
      seg.push({ a: [q[0] - u1[0] * r, q[1] - u1[1] * r], b: [q[0] + u2[0] * r, q[1] + u2[1] * r], r });
    }
    let out = `M${f(seg[0].b)}`;
    for (const k of [...Array(n).keys()].slice(1).concat(0)) {
      const { a, b, r } = seg[k];
      out += `L${f(a)}`;
      if (r > 0) out += `A${r.toFixed(2)},${r.toFixed(2)} 0 0 1 ${f(b)}`;
    }
    d += out + "Z";
  }
  return d;
}

/** 4-connected components of equal keys. `grid`: cellKey → key (cells without a key are absent). */
export function components<K>(grid: Map<number, K>): { key: K; cells: GridCell[] }[] {
  const seen = new Set<number>();
  const out: { key: K; cells: GridCell[] }[] = [];
  for (const [p, k] of grid) {
    if (seen.has(p)) continue;
    seen.add(p);
    const st = [p];
    const cells: GridCell[] = [];
    while (st.length) {
      const q = st.pop()!;
      const r = rowOf(q);
      const c = colOf(q);
      cells.push([r, c]);
      for (const [dr, dc] of [[0, 1], [1, 0], [0, -1], [-1, 0]]) {
        if (c + dc < 0 || r + dr < 0) continue;
        const nk = cellKey(r + dr, c + dc);
        if (!seen.has(nk) && grid.get(nk) === k) {
          seen.add(nk);
          st.push(nk);
        }
      }
    }
    out.push({ key: k, cells });
  }
  return out;
}

/** A rectangle of cells: top-left row / col and its size. */
export interface CellRect { r0: number; c0: number; rows: number; cols: number }

/** Largest axis-aligned rectangle inside `cells` (ties → wider, then upper-left). */
export function maxRect(cells: Set<number>): CellRect | null {
  if (!cells.size) return null;
  let rLo = Infinity, rHi = -Infinity, cLo = Infinity, cHi = -Infinity;
  for (const k of cells) {
    const r = rowOf(k);
    const c = colOf(k);
    rLo = Math.min(rLo, r);
    rHi = Math.max(rHi, r);
    cLo = Math.min(cLo, c);
    cHi = Math.max(cHi, c);
  }
  let best: CellRect | null = null;
  let bArea = -1;
  let bRun = -1;
  for (let r0 = rLo; r0 <= rHi; r0++)
    for (let r1 = r0; r1 <= rHi; r1++) {
      let run = 0;
      for (let c = cLo; c <= cHi + 1; c++) {
        let ok = c <= cHi;
        if (ok) for (let r = r0; r <= r1; r++) if (!cells.has(cellKey(r, c))) { ok = false; break; }
        if (ok) run++;
        else {
          if (run) {
            const rows = r1 - r0 + 1;
            const area = rows * run;
            if (area > bArea || (area === bArea && run > bRun)) {
              best = { r0, c0: c - run, rows, cols: run };
              bArea = area;
              bRun = run;
            }
          }
          run = 0;
        }
      }
    }
  return best;
}

/** Greedy rectangle cover, largest first, at most `n` rectangles. */
export function cover(cells: Iterable<GridCell>, n = 12): CellRect[] {
  const left = new Set<number>();
  for (const [r, c] of cells) left.add(cellKey(r, c));
  const out: CellRect[] = [];
  while (left.size && out.length < n) {
    const rc = maxRect(left);
    if (!rc) break;
    out.push(rc);
    for (let r = rc.r0; r < rc.r0 + rc.rows; r++) for (let c = rc.c0; c < rc.c0 + rc.cols; c++) left.delete(cellKey(r, c));
  }
  return out;
}
