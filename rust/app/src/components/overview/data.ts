// Overview bento (design/12-dense-varied.md §5): date windows + small series helpers (the data bundle is load.ts).
// No focus data, no rings, no insight rules.
import type { Bucket } from "../../lib/api";
import { usageNow } from "../../lib/dayStart";
import { addDays, parseYmd, today, weekStart, ymd } from "../../lib/time";

/** day / week, or "range" = a custom range (§9.8.5 E: treated like the week view, generalised to `days.length` days) */
export type Mode = "day" | "week" | "range";

const DAY_MS = 86400000;
export const sd = (date: string, n: number) => ymd(addDays(parseYmd(date), n));
export const dayDiff = (a: string, b: string) => Math.round((parseYmd(a).getTime() - parseYmd(b).getTime()) / DAY_MS);
export const sum = (xs: number[]) => xs.reduce((s, x) => s + (x || 0), 0);
export const weekStartOf = (d: string) => ymd(weekStart(parseYmd(d)));
export function daysBetween(s: string, e: string): string[] {
  const out: string[] = [];
  for (let d = s; d <= e; d = sd(d, 1)) out.push(d);
  return out;
}

export interface CRange {
  mode: Mode;
  anchor: string;
  today: string;
  /** the day, or Monday..Sunday (may run into the future) */
  start: string;
  end: string;
  /** min(end, today) */
  refDay: string;
  days: string[];
  elapsed: string[];
  live: boolean;
  /** previous comparable period; a live week compares with the same elapsed weekdays of last week; range: the equal
   *  range right before (never cut) */
  prevStart: string;
  prevEnd: string;
  /** the 28 days before the period ("4 周平均") */
  normalStart: string;
  normalEnd: string;
  /** first day of the recent-weeks heat (Monday, HEAT_WEEKS weeks back incl. the current week) */
  heatStart: string;
  /** Sunday of refDay's week */
  heatEnd: string;
}

export const HEAT_WEEKS = 60;

/** Range of the overview. `endDate` is read only for "range" (the last day, clamped to today). */
export function rangeFor(mode: Mode, anchorDate: Date, endDate?: Date | null, t: Date = today()): CRange {
  const ts = ymd(t);
  const a = ymd(anchorDate > t ? t : anchorDate);
  if (mode === "range") {
    let e = endDate ? ymd(endDate > t ? t : endDate) : a;
    if (e < a) e = a;
    const days = daysBetween(a, e);
    const len = days.length;
    const hw = weekStartOf(e);
    return {
      mode, anchor: a, today: ts, start: a, end: e, refDay: e, days, elapsed: days, live: e === ts,
      prevStart: sd(a, -len), prevEnd: sd(a, -1),
      normalStart: len <= 28 ? sd(a, -28) : sd(a, -len), normalEnd: sd(a, -1),
      heatStart: sd(hw, -7 * (HEAT_WEEKS - 1)), heatEnd: sd(hw, 6),
    };
  }
  if (mode === "day") {
    const hw = weekStartOf(a);
    return {
      mode, anchor: a, today: ts, start: a, end: a, refDay: a, days: [a], elapsed: [a], live: a === ts,
      prevStart: sd(a, -1), prevEnd: sd(a, -1), normalStart: sd(a, -28), normalEnd: sd(a, -1),
      heatStart: sd(hw, -7 * (HEAT_WEEKS - 1)), heatEnd: sd(hw, 6),
    };
  }
  const ws = weekStartOf(a);
  const we = sd(ws, 6);
  const refDay = we < ts ? we : ts;
  const days = daysBetween(ws, we);
  const elapsed = days.filter((d) => d <= ts);
  const live = ws <= ts && ts <= we;
  const prevStart = sd(ws, -7);
  return {
    mode, anchor: a, today: ts, start: ws, end: we, refDay, days, elapsed, live,
    prevStart, prevEnd: live ? sd(prevStart, elapsed.length - 1) : sd(ws, -1),
    normalStart: sd(ws, -28), normalEnd: sd(ws, -1),
    heatStart: sd(ws, -7 * (HEAT_WEEKS - 1)), heatEnd: we,
  };
}

const zero24 = () => new Array(24).fill(0) as number[];
export const hourOf = (time: string) => Number(time.slice(11, 13));

export function hourly(b: Bucket[]): number[] {
  const out = zero24();
  for (const x of b) {
    const h = hourOf(x.time);
    if (h >= 0 && h < 24) out[h] += x.seconds;
  }
  return out;
}
/** Sum of hourly values before "now" (the current hour scaled by the minutes elapsed). */
export function soFar(hours: number[], now = usageNow()): number {
  const H = now.getHours();
  return sum(hours.slice(0, H)) + (hours[H] ?? 0) * (now.getMinutes() / 60);
}
/** Share of a usual day already behind us (live day), from a 24h profile; 1 when not live. */
export function dayFraction(profile: number[], live: boolean, now = usageNow()): number {
  if (!live) return 1;
  const all = sum(profile);
  if (!(all > 0)) return Math.min(1, (now.getHours() + now.getMinutes() / 60) / 24);
  return Math.max(0.02, Math.min(1, soFar(profile, now) / all));
}

/** Number of days of a range (1 / 7 / the custom length). */
export const lenOf = (r: CRange) => r.days.length;
/** Comparison window starts for multi-day views: the period and the 4 before it (week, range ≤ 28 days), or only the
 *  previous equal range (range > 28 days). Index 0 = the period itself. */
export function windowStarts(r: CRange): string[] {
  const len = lenOf(r);
  const k = r.mode === "range" && len > 28 ? 1 : 4;
  return Array.from({ length: k + 1 }, (_, i) => sd(r.start, -len * i));
}
