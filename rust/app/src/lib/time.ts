// Date helpers. All dates are local; the backend speaks `yyyy-MM-dd`.

export type Period = "day" | "week" | "month" | "year" | "custom";
export type FixedPeriod = Exclude<Period, "custom">;

const pad = (n: number) => String(n).padStart(2, "0");

export function ymd(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}
export function ym(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}`;
}
export function hourKey(d: Date, h: number): string {
  return `${ymd(d)} ${pad(h)}:00:00`;
}
export function parseYmd(s: string): Date {
  const [y, m, d] = s.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}
export function today(): Date {
  const n = new Date();
  return new Date(n.getFullYear(), n.getMonth(), n.getDate());
}
export function addDays(d: Date, n: number): Date {
  const r = new Date(d);
  r.setDate(r.getDate() + n);
  return r;
}
export function addMonths(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth() + n, 1);
}
export function sameDay(a: Date, b: Date) {
  return a.getTime() === b.getTime();
}

/** Monday-based week start, same as the C# version. */
export function weekStart(d: Date): Date {
  const day = (d.getDay() + 6) % 7;
  return addDays(d, -day);
}

export interface Range { start: Date; end: Date }

/** What a page holds. For "custom": anchor = first day, end = last day (inclusive, never after today).
 *  For the fixed periods end = null and anchor is any day inside the period. */
export interface Sel { period: Period; anchor: Date; end: Date | null }

export const MIN_DATE = new Date(2020, 0, 1);

/** Clamp a day to MIN_DATE..today. */
export function clampDay(d: Date): Date {
  const t = today();
  return d > t ? t : d < MIN_DATE ? MIN_DATE : d;
}

/** Inclusive day count of a range (DST-safe). */
export function spanDays(r: Range): number {
  return Math.round((r.end.getTime() - r.start.getTime()) / 86400000) + 1;
}

/** `end` is only read for "custom" (missing → a one-day range). 2-argument calls behave as before. */
export function rangeOf(p: Period, anchor: Date, end?: Date | null): Range {
  switch (p) {
    case "day":
      return { start: anchor, end: anchor };
    case "week": {
      const s = weekStart(anchor);
      return { start: s, end: addDays(s, 6) };
    }
    case "month":
      return { start: new Date(anchor.getFullYear(), anchor.getMonth(), 1), end: new Date(anchor.getFullYear(), anchor.getMonth() + 1, 0) };
    case "year":
      return { start: new Date(anchor.getFullYear(), 0, 1), end: new Date(anchor.getFullYear(), 11, 31) };
    case "custom":
      return end && end > anchor ? { start: anchor, end } : { start: anchor, end: anchor };
  }
}

/** New anchor n periods away. For "custom" it moves by the range length (pass `end`); prefer shiftSel(). */
export function shift(p: Period, anchor: Date, n: number, end?: Date | null): Date {
  switch (p) {
    case "day":
      return addDays(anchor, n);
    case "week":
      return addDays(anchor, 7 * n);
    case "month":
      return addMonths(anchor, n);
    case "year":
      return new Date(anchor.getFullYear() + n, 0, 1);
    case "custom":
      return addDays(anchor, n * spanDays(rangeOf("custom", anchor, end)));
  }
}

/** The period immediately before; for "custom" the equal-length range right before the start. */
export function previousRange(p: Period, anchor: Date, end?: Date | null): Range {
  if (p === "custom") {
    const r = rangeOf("custom", anchor, end);
    const len = spanDays(r);
    return { start: addDays(r.start, -len), end: addDays(r.start, -1) };
  }
  return rangeOf(p, shift(p, anchor, -1));
}

export function canShift(p: Period, anchor: Date, n: number, end?: Date | null): boolean {
  if (p === "custom") {
    const r = rangeOf("custom", anchor, end);
    return n < 0 ? r.start > MIN_DATE : n > 0 ? r.end < today() : true;
  }
  const r = rangeOf(p, shift(p, anchor, n));
  return r.end >= MIN_DATE && r.start <= today();
}

/** Step a selection by n periods (‹ = -1, › = +1). Fixed periods: anchor clamped to today.
 *  Custom: ±length days; a forward step past today snaps to [today − len + 1, today]; a backward step stops at MIN_DATE. */
export function shiftSel(sel: Sel, n: number): Sel {
  if (sel.period !== "custom") {
    let a = shift(sel.period, sel.anchor, n);
    if (a > today()) a = today();
    return { period: sel.period, anchor: a, end: null };
  }
  const r = rangeOf("custom", sel.anchor, sel.end);
  const len = spanDays(r);
  let s = addDays(r.start, n * len);
  let e = addDays(r.end, n * len);
  const t = today();
  if (e > t) {
    e = t;
    s = addDays(t, -(len - 1));
  }
  if (s < MIN_DATE) {
    s = MIN_DATE;
    e = addDays(MIN_DATE, len - 1);
  }
  return { period: "custom", anchor: s, end: e };
}

/** Same length, ending today (the 今天 button / T for a custom range). */
export function selToToday(sel: Sel): Sel {
  if (sel.period !== "custom") return { period: sel.period, anchor: today(), end: null };
  const len = spanDays(rangeOf("custom", sel.anchor, sel.end));
  const t = today();
  const s = addDays(t, -(len - 1));
  return { period: "custom", anchor: s < MIN_DATE ? MIN_DATE : s, end: t };
}

export function sameSel(a: Sel, b: Sel): boolean {
  if (a.period !== b.period) return false;
  if (a.period === "custom") return ymd(a.anchor) === ymd(b.anchor) && ymd(a.end ?? a.anchor) === ymd(b.end ?? b.anchor);
  const ra = rangeOf(a.period, a.anchor);
  const rb = rangeOf(b.period, b.anchor);
  return sameDay(ra.start, rb.start);
}

/** Does the range contain today (live)? */
export function isLiveRange(r: Range): boolean {
  const t = today();
  return r.start <= t && t <= r.end;
}

const WEEK = ["一", "二", "三", "四", "五", "六", "日"];

export const periodName: Record<Period, string> = { day: "日", week: "周", month: "月", year: "年", custom: "自定义" };

/** Long form for labels: "12/01 – 12/14"; with years when either end is not this year: "2025/06/01 – 2026/05/31". */
function customLabel(r: Range): string {
  const y = today().getFullYear();
  const full = r.start.getFullYear() !== y || r.end.getFullYear() !== y;
  const f = (d: Date) => (full ? `${d.getFullYear()}/` : "") + `${pad(d.getMonth() + 1)}/${pad(d.getDate())}`;
  return sameDay(r.start, r.end) ? f(r.start) : `${f(r.start)} – ${f(r.end)}`;
}

/** `short` (the top-bar PeriodNav, little room): a day of this year drops the year (`12月14日 周一`); weeks read
 *  `本周 · 12/14–12/20` / `M/D–M/D` (上周 too, so the dates stay visible). */
export function periodLabel(p: Period, anchor: Date, end?: Date | null, short = false): string {
  const t = today();
  switch (p) {
    case "day":
      if (sameDay(anchor, t)) return "今天";
      if (sameDay(anchor, addDays(t, -1))) return "昨天";
      return `${short && anchor.getFullYear() === t.getFullYear() ? "" : `${anchor.getFullYear()}年`}${anchor.getMonth() + 1}月${anchor.getDate()}日 周${WEEK[(anchor.getDay() + 6) % 7]}`;
    case "week": {
      const r = rangeOf("week", anchor);
      if (short) {
        const md = (d: Date) => `${d.getMonth() + 1}/${d.getDate()}`;
        const yr = r.start.getFullYear() !== t.getFullYear() || r.end.getFullYear() !== t.getFullYear();
        const span = yr ? `${r.start.getFullYear()}/${md(r.start)}–${md(r.end)}` : `${md(r.start)}–${md(r.end)}`;
        return sameDay(r.start, weekStart(t)) ? `本周 · ${span}` : span;
      }
      if (sameDay(r.start, weekStart(t))) return "本周";
      if (sameDay(r.start, addDays(weekStart(t), -7))) return "上周";
      return `${r.start.getMonth() + 1}月${r.start.getDate()}日 - ${r.end.getMonth() + 1}月${r.end.getDate()}日`;
    }
    case "month":
      return `${anchor.getFullYear()}年${anchor.getMonth() + 1}月`;
    case "year":
      return `${anchor.getFullYear()}年`;
    case "custom":
      return customLabel(rangeOf("custom", anchor, end));
  }
}

/** Card / segment form, no padding, no spaces: "11/20–12/14", "2025/6/1–2026/5/31" (years only when not this year). */
export function rangeShort(r: Range): string {
  const y = today().getFullYear();
  const full = r.start.getFullYear() !== y || r.end.getFullYear() !== y;
  const f = (d: Date) => (full ? `${d.getFullYear()}/` : "") + `${d.getMonth() + 1}/${d.getDate()}`;
  return sameDay(r.start, r.end) ? f(r.start) : `${f(r.start)}–${f(r.end)}`;
}
/** Chinese long form for titles: "11月20日 – 12月14日" (years added when not this year). */
export function rangeText(r: Range): string {
  const y = today().getFullYear();
  const full = r.start.getFullYear() !== y || r.end.getFullYear() !== y;
  const f = (d: Date) => (full ? `${d.getFullYear()}年` : "") + `${d.getMonth() + 1}月${d.getDate()}日`;
  return sameDay(r.start, r.end) ? f(r.start) : `${f(r.start)} – ${f(r.end)}`;
}
/** §9.2 plain words: "这 25 天" / "前 25 天". */
export const rangeNoun = (r: Range) => `这 ${spanDays(r)} 天`;
export const prevNoun = (r: Range) => `前 ${spanDays(r)} 天`;

/** Turn an arbitrary [s, e] into a Sel: clamped to MIN_DATE..today, swapped if reversed, and — when it exactly matches
 *  a period in `allowed` — that period (one day → day; Mon–Sun or Mon–today of this week → week; 1st–last / 1st–today
 *  of this month → month; Jan 1–Dec 31 / Jan 1–today of this year → year). Otherwise custom. */
export function normalize(s: Date, e: Date, allowed: Period[] = ["day", "week", "month", "year", "custom"]): Sel {
  let a = clampDay(s);
  let b = clampDay(e);
  if (b < a) [a, b] = [b, a];
  const t = today();
  const has = (p: Period) => allowed.includes(p);
  if (sameDay(a, b) && has("day")) return { period: "day", anchor: a, end: null };
  const fits = (p: FixedPeriod) => {
    const r = rangeOf(p, a);
    return sameDay(r.start, a) && (sameDay(r.end, b) || (sameDay(b, t) && r.end > t));
  };
  for (const p of ["week", "month", "year"] as const) if (has(p) && fits(p)) return { period: p, anchor: a, end: null };
  return { period: "custom", anchor: a, end: b };
}

// ------------------------------------------------------------------ buckets for long ranges
export type Unit = "day" | "week" | "month";
/** ≤ 62 days → by day, ≤ 366 → by week, else by month. */
export function unitOf(r: Range): Unit {
  const n = spanDays(r);
  return n <= 62 ? "day" : n <= 366 ? "week" : "month";
}
export interface Span { start: string; end: string; days: number }
/** Calendar buckets (Mon–Sun weeks / calendar months) clipped to the range. A stub at either end (< 3 days for a week,
 *  < 7 for a month) joins its neighbour. Dates are yyyy-MM-dd. */
export function bucketsOf(r: Range, unit: Unit): Span[] {
  const out: Span[] = [];
  const mk = (s: Date, e: Date): Span => ({ start: ymd(s), end: ymd(e), days: spanDays({ start: s, end: e }) });
  if (unit === "day") {
    for (let d = r.start; d <= r.end; d = addDays(d, 1)) out.push(mk(d, d));
    return out;
  }
  let s = r.start;
  while (s <= r.end) {
    const natEnd = unit === "week" ? addDays(weekStart(s), 6) : new Date(s.getFullYear(), s.getMonth() + 1, 0);
    const e = natEnd < r.end ? natEnd : r.end;
    out.push(mk(s, e));
    s = addDays(e, 1);
  }
  const min = unit === "week" ? 3 : 7;
  const merge = (i: number, j: number) => {
    const [x, y] = i < j ? [out[i], out[j]] : [out[j], out[i]];
    const m: Span = { start: x.start, end: y.end, days: x.days + y.days };
    out.splice(Math.min(i, j), 2, m);
  };
  if (out.length > 1 && out[0].days < min) merge(0, 1);
  if (out.length > 1 && out[out.length - 1].days < min) merge(out.length - 1, out.length - 2);
  return out;
}
/** Sum daily series (`time` starts with yyyy-MM-dd) into `spans`. `time` = span start + " 00:00:00"; `days` lets the
 *  caller show a daily average for uneven buckets. Days outside every span are dropped. */
export function foldBuckets<T extends { time: string; seconds: number }>(days: T[], spans: Span[]): { time: string; seconds: number; days: number }[] {
  const out = spans.map((s) => ({ time: `${s.start} 00:00:00`, seconds: 0, days: s.days }));
  let i = 0;
  const sorted = [...days].sort((a, b) => (a.time < b.time ? -1 : a.time > b.time ? 1 : 0));
  for (const b of sorted) {
    const d = b.time.slice(0, 10);
    while (i < spans.length && spans[i].end < d) i++;
    if (i >= spans.length) break;
    if (d >= spans[i].start) out[i].seconds += b.seconds;
  }
  return out;
}

// ------------------------------------------------------------------ URL helpers
const YMD_RE = /^\d{4}-\d{2}-\d{2}$/;
function qDate(v: unknown): Date | null {
  const s = Array.isArray(v) ? v[0] : v;
  if (typeof s !== "string" || !YMD_RE.test(s)) return null;
  const d = parseYmd(s);
  return isNaN(d.getTime()) || ymd(d) !== s ? null : d;
}
/** Read `?<key>=day|week|month|year|custom&d=yyyy-MM-dd` or `?<key>=custom&s=yyyy-MM-dd&e=yyyy-MM-dd`.
 *  Unknown / disallowed period → `dflt`; bad custom dates (missing, invalid, s > e) → `dflt` at today.
 *  Dates are clamped to MIN_DATE..today; a custom range that matches an allowed period is normalised to it. */
export function selFromQuery(q: Record<string, unknown>, key: "p" | "r", allowed: Period[], dflt: Period): Sel {
  const raw = Array.isArray(q[key]) ? (q[key] as unknown[])[0] : q[key];
  const p = typeof raw === "string" && (allowed as string[]).includes(raw) ? (raw as Period) : dflt;
  if (p === "custom") {
    const s = qDate(q.s);
    const e = qDate(q.e);
    if (!s || !e || s > e || e < MIN_DATE || s > today()) return { period: dflt === "custom" ? "day" : dflt, anchor: today(), end: null };
    return normalize(s, e, allowed);
  }
  const d = qDate(q.d);
  return { period: p, anchor: d ? clampDay(d) : today(), end: null };
}
/** Query keys a Sel owns (delete these before merging). */
export const selKeys = (key: "p" | "r") => [key, "d", "s", "e"];
/** Write a Sel back: `base` (e.g. route.query) minus the Sel keys, plus `key` (omitted when = `dflt`), `d` (omitted when
 *  anchor = today, as the pages did before) or `s`/`e` for custom. */
export function selToQuery(sel: Sel, key: "p" | "r", dflt: Period, base: Record<string, unknown> = {}): Record<string, string> {
  const q: Record<string, string> = {};
  for (const [k, v] of Object.entries(base)) if (!selKeys(key).includes(k) && typeof v === "string") q[k] = v;
  if (sel.period !== dflt) q[key] = sel.period;
  if (sel.period === "custom") {
    const r = rangeOf("custom", sel.anchor, sel.end);
    q.s = ymd(r.start);
    q.e = ymd(r.end);
  } else if (ymd(sel.anchor) !== ymd(today())) {
    q.d = ymd(sel.anchor);
  }
  return q;
}
/** True when two queries carry the same Sel keys (to skip no-op router.replace). */
export function sameSelQuery(a: Record<string, unknown>, b: Record<string, unknown>, key: "p" | "r"): boolean {
  return selKeys(key).every((k) => (a[k] ?? undefined) === (b[k] ?? undefined));
}

export const weekdayName = (d: Date) => `周${WEEK[(d.getDay() + 6) % 7]}`;

/** `1小时 23分`, `45分 10秒`, `8秒`. */
export function dur(sec: number, short = false): string {
  sec = Math.max(0, Math.round(sec));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  if (h > 0) return short ? (m ? `${h}h ${m}m` : `${h}h`) : m === 0 ? `${h}小时` : `${h}小时 ${m}分`;
  if (m > 0) return short ? `${m}m` : s && m < 10 ? `${m}分 ${s}秒` : `${m}分钟`;
  return short ? `${s}s` : `${s}秒`;
}

/** Hours with one decimal for chart axes. */
export const hours = (sec: number) => Math.round((sec / 3600) * 10) / 10;
export const minutes = (sec: number) => Math.round(sec / 60);

/** `+12%` / `-5%` / null when there is nothing to compare with. */
export function change(cur: number, prev: number): number | null {
  if (prev <= 0) return cur > 0 ? null : 0;
  return Math.round(((cur - prev) / prev) * 100);
}
