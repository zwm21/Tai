// Plain-language word helpers (design/13-header-insights.md §9.5.2, §9.4.4). Shared by the overview cards so the
// category card and the insight card say "more / less than usual" the same way. Never %, ±, or jargon.
import { durShort } from "./fmt";

const M = 60;
const H = 3600;

/** Total as a value (§9.5.2 tot, one unit style for every card): ≥ 100h → "{h} 小时", else `durShort` ("3h 6m" / "40m"). */
export function tot(s: number): string {
  if (s >= 100 * H) return `${Math.round(s / H)} 小时`;
  if (s >= M) return durShort(s);
  return s > 0 ? "<1m" : "0m";
}

/** Amount of a difference (§9.5.2 amt): "20 分钟" / "快一小时" / "1 个多小时" / "1.5 小时" / "快 4 小时"; < 3m → "差不多".
 *  Whole minutes first, as the totals are shown (9h 39m − 8h 52m = 47m → "45 分钟"). The one copy every card uses. */
export function amt(s: number): string {
  const x = Math.floor(Math.abs(s) / M);
  if (x < 3) return "差不多";
  if (x < 50) return `${Math.max(5, Math.round(x / 5) * 5)} 分钟`;
  if (x < 60) return "快一小时";
  const h = Math.floor(x / 60);
  const r = x % 60;
  if (r < 5) return `${h} 小时`;
  if (r < 20) return `${h} 个多小时`;
  if (r < 40) return `${h}.5 小时`;
  return `快 ${h + 1} 小时`;
}

/** Share in words (§9.5.2 frac): 51–58 → 一半多; ±4 of a simple fraction → the word; else "{p}%". `p` in percent. */
export function frac(p: number): string {
  const q = Math.round(p);
  if (q >= 51 && q <= 58) return "一半多";
  const words: [number, string][] = [[25, "四分之一"], [33, "三分之一"], [50, "一半"], [67, "三分之二"], [75, "四分之三"]];
  for (const [v, w] of words) if (Math.abs(q - v) <= 4) return w;
  return `${q}%`;
}

export type VsKind =
  | "rare" // usual < 3m, x ≥ 10m
  | "unused" // x < 1m, usual ≥ 5m
  | "times"
  | "nearDouble"
  | "more"
  | "same"
  | "less"
  | "halfPlus"
  | "underHalf"
  | "third"
  | "fourth"
  | "scrap"
  | "none";

/** Classify x against usual u (§9.4.4 table; "差不多" = |r − 1| < 0.15 or a difference < 3m). */
export function vsKind(x: number, u: number): { kind: VsKind; r: number } {
  const r = u > 0 ? x / u : Infinity;
  if (x < M && u >= 5 * M) return { kind: "unused", r };
  if (u < 3 * M) return { kind: x >= 10 * M ? "rare" : "same", r };
  if (Math.abs(x - u) < 3 * M || Math.abs(r - 1) < 0.15) return { kind: "same", r };
  if (r >= 1.9) return { kind: "times", r };
  if (r >= 1.7) return { kind: "nearDouble", r };
  if (r > 1) return { kind: "more", r };
  if (r >= 0.65) return { kind: "less", r };
  if (r >= 0.5) return { kind: "halfPlus", r };
  if (r >= 0.4) return { kind: "underHalf", r };
  if (r >= 0.25) return { kind: "third", r };
  if (r >= 0.2) return { kind: "fourth", r };
  if (r >= 0.1) return { kind: "scrap", r };
  return { kind: "none", r };
}

const times = (r: number) => {
  const n = Math.round(r * 2) / 2;
  return Number.isInteger(n) ? String(n) : n.toFixed(1);
};
/** "多 20 分钟" but "多了快一小时" (an amount that starts with 快 reads better after 了). */
const moreLess = (word: "多" | "少", d: number) => {
  const a = amt(d);
  return a.startsWith("快") ? `${word}了${a}` : `${word} ${a}`;
};

/** Short row word, the reference left out (the card header says it once): 是 2 倍 / 少 50 分钟 / 差不多 / 没用过 … */
export function vsShort(x: number, u: number): string {
  const { kind, r } = vsKind(x, u);
  switch (kind) {
    case "rare": return "平时几乎不用";
    case "unused": return "没用过";
    case "times": return `平时的 ${times(r)} 倍`;
    case "nearDouble": return "多了快一倍";
    case "more": return moreLess("多", x - u);
    case "same": return "差不多";
    case "less": return moreLess("少", u - x);
    case "halfPlus": return "只有一半多";
    case "underHalf": return "不到一半";
    case "third": return "大约三分之一";
    case "fourth": return "四分之一左右";
    case "scrap": return "不到五分之一";
    case "none": return "几乎没开";
  }
}

/** Full sentence with the reference (§9.5.2 vs): 是平时的 2 倍 / 比平时少 50 分钟 / 和平时差不多 … */
export function vsLong(x: number, u: number, ref: string): string {
  const { kind, r } = vsKind(x, u);
  switch (kind) {
    case "rare": return `${ref}几乎不用`;
    case "unused": return "这次没用过";
    case "times": return `是${ref}的 ${times(r)} 倍`;
    case "nearDouble": return `比${ref}多了快一倍`;
    case "more": return `比${moreLess("多", x - u).replace(/^多/, `${ref}多`)}`;
    case "same": return `和${ref}差不多`;
    case "less": return `比${moreLess("少", u - x).replace(/^少/, `${ref}少`)}`;
    case "halfPlus": return `只有${ref}的一半多`;
    case "underHalf": return `不到${ref}的一半`;
    case "third": return `大约${ref}的三分之一`;
    case "fourth": return `只有${ref}的四分之一左右`;
    case "scrap": return `不到${ref}的五分之一`;
    case "none": return "几乎没开";
  }
}
