// Copy + formatting helpers for the shadcn bento overview (design/11-shadcn-bento.md).
import { dur, parseYmd, today, weekStart, ymd } from "../../lib/time";
import { sd, type CRange } from "./data";

/** "6h 39m" / "45m" / "8s". */
export const durShort = (s: number) => dur(s, true).replace(/^(\d+)小时$/, "$1h");
/** Signed "+1h 12m" / "−20m". */
export const signedDur = (s: number) => (s >= 0 ? "+" : "−") + durShort(Math.abs(s));
export const hh2 = (h: number) => `${String(h).padStart(2, "0")}:00`;
export const pctOf = (part: number, total: number) => (total > 0 ? Math.round((part / total) * 100) : 0);

export function greeting(h = new Date().getHours()): string {
  return h < 6 ? "夜深了" : h < 11 ? "早上好" : h < 13 ? "中午好" : h < 18 ? "下午好" : "晚上好";
}

const WD = ["日", "一", "二", "三", "四", "五", "六"];
export const weekdayOf = (date: string) => `周${WD[parseYmd(date).getDay()]}`;
export const WEEK_SHORT = ["一", "二", "三", "四", "五", "六", "日"];

export function md(date: string): string {
  const d = parseYmd(date);
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

export function dayTitle(date: string, t = ymd(today())): string {
  if (date === t) return "今天";
  if (date === sd(t, -1)) return "昨天";
  if (date === sd(t, -2)) return "前天";
  const d = parseYmd(date);
  const y = d.getFullYear() === parseYmd(t).getFullYear() ? "" : `${d.getFullYear()}年`;
  return `${y}${d.getMonth() + 1}月${d.getDate()}日`;
}

export function weekTitle(r: CRange): string {
  const tw = ymd(weekStart(parseYmd(r.today)));
  if (r.start === tw) return "本周";
  if (r.start === sd(tw, -7)) return "上周";
  const s = parseYmd(r.start);
  const e = parseYmd(r.end);
  const y = s.getFullYear() === parseYmd(r.today).getFullYear() ? "" : `${s.getFullYear()}年`;
  return `${y}${s.getMonth() + 1}月${s.getDate()}日–${e.getMonth() === s.getMonth() ? "" : `${e.getMonth() + 1}月`}${e.getDate()}日`;
}

/** noun = "今天"/"本周"/"12月3日"/"这 25 天"; prev = what Δ compares with ("昨天同时"/"上周同期"/"前一天"/"前 25 天"). */
export function wordsOf(r: CRange): { noun: string; prev: string } {
  if (r.mode === "range") {
    const n = r.days.length;
    return { noun: `这 ${n} 天`, prev: `前 ${n} 天` };
  }
  if (r.mode === "week") {
    const n = weekTitle(r);
    return { noun: n, prev: n === "本周" ? (r.live ? "上周同期" : "上周") : n === "上周" ? "上上周" : "前一周" };
  }
  const n = dayTitle(r.anchor, r.today);
  return { noun: n, prev: n === "今天" ? "昨天同时" : n === "昨天" ? "前天" : "前一天" };
}

/** Category data colour as a CSS variable (09-shadcn-random §2: categories use --chart-1..8 by their stable position in
 *  the category list, 未分类 neutral, 其他 (-1) the "other" grey). Used directly in style attributes, so a re-rolled
 *  palette re-themes every chart without recomputing. */
export function catVar(id: number, order: number[]): string {
  if (id === 0) return "var(--chart-uncategorized)";
  if (id < 0) return "var(--chart-other)";
  const i = order.indexOf(id);
  return `var(--chart-${((i >= 0 ? i : Math.abs(id)) % 8) + 1})`;
}

/** Δ badge payload: cur vs base (seconds); null when there is no baseline. */
export function deltaOf(cur: number, base: number | null | undefined, title?: string, minAbs = 120): { dir: "up" | "down" | "flat"; text: string; title?: string } | null {
  if (base == null || !(base > 0)) return null;
  const d = cur - base;
  if (Math.abs(d) < minAbs || Math.abs(d) / base < 0.03) return { dir: "flat", text: "持平", title };
  const p = Math.round((Math.abs(d) / base) * 100);
  return { dir: d > 0 ? "up" : "down", text: p >= 1000 ? `${d > 0 ? "+" : "−"}${durShort(Math.abs(d))}` : `${d > 0 ? "+" : "−"}${p}%`, title };
}

// ------------------------------------------------------------------ hour-precision spans (Tai stores hourly rows)

/** Hours with less than this many seconds count as unused (window-switch noise). */
export const MIN_HOUR_SEC = 120;
/** "Days" for first → last run 05:00 → 05:00 so a late night belongs to the evening before. */
export const DAY_START = 5;
export interface Span { first: number; last: number }

/** First / last active clock hour of a 05→05 day on a 5..29 scale (first = start of the first used hour, last = end
 *  of the last one). */
export function spanOf(day: number[] | undefined, next: number[] | undefined): Span | null {
  const seq: number[] = [];
  for (let h = DAY_START; h < 24; h++) seq.push(day?.[h] ?? 0);
  for (let h = 0; h < DAY_START; h++) seq.push(next?.[h] ?? 0);
  let fi = -1;
  let li = -1;
  seq.forEach((v, i) => {
    if (v >= MIN_HOUR_SEC) {
      if (fi < 0) fi = i;
      li = i;
    }
  });
  if (fi < 0) return null;
  return { first: DAY_START + fi, last: DAY_START + li + 1 };
}
/** 5..29 scale → clock hour: 26 → 2. */
export const hourNum = (h: number) => {
  const x = Math.round(h);
  return x > 24 ? x - 24 : x;
};
/** "8–24 点" / "9–次日 2 点". */
export function spanText(s: Span, approx = false): string {
  const a = Math.round(s.first);
  const b = Math.round(s.last);
  return `${approx ? "约 " : ""}${hourNum(a)}–${b > 24 ? "次日 " : ""}${hourNum(b)} 点`;
}
export const spanHours = (s: Span) => Math.max(1, Math.round(s.last) - Math.round(s.first));

/** Signed duration in words: "多 2h 31m" / "少 20m" / "差不多". */
export function moreLess(cur: number, base: number, eps = 300): { dir: "up" | "down" | "flat"; text: string } {
  const d = cur - base;
  if (Math.abs(d) < eps) return { dir: "flat", text: "差不多" };
  return { dir: d > 0 ? "up" : "down", text: `${d > 0 ? "多" : "少"} ${durShort(Math.abs(d))}` };
}

// ------------------------------------------------------------------ site labels

const IPV4 = /^\d{1,3}(\.\d{1,3}){3}$/;
/**
 * Display name of a site. The tracker derives titles from host parts, which turns IP hosts into junk ("0 127" for
 * 127.0.0.1:5173, "221 124" for 124.221.7.201:8888). An alias wins; IP / localhost hosts and digit-only titles show the
 * host as written (`127.0.0.1:5173`, `localhost:18767`); otherwise the title, falling back to the domain.
 */
export function siteLabel(s: { alias?: string | null; title?: string | null; domain?: string | null }): string {
  if (s.alias) return s.alias;
  const dom = (s.domain ?? "").trim();
  const host = dom.replace(/:\d+$/, "").replace(/^\[|\]$/g, "");
  if (dom && (IPV4.test(host) || host === "localhost" || host.includes(":"))) return dom;
  const t = (s.title ?? "").trim();
  if (!t || /^[\d\s.]+$/.test(t)) return dom || t || "未知网站";
  // a title the tracker built from host parts that reads like machinery ("Signin Ap-northeast-1",
  // "Googlevideo Rr1---sn-…"): a word with a digit + hyphen, or a long dashed word → the site's own domain
  // (the last two labels, "amazon.com"; three for short second-level names like "com.cn")
  if (dom && t.split(/\s+/).some((w) => /\d/.test(w) && /-/.test(w) || /-{2,}/.test(w))) {
    const labels = host.split(".").filter(Boolean);
    const k = labels.length >= 3 && labels[labels.length - 2].length <= 3 ? 3 : 2;
    return labels.slice(-k).join(".") || dom;
  }
  return t;
}

/** Range title for the top bar: "11月20日 – 12月14日" (years when not this year). */
export function rangeTitle(r: CRange): string {
  const y = parseYmd(r.today).getFullYear();
  const s = parseYmd(r.start);
  const e = parseYmd(r.end);
  const full = s.getFullYear() !== y || e.getFullYear() !== y;
  const f = (d: Date) => `${full ? `${d.getFullYear()}年` : ""}${d.getMonth() + 1}月${d.getDate()}日`;
  return `${f(s)} – ${f(e)}`;
}
