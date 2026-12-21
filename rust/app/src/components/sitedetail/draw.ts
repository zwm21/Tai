// Small SVG helpers shared by the site detail cards (ported from the round-2 mock generators detail_rd2/vA, vB).
import { dur } from "../../lib/detail";

/** Rough text width (px) of `s` at `size` px: CJK = 1 em, narrow ASCII 0.33 em, other ASCII 0.58 em (mock `tw`). */
export function tw(s: string, size = 11): number {
  let w = 0;
  for (const ch of s) {
    const c = ch.codePointAt(0) ?? 0;
    w += c > 0x2e80 ? size : size * (" .,:;/|il1".includes(ch) ? 0.33 : 0.58);
  }
  return w;
}

/** `p` % of colour `c` over the card (100 = `c` itself). Works for hex and CSS vars, light and dark. */
export const mix = (c: string, p: number) => (p >= 100 ? c : `color-mix(in oklab, ${c} ${p}%, var(--card))`);

const STEPS = [
  1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 14400, 21600, 36000, 72000, 144000, 288000, 360000,
  720000, 1800000, 3600000, 7200000, 18000000,
];
/** Duration axis step: at most 4 steps up to `mx` seconds. */
export const durStep = (mx: number) => STEPS.find((x) => mx / x <= 4) ?? STEPS[STEPS.length - 1];
/** Axis label of a duration tick: 0 · 30m · 2h · 1.5h. */
export function tickLabel(v: number): string {
  if (v === 0) return "0";
  if (v >= 3600 && v % 3600) return `${(v / 3600).toFixed(1)}h`;
  return dur(v, true);
}
/** Duration axis up to `mx`: rounded max + ticks. */
export function durTicks(mx: number): { ymax: number; list: { v: number; label: string }[] } {
  const s = durStep(Math.max(1, mx));
  const ymax = Math.ceil(Math.max(1, mx) / s) * s;
  const list: { v: number; label: string }[] = [];
  for (let k = 0; k <= Math.round(ymax / s); k++) list.push({ v: k * s, label: tickLabel(k * s) });
  return { ymax, list };
}

/** Escape for the few v-html strings (facts / footers) that carry item names. */
export const escHtml = (s: string) =>
  String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
/** Tag-free text of a footer (native tooltip). */
export const plain = (s: string | undefined) => (s ?? "").replace(/<[^>]+>/g, "").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">");
/** "12/13 " + verb — a space only after a digit (mock PSP). */
export const lead = (s: string) => s + (/\d$/.test(s) ? " " : "");
/** Period word followed by a number: always one space ("11/9 那周 0%"). */
export const leadNum = (s: string) => s + " ";
