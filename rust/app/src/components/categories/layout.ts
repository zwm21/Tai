// Main-page geometry of the Categories page (design 16 §1, ported from tai_tools/cat_rd2/combo/gen.py `geom` and the
// ledger fit). Pure numbers; the page measures its own box and feeds them to a CSS grid.

export const PAD = 12;
export const GAP = 8;

export interface MainGeom {
  narrow: boolean;
  UW: number;
  UH: number;
  /** left column width */
  WL: number;
  /** right width */
  RW: number;
  /** right row heights */
  R1: number;
  R2: number;
  /** row-1 widths (mekko, trend) */
  C1: number;
  C2: number;
  /** row-2 widths (events, day heat) */
  S1: number;
  S2: number;
}
/** `w` / `h` = the page box (the window minus the top bar); `narrow` = window < 1200. */
export function mainGeom(w: number, h: number, narrow: boolean): MainGeom {
  const UW = Math.max(0, w - 2 * PAD);
  const UH = Math.max(0, h - 2 * PAD);
  const WL = narrow ? 330 : 420;
  const RW = UW - WL - GAP;
  const R1 = Math.round((UH - GAP) * 0.507);
  const R2 = UH - GAP - R1;
  const C1 = Math.round((RW - GAP) * (narrow ? 0.53 : 0.55));
  const C2 = RW - GAP - C1;
  const S1 = Math.floor((RW - GAP) / 2);
  const S2 = RW - GAP - S1;
  return { narrow, UW, UH, WL, RW, R1, R2, C1, C2, S1, S2 };
}

/** How the ledger (分类列表) fills its card: row height, unused-category grid (cells or one folded line), hint line. */
export interface LedgerFit {
  /** card height */
  LH: number;
  /** used-category row height */
  row: number;
  /** unused categories folded into one line */
  compactIdle: boolean;
  /** unused-grid cell height */
  idleH: number;
  /** show the bottom hint line */
  hint: boolean;
}
const TOOL_H = 40;
const SUB_H = 28;
const IDLE_SEC = 28;
const IDLE_LINE = 34;
const HINT_H = 22;
const LROWS_PAD = 8;
/** Ledger height for `nRows` used rows (未分类 included) of height `row`. */
export function ledgerH(nRows: number, nIdle: number, row: number, compactIdle: boolean, idleH: number, hint: boolean): number {
  const idle = nIdle ? (compactIdle ? IDLE_LINE : IDLE_SEC + idleH * Math.ceil(nIdle / 2)) : 0;
  return TOOL_H + SUB_H + row * nRows + idle + LROWS_PAD + (hint ? HINT_H : 0);
}
/** The ledger over the events, when nothing is uncategorised: the unused categories are always one line. It ends with the
 *  right's first row as long as its rows are 28–64 px high then; more rows take room from the events, which keep 3. */
export function ledgerOverEvents(g: MainGeom, nUsed: number, nIdle: number): LedgerFit {
  const nr = 1 + nUsed;
  const rest = ledgerH(nr, nIdle, 0, true, 0, false);
  const fit = Math.floor((g.R1 - rest) / nr);
  const row = fit > 64 ? 48 : Math.max(28, fit);
  const LH = fit > 64 || fit < 28 ? rest + row * nr : g.R1;
  return { LH: Math.min(LH, g.UH - GAP - (44 + 3 * 38 + 14 + 24)), row, compactIdle: true, idleH: 26, hint: false };
}
/** gen.py ledger fit: line the card up with the right's first row (rows 30–44 px, ≥ 10 rows down to 28) — pick the
 *  fit closest to 40 px rows, growing the unused grid (26 → 30) or adding the hint line first; else natural height
 *  capped so the 未分类 card keeps ≥ 8 rows. `nUsed` = used categories (未分类 excluded). */
export function ledgerFit(g: MainGeom, nUsed: number, nIdle: number): LedgerFit {
  const nr = 1 + nUsed;
  const MAXLH = g.UH - (34 + 32 + 8 * 28 + 24 + 6) - GAP;
  let compact = g.narrow;
  let row = g.narrow ? 34 : 40;
  if (ledgerH(nr, nIdle, row, compact, 26, false) > MAXLH) compact = true;
  if (ledgerH(nr, nIdle, row, compact, 26, false) > MAXLH) row = 34;
  const ci0 = compact;
  let best: { k: number; ci: boolean; hint: boolean; ih: number; fit: number } | null = null;
  for (const ci of [...new Set([ci0, true])].sort()) {
    for (const hint of [false, true])
      for (let ih = 26; ih <= 30; ih++) {
        const fit = (g.R1 - ledgerH(nr, nIdle, 0, ci, ih, hint)) / nr;
        if (fit >= (nr >= 10 ? 28 : 30) && fit <= 44 && g.R1 <= MAXLH + 12) {
          const k = Math.abs(fit - 40) + 0.01 * (ih - 26) + 0.5 * (hint ? 1 : 0) + 20 * (ci !== ci0 ? 1 : 0);
          if (!best || k < best.k) best = { k, ci, hint, ih, fit };
        }
      }
  }
  if (best) return { LH: g.R1, row: Math.floor(best.fit), compactIdle: best.ci, idleH: best.ih, hint: best.hint };
  const nat = ledgerH(nr, nIdle, row, ci0, 26, false);
  if (nat <= MAXLH) return { LH: Math.max(160, nat), row, compactIdle: ci0, idleH: 26, hint: false };
  // capped: fold the unused grid and squeeze rows down to 28 px; past that the rows scroll inside the card
  const LH = Math.max(160, MAXLH);
  const squeezed = Math.floor((LH - ledgerH(nr, nIdle, 0, true, 26, false)) / nr);
  return { LH, row: Math.max(28, Math.min(row, squeezed)), compactIdle: true, idleH: 26, hint: false };
}
