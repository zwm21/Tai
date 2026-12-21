// 洞察 engine for the overview (design/13-header-insights.md §9, §9.1 data rules, §9.2 plain language, §9.5 copy —
// §9.5 is authoritative for every visible word). Dense grouped rows: [icon] [one plain sentence with ONE bold number]
// [small muted tag saying what "平时" was] [optional micro visual: pair · spark14 · dots · when24].
// Rules + notability scoring, computed locally from real data. Every template returns candidates with
// score = W × clamp(strength, 0, 1.5); a row is "significant" when its own thresholds pass AND score ≥ 0.35, otherwise it
// is a fallback (FB) that only fills a group's minimum or slots left after every significant row (§9.1.4).
//
// Groups: day {今天/昨天/周X/这天} · 应用 · 小纪录; week 这周 · 应用 · 小纪录; range 这 N 天 · 应用 · 小纪录 (like week, over
// windows of N days; per-day-hour rows only up to 14 days); live morning 今天 · 最近一周 · 小纪录.
// "平时": day = the average day over the last 4 weeks (days the computer was used); live = the same, cut at the same
// time of day; week = the previous 4 weeks each cut at the same weekday and hour; live morning group 2 = the last 7 days
// ending yesterday vs the 28 days before.
//
// Words (§9.5.2): clock words (早上 9 点), plain amounts (快一小时), ratio phrases (是平时的 4 倍 / 只有平时的一半多),
// plain shares (一半多 / 四分之三). Never green / red (more or less screen time is neither good nor bad), never ranks,
// never 中位 / 均值 / 同期 / 阈值 / ±Δ. Never 专注/focus, goals or productivity. Cumulative numbers come from summed logs
// (AppModels.TotalTime is stale). Tai stores app time per clock hour, so every time of day is hour precision.
import type { App, AppUsage } from "../../lib/api";
import type { AppTrend } from "../../lib/insights";
import { displayName } from "../../lib/actions";
import { parseYmd } from "../../lib/time";
import { dayDiff, daysBetween, lenOf, sd, soFar, sum, windowStarts, type CRange } from "./data";
import { durShort, siteLabel, spanOf } from "./fmt";
import { RANGE_HOUR_DAYS, type BData, type InsightExtra } from "./load";
import { amt as amtW, frac as fracW, tot as totW } from "./words";

export type Group = 1 | 2 | 3;
export type Family =
  | "total" | "run" | "startend" | "late" | "gap" | "conc" | "recap" | "first"
  | "riser" | "faller" | "young" | "new" | "comeback" | "dropped" | "apphour" | "site"
  | "streak" | "apphigh" | "rank" | "milestone";
export type Glyph = "sigma" | "timer" | "sunrise" | "moon" | "layers" | "trophy" | "calendar";
export interface Subject {
  kind: "app" | "site" | "cat" | "none";
  id: number;
  icon?: string;
  /** display name (letter avatar when there is no icon) */
  name?: string;
  /** category id (apps: their category) */
  cat?: number;
}
/** The four visuals that read without a legend (§9.5.2). */
export type Visual =
  /** now (subject colour) vs usual (muted), one shared scale; live = hatched end */
  | { kind: "pair"; now: number; usual: number; live?: boolean }
  /** the last 14 days (null = computer not used that day, a gap), today's dot; no mean line */
  | { kind: "spark14"; values: (number | null)[] }
  /** one dot per day: used / not used / computer not used */
  | { kind: "dots"; cells: ("on" | "off" | "none")[] }
  /** 24 cells for this day only; highlighted hours [a, b) in the subject colour, other used hours muted */
  | { kind: "when24"; hours: number[]; span: [number, number] };

export interface Insight {
  id: string;
  family: Family;
  group: Group;
  tier: "sig" | "fb";
  score: number;
  /** novelty key: template + subject + the number that matters */
  key: string;
  /** what the row is about (caps + click target) */
  subject: Subject;
  /** what the icon column shows: an app / site icon, or a day-level glyph */
  mark: Subject | Glyph;
  /** the full sentence: `**x**` = the one bold number, `[[name]]` = an app / site name (weight 500, never bold) */
  headline: string;
  /** small muted tag: what "平时" was ("平时 9h 46m", "上次 12/12"); may be empty */
  context: string;
  /** narrower variants (used when the full one does not fit, and always at the smallest size) */
  short?: { headline?: string; context?: string };
  visual?: Visual;
  /** tooltip: the full sentence, then what "平时" means here in words */
  tip: string[];
  to?: string;
  /** always the first row of its group */
  pin?: boolean;
}
export interface InsightGroup {
  group: Group;
  label: string;
  rows: Insight[];
}
export interface InsightResult {
  groups: InsightGroup[];
  /** fewer than 7 recorded days in total */
  young: number | null;
  /** muted header note: 和你平时比 / 和前几周比 */
  basis: string;
}

export interface InsightCtx {
  r: CRange;
  b: BData;
  x: InsightExtra;
  now: Date;
  webEnabled: boolean;
}

const H = 3600;
const M = 60;
const NONE: Subject = { kind: "none", id: 0 };
const zero24 = () => new Array(24).fill(0) as number[];
const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const mean = (xs: number[]) => (xs.length ? sum(xs) / xs.length : 0);
const median = (xs: number[]) => {
  if (!xs.length) return 0;
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};
const nm = (a: App) => displayName(a).replace(/\*/g, "").replace(/\[\[|\]\]/g, "").trim() || a.name;
/** the one bold number */
const B = (s: string) => `**${s}**`;
/** an app / site name (weight 500) */
const N = (s: string) => `[[${s}]]`;
const md = (d: string) => `${Number(d.slice(5, 7))}/${Number(d.slice(8, 10))}`;
const WD = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const wdOf = (d: string) => WD[parseYmd(d).getDay()];
/** strip the markers for tooltips */
const plain = (s: string) => s.replace(/\*\*|\[\[|\]\]/g, "");

// ------------------------------------------------------------------ word helpers (§9.5.2)
/** clock hour → words; accepts the 5..29 scale (26 → 凌晨 2 点). */
export function clockWord(h: number): string {
  const x = Math.round(h);
  if (x > 24) return `凌晨 ${x - 24} 点`;
  if (x === 24) return "半夜 12 点";
  if (x < 5) return `凌晨 ${x} 点`;
  if (x < 10) return `早上 ${x} 点`;
  if (x < 12) return `上午 ${x} 点`;
  if (x === 12) return "中午 12 点";
  if (x < 18) return `下午 ${x - 12} 点`;
  return `晚上 ${x - 12} 点`;
}
const partOf = (h: number) => (h < 5 ? "凌晨" : h < 10 ? "早上" : h < 12 ? "上午" : h < 13 ? "中午" : h < 18 ? "下午" : "晚上");
const h12 = (h: number) => (h > 12 ? h - 12 : h);
/** a usual hour that may be a half (7.5): "8 点前后"; a whole one: "早上 8 点" */
function usualWord(u: number): string {
  return u % 1 ? `${Math.ceil(u) > 24 ? Math.ceil(u) - 24 : Math.ceil(u)} 点前后` : clockWord(u);
}
/** span [a, b) of clock hours: "下午 2–4 点" when both ends share a part of the day, else "上午 9 点到下午 1 点" */
function spanWord(a: number, b: number): string {
  if (partOf(a) === partOf(b) && b <= 24 && a !== 12) return `${partOf(a)} ${h12(a)}–${h12(b)} 点`;
  return `${clockWord(a)}到${clockWord(b)}`;
}
/** the part of the day a span mostly sits in (its midpoint) */
const spanPart = (a: number, b: number) => partOf(Math.floor((a + b - 1) / 2));
/** a difference in plain words (shared with the category card, ./words): 20 分钟 / 快一小时 / 1.5 小时 */
export const amt = amtW;
/** a total, one unit style on every card: 11h 18m / 40m / 3437 小时 */
export const tot = totW;
/** "多 1.5 小时" / "多了快一小时": a number gets a space, a word ("快…") takes 了 and no space */
const more = (w: string, le: string, a: string) => (/^\d/.test(a) ? `${w}${le} ${a}` : `${w}了${a}`);
/** compare x with u, phrased against `ref` (平时 / 前几周这时候 / 前几周 / 之前 / 平常的周X) */
export function vs(x: number, u: number, ref: string): string {
  const le = /前几周/.test(ref) ? "了" : "";
  if (u < 3 * M) return x >= 10 * M ? `${ref}几乎不用` : `和${ref}差不多`;
  const r = x / u;
  if (Math.abs(x - u) < 3 * M || (r >= 0.95 && r < 1.05)) return `和${ref}差不多`;
  if (r >= 1.9) {
    const n = r < 3 ? Math.round(r * 2) / 2 : Math.round(r);
    return `是${ref}的 ${n} 倍`;
  }
  if (r >= 1.7) return `比${ref}多了快一倍`;
  if (r >= 1.05) return `比${ref}${more("多", le, amt(x - u))}`;
  if (r >= 0.65) return `比${ref}${more("少", le, amt(u - x))}`;
  if (r >= 0.5) return `只有${ref}的一半多`;
  if (r >= 0.4) return `不到${ref}的一半`;
  if (r >= 0.25) return `大约${ref}的三分之一`;
  if (r >= 0.2) return `只有${ref}的四分之一左右`;
  if (r >= 0.1) return `不到${ref}的五分之一`;
  return "几乎没开";
}
/** G1 sentence with the comparison as the bold part (the total itself is on the 屏幕时间 card):
 *  周一比平时多用了 **1.5 小时** / 这周比前几周这时候少了 **4 个多小时** / 昨天只用了平时的 **一半多** */
function vsHead(who: string, x: number, u: number, ref: string): string {
  if (u < 3 * M) return `${who}用了 ${B(tot(x))}`;
  const r = x / u;
  const le = /前几周/.test(ref) ? "了" : "用了";
  if (Math.abs(x - u) < 3 * M || (r >= 0.95 && r < 1.05)) return `${who}用得和${ref}${B("差不多")}`;
  if (r >= 1.9) return `${who}用的时间是${ref}的 ${B(`${r < 3 ? Math.round(r * 2) / 2 : Math.round(r)} 倍`)}`;
  if (r >= 1.7) return `${who}比${ref}多用了${B("快一倍")}`;
  if (r >= 1.05) return `${who}比${ref}多${le} ${B(amt(x - u))}`;
  if (r >= 0.65) return `${who}比${ref}少${le} ${B(amt(u - x))}`;
  const part = r >= 0.5 ? "一半多" : r >= 0.4 ? "不到一半" : r >= 0.25 ? "三分之一左右" : r >= 0.1 ? "零头" : "一点点";
  return `${who}只用了${ref}的 ${B(part)}`;
}
/** a share in plain words (0..1): 一半多 / 三分之二 / 四分之三, otherwise 62% */
export const frac = (p: number) => fracW(p * 100);
/** a stretch of days: 9 天 / 3 周 / 两个多月 */
export function ago(n: number): string {
  if (n < 14) return `${n} 天`;
  if (n < 28) return `${Math.floor(n / 7)} 周`;
  if (n < 60) return "一个多月";
  if (n < 90) return "两个多月";
  if (n < 180) return "三个多月";
  return "半年多";
}

const SYS = /^(explorer|tai|tai-app|lockapp|searchhost|searchapp|shellexperiencehost|startmenuexperiencehost|applicationframehost|textinputhost|dwm|systemsettings)$/i;
const INSTALLER = /setup|install|update|uninst|\.tmp$|^tai-app$/i;
const BROWSERS = /^(msedge|chrome|firefox|brave|opera|vivaldi|iexplore|360se|360chrome|qqbrowser|sogouexplorer|2345explorer|liebao|maxthon|arc)$/i;
const appSubject = (a: App): Subject => ({ kind: "app", id: a.id, icon: a.iconFile || undefined, name: nm(a), cat: a.categoryId });

interface Cand {
  id: string;
  family: Family;
  group: Group;
  key: string;
  subject?: Subject;
  mark: Subject | Glyph;
  headline: string;
  context: string;
  short?: { headline?: string; context?: string };
  visual?: Visual;
  tip: string[];
  to?: string;
  pin?: boolean;
  w: number;
  strength: number;
  /** the template's own thresholds passed (§8.3 / §9.1.5) */
  sig: boolean;
}
function mk(c: Cand): Insight {
  const score = c.w * clamp(c.strength, 0, 1.5);
  return {
    id: c.id,
    family: c.family,
    group: c.group,
    key: c.key,
    subject: c.subject ?? NONE,
    mark: c.mark,
    headline: c.headline,
    context: c.context,
    short: c.short,
    visual: c.visual,
    tip: [plain(c.headline), ...c.tip].filter(Boolean),
    to: c.to,
    pin: c.pin,
    score,
    tier: c.sig && score >= 0.35 ? "sig" : "fb",
  };
}

// ------------------------------------------------------------------ shared derived values
interface Cmp {
  mode: "day" | "week" | "roll";
  /** per-app value of the period (day / week: seconds; roll: daily mean) */
  cur: Map<number, number>;
  /** per-app baseline in the same unit */
  base: Map<number, number>;
  /** week: per-app seconds of the 4 prior same periods, oldest first */
  weeks: Map<number, number>[];
  /** roll: recorded days in the two windows */
  curDays: string[];
  prevDays: string[];
}
function derive(c: InsightCtx) {
  const { r, b, x, now } = c;
  const day = r.mode === "day";
  /** custom range (§9.8.5 E): handled like the week view over windows of `len` days */
  const range = r.mode === "range";
  const len = lenOf(r);
  /** range: how many earlier windows the comparison uses (4 when ≤ 28 days, else the previous range only) */
  const nWin = range ? windowStarts(r).length - 1 : 4;
  /** the period in sentences: 这周 / 这 25 天 */
  const pnoun = range ? `这 ${len} 天` : "这周";
  /** a day inside a multi-day period: 周二 (week) / 12/3 (range) */
  const dayWord = (x: string) => (range && len > 7 ? md(x) : wdOf(x));
  const liveDay = day && r.live;
  const hoursOf = (d: string) => x.hours.get(d) ?? b.hourMap.get(d) ?? zero24();
  const dailyOf = (d: string) => x.allDaily.get(d) ?? b.daily.get(d) ?? 0;
  const rec = (d: string) => dailyOf(d) > 0;
  /** recorded days among the 28 before the period */
  const baseDays = daysBetween(sd(r.start, -28), sd(r.start, -1)).filter(rec);
  /** live: the current clock hour (hours before it are complete) */
  const cut = r.live ? now.getHours() : 24;
  /** live morning: today so far < 1h, or before 11:00 */
  const morning = liveDay && (sum(b.hours) < H || now.getHours() < 11);
  /** live day: share of a usual day already behind us, mean over the baseline days */
  const frac = liveDay
    ? mean(baseDays.map((d) => {
        const h = hoursOf(d);
        const t = sum(h);
        return t > 0 ? soFar(h, now) / t : 0;
      }).filter((v) => v > 0)) || 1
    : 1;
  const trendBy = new Map<number, AppTrend>(b.trends.map((t) => [t.app.id, t]));
  const tIdx = (d: string) => dayDiff(d, b.trendStart);
  const tVal = (id: number, d: string) => {
    const t = trendBy.get(id);
    const i = tIdx(d);
    return t && i >= 0 ? (t.series[i] ?? 0) : 0;
  };
  const apps = new Map<number, App>();
  const addA = (list: { app: App }[]) => {
    for (const a of list) if (!apps.has(a.app.id)) apps.set(a.app.id, a.app);
  };
  addA(b.apps);
  addA(x.baseApps);
  addA(b.trends);
  addA(x.young);
  addA(b.newApps);
  for (const l of x.weekApps) addA(l);
  if (x.roll) {
    addA(x.roll.cur);
    addA(x.roll.prev);
  }
  const periodSec = new Map<number, number>(b.apps.map((a) => [a.app.id, a.seconds]));
  const youngBy = new Map(x.young.map((n) => [n.app.id, n]));
  const ageOf = (id: number) => {
    const n = youngBy.get(id);
    return n ? dayDiff(r.refDay, n.firstSeen) + 1 : null;
  };
  const profOf = (id: number) => {
    const p = x.profiles.get(id);
    return p ? p.map((v) => (v * x.profileDays) / Math.max(1, baseDays.length)) : null;
  };
  const appHours = (id: number) => b.hourApps.map((l) => l.find((a) => a.app.id === id)?.seconds ?? 0);
  const recordedAll = Math.max([...x.allDaily.values()].filter((v) => v > 0).length, [...b.daily.values()].filter((v) => v > 0).length);
  const y1 = sd(r.today, -1);
  /** how a day is called in sentences (§9.5.1) */
  const nounOf = (dd: string) => (dd === r.today ? "今天" : dd === y1 ? "昨天" : dayDiff(r.today, dd) < 7 ? wdOf(dd) : "这天");
  const noun = !day ? pnoun : nounOf(r.anchor);

  // ---- per-app comparison
  let cmp: Cmp;
  const toMap = (l: AppUsage[], div = 1) => new Map<number, number>(l.map((a) => [a.app.id, a.seconds / div]));
  if (morning && x.roll) {
    const curDays = daysBetween(sd(y1, -6), y1).filter(rec);
    const prevDays = daysBetween(sd(y1, -34), sd(y1, -7)).filter(rec);
    cmp = { mode: "roll", cur: toMap(x.roll.cur, Math.max(1, curDays.length)), base: toMap(x.roll.prev, Math.max(1, prevDays.length)), weeks: [], curDays, prevDays };
  } else if (!day) {
    const weeks = x.weekApps.slice(1).map((l) => toMap(l)).reverse();
    const used = weeks.filter((m) => sum([...m.values()]) > 0);
    const base = new Map<number, number>();
    for (const m of used) for (const [id, v] of m) base.set(id, (base.get(id) ?? 0) + v / used.length);
    cmp = { mode: "week", cur: toMap(x.weekApps[0] ?? []), base, weeks, curDays: [], prevDays: [] };
  } else {
    cmp = { mode: "day", cur: periodSec, base: toMap(x.baseApps, Math.max(1, baseDays.length) / frac), weeks: [], curDays: [], prevDays: [] };
  }
  /** the word for "usual" in app rows */
  const ref = range ? (nWin > 1 ? "前几段" : `前 ${len} 天`) : cmp.mode === "week" ? (r.live ? "前几周这时候" : "前几周") : cmp.mode === "roll" ? "之前" : liveDay ? "平时这时候" : "平时";
  /** what "平时" means, in words (tooltip line 2) */
  const basisTip = range
    ? nWin > 1 ? `前几段 = 这 ${len} 天之前的 ${nWin} 段，每段 ${len} 天` : `前 ${len} 天 = ${md(r.prevStart)}–${md(r.prevEnd)}`
    : cmp.mode === "week"
    ? r.live ? `前几周这时候 = 前 4 周各自到${wdOf(r.today)}${clockWord(cut)}为止` : "前几周 = 这周之前的 4 周"
    : cmp.mode === "roll" ? `最近一周 = ${md(sd(y1, -6))}–${md(y1)} 里用过电脑的 ${cmp.curDays.length} 天；之前 = 再往前用过电脑的 ${cmp.prevDays.length} 天`
    : `平时 = 过去 4 周里用过电脑的 ${baseDays.length} 天${liveDay ? "，算到每天的这个时候" : ""}`;
  /** the app is ≥ 75% of a named category this period: its row would repeat the 分类 card's row */
  const catSec = new Map<number, number>(b.catTotals.map((t) => [t.categoryId, t.seconds]));
  const ownsCat = (a: App) => a.categoryId > 0 && (catSec.get(a.categoryId) ?? 0) > 0 && (periodSec.get(a.id) ?? 0) / catSec.get(a.categoryId)! >= 0.75;
  return { range, len, nWin, pnoun, dayWord, ownsCat, day, liveDay, morning, hoursOf, dailyOf, rec, baseDays, cut, frac, trendBy, tIdx, tVal, apps, periodSec, ageOf, profOf, appHours, recordedAll, y1, noun, nounOf, cmp, ref, basisTip };
}
type D = ReturnType<typeof derive>;

/** the app's daily values for the 14 days ending `end` (null = the computer was not used that day) */
function spark(d: D, id: number, end: string): (number | null)[] {
  return daysBetween(sd(end, -13), end).map((x) => (d.rec(x) ? d.tVal(id, x) : null));
}
/** longest run of consecutive hours with ≥ `th` seconds (hours before `cut`) */
function longestRun(h: number[], th: number, cut = 24): [number, number] {
  let best: [number, number] = [0, 0];
  let s = -1;
  for (let i = 0; i <= Math.min(24, cut); i++) {
    if (i < Math.min(24, cut) && h[i] >= th) {
      if (s < 0) s = i;
    } else if (s >= 0) {
      if (i - s > best[1] - best[0]) best = [s, i];
      s = -1;
    }
  }
  return best;
}

// ================================================================== group 1: {noun} / 这周 (day-level glyphs)
/** G1 total vs 平时 (always row 1). G7 weekday comparison replaces its comparison when it tells a different story. */
function g1(c: InsightCtx, d: D): Cand[] {
  const { r, now } = c;
  const base: Pick<Cand, "id" | "family" | "group" | "mark" | "pin" | "w" | "strength" | "sig"> = { id: "total_vs_base", family: "total", group: 1, mark: "sigma", pin: true, w: 1, strength: 0, sig: false };
  if (d.range) {
    // custom range: the range total vs the equal windows before it (whole windows; a live range counts today so far)
    const winVal = (ws: string) => sum(daysBetween(ws, sd(ws, d.len - 1)).map(d.dailyOf));
    const cur = sum(r.days.map(d.dailyOf));
    const prev = windowStarts(r).slice(1).reverse().map(winVal).filter((v) => v > 0);
    const lead = `${d.pnoun}一共`;
    const avgTip = `平均每天 ${tot(cur / d.len)}`;
    if (!prev.length || (d.nWin > 1 && prev.length < 2)) {
      return [{ ...base, key: "g1r:none", headline: `${lead} ${B(tot(cur))}`, context: avgTip, short: { headline: `${d.pnoun} ${B(tot(cur))}`, context: avgTip }, tip: [] }];
    }
    const m = mean(prev);
    return [{
      ...base, key: `g1r:${Math.round((cur - m) / 900)}`,
      headline: vsHead(d.pnoun, cur, m, d.ref), context: `${d.ref} ${tot(m)}`,
      short: { headline: `${d.pnoun} ${B(tot(cur))}`, context: `平时 ${tot(m)}` },
      visual: { kind: "pair", now: cur, usual: m, live: r.live },
      tip: [`${lead} ${tot(cur)}，${avgTip}`, d.basisTip, prev.length > 1 ? `前几段分别是 ${prev.map((v) => tot(v)).join("、")}，平均 ${tot(m)}` : "", r.live ? "今天还没过完" : ""].filter(Boolean),
    }];
  }
  if (!d.day) {
    const e = r.live ? r.elapsed.length : 7;
    const weekVal = (ws: string) => {
      let s = 0;
      for (let i = 0; i < e; i++) {
        const x = sd(ws, i);
        s += r.live && i === e - 1 ? sum(d.hoursOf(x).slice(0, d.cut)) : d.dailyOf(x);
      }
      return s;
    };
    const cur = weekVal(r.start);
    const prev = [4, 3, 2, 1].map((k) => weekVal(sd(r.start, -7 * k))).filter((v) => v > 0);
    const lead = r.live ? "这周到现在" : "这周一共";
    if (prev.length < 2) {
      return [{ ...base, key: "g1w:none", headline: `${lead} ${B(tot(cur))}`, context: "下周起和前几周比", short: { headline: `这周 ${B(tot(cur))}`, context: "下周起再比" }, tip: [] }];
    }
    const m = mean(prev);
    const ref = r.live ? "前几周这时候" : "前几周";
    return [{
      ...base, key: `g1w:${Math.round((cur - m) / 900)}`,
      headline: vsHead("这周", cur, m, ref), context: `${ref} ${tot(m)}`,
      short: { headline: `这周 ${B(tot(cur))}`, context: `平时 ${tot(m)}` },
      visual: { kind: "pair", now: cur, usual: m, live: r.live },
      tip: [`${lead} ${tot(cur)}`, d.basisTip, `前 4 周分别是 ${prev.map((v) => tot(v)).join("、")}，平均 ${tot(m)}`],
    }];
  }
  // day / live day. Live: today so far (from 05:00) vs the same stretch of a usual day, cut at the current minute.
  const H0 = now.getHours();
  const lo = d.liveDay && H0 >= 5 ? 5 : 0;
  const mf = now.getMinutes() / 60;
  const valOf = (x: string) => {
    if (!d.liveDay) return d.dailyOf(x);
    const h = d.hoursOf(x);
    return sum(h.slice(lo, H0)) + (h[H0] ?? 0) * mf;
  };
  const cur = d.liveDay ? sum(c.b.hours.slice(lo)) : d.dailyOf(r.anchor);
  const vals = d.baseDays.map(valOf);
  if (vals.length < 5) {
    const head = d.liveDay ? `今天到现在用了 ${B(tot(cur))}` : `${d.noun}用了 ${B(tot(cur))}`;
    return [{ ...base, key: "g1:none", headline: head, context: "再过几天就能和平时比", short: { headline: `用了 ${B(tot(cur))}`, context: "过几天再比" }, tip: [] }];
  }
  const m = mean(vals);
  if (d.liveDay) {
    return [{
      ...base, key: `g1:live:${Math.round((cur - m) / 600)}`,
      headline: cur >= 30 * M ? vsHead("今天到现在", cur, m, "平时这时候") : `今天到现在用了 ${B(tot(cur))}`, context: `平时这时候 ${tot(m)}`,
      short: { headline: `到现在 ${B(tot(cur))}`, context: `平时 ${tot(m)}` },
      visual: { kind: "pair", now: cur, usual: m, live: true },
      tip: [`今天到现在一共 ${tot(cur)}`, `${d.basisTip}，平均到这时候 ${tot(m)}`],
    }];
  }
  let refWord = "平时";
  let ctx = `平时 ${tot(m)}`;
  let shortCtx = ctx;
  let u = m;
  const tip = [`${d.basisTip}，平均每天 ${tot(m)}`];
  // G7: same weekday over the previous 8 weeks (day view only)
  const wd = WD[parseYmd(r.anchor).getDay()];
  const same = [1, 2, 3, 4, 5, 6, 7, 8].map((k) => sd(r.anchor, -7 * k)).filter(d.rec).map(d.dailyOf);
  if (same.length >= 4) {
    const wm = mean(same);
    const dw = cur - wm;
    const delta = cur - m;
    tip.unshift(`${d.noun}一共用了 ${tot(cur)}`);
    tip.push(`平常的${wd}（前 ${same.length} 个${wd}）平均 ${tot(wm)}`);
    if (Math.abs(dw) >= 10 * M && (Math.sign(dw) !== Math.sign(delta) || Math.abs(dw) >= 2 * Math.abs(delta))) {
      refWord = `平常的${wd}`;
      ctx = `平常${wd} ${tot(wm)}`;
      shortCtx = `${wd} ${tot(wm)}`;
      u = wm;
    }
  }
  return [{
    ...base, key: `g1:${Math.round((cur - u) / 600)}`,
    headline: vsHead(d.noun, cur, u, refWord), context: ctx,
    short: { headline: `用了 ${B(tot(cur))}`, context: shortCtx },
    visual: { kind: "pair", now: cur, usual: u }, tip,
  }];
}

/** G2 longest unbroken stretch (hours with ≥ 30m) vs the usual daily longest (day view, not live morning). */
function g2(c: InsightCtx, d: D): Cand[] {
  if (!d.day || d.morning) return [];
  const TH = 30 * M;
  const h = d.hoursOf(c.r.anchor);
  const [a, bb] = longestRun(h, TH, d.cut);
  const n = bb - a;
  const runs = d.baseDays.map((x) => {
    const [s, e] = longestRun(d.hoursOf(x), TH);
    return e - s;
  });
  if (runs.length < 5) return [];
  const med = Math.round(median(runs));
  if (n < 3 || n <= med) return [];
  return [{
    id: "longest_run", family: "run", group: 1, key: `g2:${a}:${n}`, mark: "timer",
    headline: `从${clockWord(a)}一直用到${clockWord(bb)}，${B(`${n} 小时`)}没怎么停`, context: `平时最多连用 ${med} 小时`,
    short: { headline: `连着用了 ${B(`${n} 小时`)}`, context: `平时 ${med} 小时` },
    visual: { kind: "when24", hours: h, span: [a, bb] },
    tip: ["每小时都用了半小时以上才算连着用", `平时一天最多连着用 ${med} 小时左右`],
    w: 0.7, strength: (n - med) / 4, sig: true,
  }];
}

/** G3 start / end of the day moved ≥ 2h from the usual (day: the day; week: the most shifted day). */
function g3(c: InsightCtx, d: D): Cand[] {
  const { r } = c;
  if (d.morning || (d.range && d.len > RANGE_HOUR_DAYS)) return [];
  const spanFor = (x: string) => spanOf(d.hoursOf(x), d.hoursOf(sd(x, 1)));
  const base = d.baseDays.map(spanFor).filter((s): s is NonNullable<typeof s> => !!s);
  if (base.length < 5) return [];
  const uf = median(base.map((s) => s.first));
  const ul = median(base.map((s) => s.last));
  type Hit = { day: string; kind: "start" | "end"; delta: number; h: number };
  const hits: Hit[] = [];
  const days = d.day ? [r.anchor] : r.elapsed;
  for (const x of days) {
    const s = spanFor(x);
    if (!s) continue;
    const late = s.first - Math.ceil(uf);
    const early = s.first - Math.floor(uf);
    const df = late > 0 ? late : early < 0 ? early : 0;
    if (Math.abs(df) >= 2) hits.push({ day: x, kind: "start", delta: df, h: s.first });
    // the end is only known once the day (and its 0–4 点 tail) is over
    const finished = x < r.today && !(x === d.y1 && c.now.getHours() < 5);
    if (finished) {
      const dl = s.last > ul ? s.last - Math.ceil(ul) : s.last - Math.floor(ul);
      if (Math.abs(dl) >= 2) hits.push({ day: x, kind: "end", delta: dl, h: s.last });
    }
  }
  if (!hits.length) return [];
  const t = hits.sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta))[0];
  const pre = d.day ? "" : `${d.dayWord(t.day)}${d.range && d.len > 7 ? " " : ""}`;
  const later = t.delta > 0;
  const dh = B(`${Math.abs(t.delta)} 小时`);
  const cw = clockWord(t.h);
  /** short usual hour: "8 点" (a half reads as the next hour), past midnight on the 24h clock */
  const hu = (u: number) => `${Math.ceil(u) % 24} 点`;
  let headline: string;
  let short: string;
  let ctx: string;
  let sctx: string;
  if (t.kind === "start") {
    headline = `${pre}${cw}${later ? "才" : "就"}开始用电脑，${later ? "晚" : "早"}了 ${dh}`;
    short = `${pre}${cw}${later ? "才" : "就"}开始`;
    ctx = `平时${usualWord(uf).includes("前后") ? " " : ""}${usualWord(uf)}`;
    sctx = `平时 ${hu(uf)}`;
  } else {
    headline = later ? `${pre}一直用到${cw}，晚了 ${dh}` : `${pre}${cw}就停了，早了 ${dh}`;
    short = later ? `${pre}用到${cw}` : `${pre}${cw}就停了`;
    ctx = `平时${usualWord(ul).includes("前后") ? " " : ""}${usualWord(ul)}停`;
    sctx = `平时 ${hu(ul)}停`;
  }
  const hrs = d.hoursOf(t.day);
  // the highlighted hour: the first used hour, or the last one (5..29 scale → that day's clock; past midnight shows 23)
  const hh = t.kind === "start" ? t.h : Math.min(23, t.h - 1);
  return [{
    id: "start_end_shift", family: "startend", group: 1, key: `g3:${t.day}:${t.kind}:${t.h}`, mark: t.kind === "start" ? "sunrise" : "moon",
    headline, context: ctx, short: { headline: short, context: sctx },
    visual: { kind: "when24", hours: hrs, span: [hh, hh + 1] },
    tip: [`${d.basisTip}，平时${t.kind === "start" ? "开始" : "停下"}的时间在${usualWord(t.kind === "start" ? uf : ul)}`, "一小时里用了 2 分钟以上才算在用"],
    w: 0.7, strength: Math.abs(t.delta) / 4, sig: true,
  }];
}

/** G4 late night (0–4 点 of the calendar day) with the count this month (week: nights this week). */
function g4(c: InsightCtx, d: D): Cand[] {
  const { r, b } = c;
  if (d.morning || (d.range && d.len > RANGE_HOUR_DAYS)) return [];
  const lateOf = (x: string) => sum(d.hoursOf(x).slice(0, 5));
  const TH = 20 * M;
  const monthStart = `${r.refDay.slice(0, 8)}01`;
  const month = daysBetween(monthStart, r.refDay);
  const baseLate = d.baseDays.map(lateOf);
  const lastHour = (x: string) => d.hoursOf(x).slice(0, 5).reduce((m, v, h) => (v >= 120 ? h : m), 0);
  if (d.day) {
    const xv = lateOf(r.anchor);
    if (xv < TH) return [];
    const habitual = baseLate.length >= 5 && baseLate.filter((v) => v >= TH).length / baseLate.length >= 0.6;
    if (habitual && Math.abs(xv - median(baseLate)) < 30 * M) return [];
    const nth = month.filter((x) => lateOf(x) >= TH).indexOf(r.anchor) + 1;
    let prevLate = "";
    for (let k = 1; k <= 60 && !prevLate; k++) if (lateOf(sd(r.anchor, -k)) >= TH) prevLate = sd(r.anchor, -k);
    const drv = new Map<number, { app: App; s: number }>();
    for (let i = 0; i < 5; i++) for (const a of b.hourApps[i] ?? []) drv.set(a.app.id, { app: a.app, s: (drv.get(a.app.id)?.s ?? 0) + a.seconds });
    const top = [...drv.values()].sort((p, q) => q.s - p.s)[0];
    const dom = top && top.s / xv >= 0.5 ? top : null;
    return [{
      id: "late_night", family: "late", group: 1, key: `g4:${r.anchor}`, mark: dom ? appSubject(dom.app) : "moon",
      headline: `凌晨还用了 ${B(tot(xv))}，${nth > 1 ? `这个月第 ${nth} 次了` : "这个月头一回"}`,
      context: nth > 1 && prevLate ? `上次 ${md(prevLate)}` : "",
      short: { headline: `凌晨用了 ${B(tot(xv))}`, context: nth > 1 && prevLate ? `上次 ${md(prevLate)}` : "" },
      visual: { kind: "when24", hours: d.hoursOf(r.anchor), span: [0, Math.min(5, lastHour(r.anchor) + 1)] },
      tip: [`半夜 12 点到早上 5 点之间用了 ${tot(xv)}，最晚到凌晨 ${lastHour(r.anchor) + 1} 点${dom ? `，大多在 ${nm(dom.app)}` : ""}`, "这段时间用了 20 分钟以上才算"],
      w: 0.75, strength: xv / H + (nth >= 3 ? 0.2 : 0), sig: true,
    }];
  }
  const nights = r.elapsed.filter((x) => lateOf(x) >= TH);
  if (nights.length < 2) return [];
  const latest = Math.max(...nights.map(lastHour)) + 1;
  // previous windows with loaded hours (the 28 days before the period)
  const wins = windowStarts(r).slice(1).filter((ws) => ws >= sd(r.start, -28));
  const prevN = wins.map((ws) => daysBetween(ws, sd(ws, d.len - 1)).filter((x) => lateOf(x) >= TH).length);
  const pm = mean(prevN);
  const unit = d.range ? "段" : "周";
  return [{
    id: "late_night", family: "late", group: 1, key: `g4w:${nights.length}`, mark: "moon",
    headline: `${d.pnoun}有 ${B(`${nights.length} 个晚上`)}用到凌晨`, context: `最晚到凌晨 ${latest} 点`,
    short: { headline: `${B(`${nights.length} 晚`)}用到凌晨`, context: `最晚 ${latest} 点` },
    tip: [`${nights.map(d.dayWord).join("、")}`, prevN.length ? `前 ${prevN.length} ${unit}分别有 ${prevN.join("、")} 个晚上` : "", "半夜 12 点到早上 5 点之间用了 20 分钟以上才算"].filter(Boolean),
    w: 0.75, strength: nights.length / 3 - pm / 4 + 0.2, sig: nights.length > pm + 1,
  }];
}

/** overnight gap (hours) before day `x`: last active hour before x 05:00 → first active hour from x 05:00 */
function nightGap(d: D, x: string, cut = 24): { last: number; first: number; g: number } | null {
  const p = d.hoursOf(sd(x, -1));
  const t = d.hoursOf(x);
  const seq = [...p.slice(5, 24), ...t.slice(0, 24)];
  const lim = 19 + Math.min(24, cut);
  let last = -1;
  for (let i = 0; i < 24; i++) if (seq[i] >= 120) last = i;
  let first = -1;
  for (let i = 24; i < lim; i++) if (seq[i] >= 120) { first = i; break; }
  if (last < 0 || first < 0) return null;
  return { last, first, g: first - last - 1 };
}
/** G5 time away overnight vs usual ("离开电脑", never 睡). FB in live mode. */
function g5(c: InsightCtx, d: D): Cand[] {
  if (!d.day) return [];
  const { r } = c;
  const gp = nightGap(d, r.anchor, d.liveDay ? d.cut + 1 : 24);
  if (!gp) return [];
  const us = d.baseDays.filter((x) => d.rec(sd(x, -1))).map((x) => nightGap(d, x)).filter((v): v is NonNullable<typeof v> => !!v).map((v) => v.g);
  if (us.length < 5) return [];
  const u = Math.round(median(us));
  const diff = gp.g - u;
  const sig = Math.abs(diff) >= 1.5;
  if (!sig && !d.liveDay) return [];
  // seq index → clock: 0..18 = previous day 5..23, 19..23 = this day 0..4
  const lastClock = gp.last <= 18 ? gp.last + 5 : gp.last - 19;
  const isToday = r.anchor === r.today;
  const left = gp.last <= 18
    ? lastClock >= 18 ? `${isToday ? "昨晚" : "前一晚"} ${lastClock - 12} 点多` : `${isToday ? "昨天" : "前一天"}${clockWord(lastClock)}多`
    : lastClock === 0 ? "半夜 12 点多" : `凌晨 ${lastClock} 点多`;
  const back = gp.first - 19;
  return [{
    id: "rest_gap", family: "gap", group: 1, key: `g5:${r.anchor}:${gp.g}`, mark: "moon",
    headline: `${left}离开电脑，隔了 ${B(`${gp.g} 小时`)}才回来`, context: `平时 ${u} 小时`,
    short: { headline: `离开电脑 ${B(`${gp.g} 小时`)}`, context: `平时 ${u} 小时` },
    visual: { kind: "pair", now: gp.g, usual: u },
    tip: [`${clockWord(back)}回来`, `${d.basisTip}，晚上平时离开 ${u} 小时左右`],
    w: 0.55, strength: Math.abs(diff) / 3, sig,
  }];
}

/** top-3 share of one period from per-app seconds */
function top3(m: Map<number, number>): { share: number; ids: number[]; total: number } {
  const list = [...m.entries()].filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
  const total = sum(list.map(([, v]) => v));
  return { share: total > 0 ? sum(list.slice(0, 3).map(([, v]) => v)) / total : 0, ids: list.slice(0, 3).map(([id]) => id), total };
}
/** G6 concentration: the share of the top 3 apps vs usual (FB; significant from 8 points). */
function g6(c: InsightCtx, d: D): Cand[] {
  if (d.morning) return [];
  let cur: ReturnType<typeof top3>;
  let usualVals: number[];
  if (d.day) {
    cur = top3(d.periodSec);
    usualVals = d.baseDays.map((x) => {
      const vals = c.b.trends.map((t) => d.tVal(t.app.id, x)).sort((a, b) => b - a);
      const t = d.dailyOf(x);
      return t > 0 ? Math.min(1, sum(vals.slice(0, 3)) / t) : 0;
    }).filter((v) => v > 0);
  } else {
    cur = top3(d.cmp.cur);
    usualVals = d.cmp.weeks.map((m) => top3(m)).filter((t) => t.total > 0).map((t) => t.share);
  }
  if (cur.total < H || usualVals.length < 2) return [];
  const u = mean(usualVals);
  const diff = (cur.share - u) * 100;
  const names = cur.ids.map((id) => (d.apps.get(id) ? nm(d.apps.get(id)!) : "?"));
  const clause = diff <= -8 ? "，时间比平时分散" : diff >= 8 ? "，比平时更集中" : "";
  return [{
    id: "concentration", family: "conc", group: 1, key: `g6:${Math.round(cur.share * 20)}`, mark: "layers",
    headline: `最常用的 3 个应用占了 ${B(frac(cur.share))}${clause}`, context: `平时占${frac(u).endsWith("%") ? " " : ""}${frac(u)}`,
    short: { headline: `前 3 个应用 ${B(frac(cur.share))}`, context: `平时 ${Math.round(u * 100)}%` },
    visual: { kind: "pair", now: cur.share, usual: u },
    tip: [`${names.join("、")}，一共占 ${Math.round(cur.share * 100)}%，平时 ${Math.round(u * 100)}%`],
    w: 0.6, strength: Math.abs(diff) / 15, sig: Math.abs(diff) >= 8,
  }];
}

/** G8 yesterday recap (live morning only): yesterday vs usual + its start. */
function g8(c: InsightCtx, d: D): Cand[] {
  if (!d.liveDay) return [];
  const y = d.y1;
  const x = d.dailyOf(y);
  if (!(x > 0)) return [];
  const bd = daysBetween(sd(y, -28), sd(y, -1)).filter(d.rec).map(d.dailyOf);
  if (bd.length < 5) return [];
  const u = mean(bd);
  const d90 = daysBetween(sd(y, -89), y).filter(d.rec).map(d.dailyOf);
  const asc = [...d90].sort((a, b) => a - b);
  const k = Math.min(asc.indexOf(x) + 1, asc.length - asc.lastIndexOf(x));
  const s = spanOf(d.hoursOf(y), d.hoursOf(c.r.today));
  const base = d.baseDays.map((dd) => spanOf(d.hoursOf(dd), d.hoursOf(sd(dd, 1)))).filter((v): v is NonNullable<typeof v> => !!v);
  const uf = median(base.map((v) => v.first));
  let startTxt = "";
  if (s && base.length >= 5) {
    if (s.first - Math.ceil(uf) >= 2) startTxt = `，${clockWord(s.first)}才开始`;
    else if (s.first - Math.floor(uf) <= -2) startTxt = `，${clockWord(s.first)}就开始了`;
  }
  const r = x / u;
  const headline = r < 0.9 ? `昨天只用了 ${B(tot(x))}${startTxt || `，${vs(x, u, "平时")}`}` : `昨天用了 ${B(tot(x))}，${vs(x, u, "平时")}`;
  return [{
    id: "yesterday_recap", family: "recap", group: 1, key: `g8:${y}`, mark: "calendar",
    headline, context: `平时 ${tot(u)}`, short: { headline: `昨天 ${B(tot(x))}`, context: `平时 ${tot(u)}` },
    visual: { kind: "pair", now: x, usual: u },
    tip: [`平时 = 昨天之前 4 周里用过电脑的 ${bd.length} 天，平均每天 ${tot(u)}`],
    w: 0.6, strength: Math.max(Math.abs(1 - r) * 1.5, k <= 5 ? 0.8 : 0) + 0.3, sig: k <= 5 || Math.abs(1 - r) >= 0.25,
  }];
}

/** G9 the first app of the day, when it is not one of the usual first apps. */
function g9(c: InsightCtx, d: D): Cand[] {
  if (!d.day || d.morning) return [];
  const list = c.b.hourApps;
  const fh = list.findIndex((l, h) => h >= 5 && l.length > 0 && l[0].seconds >= 10 * M && !SYS.test(l[0].app.name));
  if (fh < 0) return [];
  const a = list[fh][0];
  const usual = [...c.x.usualFirst.values()].filter((v): v is AppUsage => !!v).map((v) => v.app.id);
  if (usual.length < 4) return [];
  if (usual.filter((id) => id === a.app.id).length / usual.length >= 0.25) return [];
  const counts = new Map<number, number>();
  for (const id of usual) counts.set(id, (counts.get(id) ?? 0) + 1);
  const ua = [...counts.entries()].sort((p, q) => q[1] - p[1])[0];
  const uApp = ua ? d.apps.get(ua[0]) ?? [...c.x.usualFirst.values()].find((v) => v?.app.id === ua[0])?.app : undefined;
  const name = nm(a.app);
  return [{
    id: "first_app", family: "first", group: 1, key: `g9:${a.app.id}`, subject: appSubject(a.app), mark: appSubject(a.app),
    headline: `${d.noun}先打开的是 ${N(name)}，${clockWord(fh)}`, context: uApp ? `平时先开 ${nm(uApp)}` : "",
    short: { headline: `先开 ${N(name)}`, context: uApp ? `平时 ${nm(uApp)}` : "" },
    visual: { kind: "when24", hours: d.appHours(a.app.id), span: [fh, fh + 1] },
    tip: [`前 7 天每天先打开的：${[...c.x.usualFirst.values()].filter((v): v is AppUsage => !!v).map((v) => nm(v.app)).join("、")}`],
    to: `/app/${a.app.id}`, w: 0.45, strength: 0.85, sig: true,
  }];
}

// ================================================================== group 2: 应用 / 最近一周 (app icons)
/** live morning: the rolling 7-day daily mean vs the 28 recorded days before (pinned first row of group 2) */
function gRoll(_c: InsightCtx, d: D): Cand[] {
  if (d.cmp.mode !== "roll") return [];
  const cur = d.cmp.curDays.map(d.dailyOf);
  const prev = d.cmp.prevDays.map(d.dailyOf);
  if (!cur.length || prev.length < 5) return [];
  const a = mean(cur);
  const p = mean(prev);
  return [{
    id: "roll_total", family: "total", group: 2, key: `roll:${Math.round((a - p) / 600)}`, mark: "sigma", pin: true,
    headline: `最近一周每天用 ${B(tot(a))}，${vs(a, p, "之前")}`, context: `之前每天 ${tot(p)}`,
    short: { headline: `最近每天 ${B(tot(a))}`, context: `之前 ${tot(p)}` },
    visual: { kind: "spark14", values: daysBetween(sd(d.y1, -13), d.y1).map((x) => (d.rec(x) ? d.dailyOf(x) : null)) },
    tip: [d.basisTip],
    w: 1, strength: 0, sig: false,
  }];
}

/** A1 / A2 risers and fallers vs 平时 (top one of each stays as FB down to 15%). */
function aMovers(_c: InsightCtx, d: D): Cand[] {
  const cm = d.cmp;
  const out: Cand[] = [];
  const ids = new Set<number>([...cm.cur.keys(), ...cm.base.keys()]);
  const minAbs = cm.mode === "week" ? 30 * M : 15 * M;
  const scale = 1.5 * H;
  const ref = d.ref;
  const tagRef = cm.mode === "roll" ? "之前每天" : ref;
  const shortRef = cm.mode === "roll" ? "之前" : "平时";
  for (const id of ids) {
    const app = d.apps.get(id);
    if (!app || SYS.test(app.name) || INSTALLER.test(app.name)) continue;
    if (cm.mode !== "roll" && d.ownsCat(app)) continue;
    const age = d.ageOf(id);
    if (age != null && age < 28) continue;
    const xv = cm.cur.get(id) ?? 0;
    const bv = cm.base.get(id) ?? 0;
    const dd = xv - bv;
    const rel = Math.abs(dd) / Math.max(bv, 1);
    if (Math.abs(dd) < 10 * M || rel < 0.15) continue;
    const up = dd > 0;
    const name = nm(app);
    let visual: Visual = { kind: "pair", now: xv, usual: bv, live: d.liveDay };
    let where = "";
    let note = "";
    if (cm.mode === "roll") {
      visual = { kind: "spark14", values: spark(d, id, d.y1) };
    } else if (cm.mode === "day" && up && !d.liveDay) {
      // concentrated rise: ≥ 60% of the gain inside ≤ 3 adjacent hours → show when
      const prof = d.profOf(id);
      if (prof) {
        const ah = d.appHours(id);
        let best = { s: 0, n: 1, v: -Infinity };
        for (let n = 1; n <= 3; n++) for (let s = 0; s + n <= 24; s++) {
          const v = sum(ah.slice(s, s + n)) - sum(prof.slice(s, s + n));
          if (v > best.v + 5 * M * (n - best.n)) best = { s, n, v };
        }
        if (best.v >= 0.6 * dd) {
          visual = { kind: "when24", hours: ah, span: [best.s, best.s + best.n] };
          where = `，大多在${spanPart(best.s, best.s + best.n)}`;
          note = `多在${spanWord(best.s, best.s + best.n)}`;
        }
      }
    }
    const phrase = vs(xv, bv, ref);
    let headline: string;
    if (cm.mode === "roll") headline = `${N(name)} 最近每天 ${B(tot(xv))}，${phrase}`;
    else if (cm.mode === "week") headline = `${N(name)} ${d.pnoun} ${B(tot(xv))}，${phrase}`;
    else if (up) headline = `${N(name)} 用了 ${B(tot(xv))}，${phrase}${where}`;
    else headline = phrase === "几乎没开" ? `${N(name)} 几乎没开，只用了 ${B(tot(xv))}` : `${N(name)} 只用了 ${B(tot(xv))}，${phrase}`;
    out.push({
      id: up ? "app_riser" : "app_faller", family: up ? "riser" : "faller", group: 2, key: `a1:${id}:${Math.round(dd / 600)}`,
      subject: appSubject(app), mark: appSubject(app), headline, context: `${tagRef} ${tot(bv)}`,
      short: { headline: cm.mode === "roll" ? `${N(name)} 每天 ${B(tot(xv))}` : `${N(name)} ${B(tot(xv))}`, context: `${shortRef} ${tot(bv)}` },
      visual,
      tip: [note, d.basisTip].filter(Boolean),
      to: `/app/${id}`, w: 0.8, strength: Math.abs(dd) / scale, sig: Math.abs(dd) >= minAbs && rel >= 0.25,
    });
  }
  return out;
}

/** A3 a young app (first used ≤ 45 days ago) that already piled up hours (summed logs). */
function aYoung(c: InsightCtx, d: D): Cand[] {
  const { r } = c;
  const out: Cand[] = [];
  for (const n of c.x.young) {
    if (n.firstSeen >= r.start || SYS.test(n.app.name) || INSTALLER.test(n.app.name)) continue;
    const age = dayDiff(r.refDay, n.firstSeen) + 1;
    const cum = n.seconds;
    if (age > 45 || cum < 5 * H) continue;
    const t = d.trendBy.get(n.app.id);
    const days = daysBetween(n.firstSeen, r.refDay);
    const used = t ? days.filter((x) => d.tVal(n.app.id, x) > 0).length : 0;
    const name = nm(n.app);
    const roll = d.cmp.mode === "roll";
    const avg = roll ? d.cmp.cur.get(n.app.id) ?? 0 : 0;
    out.push({
      id: "young_app", family: "young", group: 2, key: `a3:${n.app.id}:${Math.floor(cum / (5 * H))}`, subject: appSubject(n.app), mark: appSubject(n.app),
      headline: `${N(name)} ${ago(age)}前才开始用，已经用了 ${B(amt(cum))}`,
      context: roll ? `最近每天 ${tot(avg)}` : `${md(n.firstSeen)} 开始用`,
      short: { headline: `${N(name)} 共 ${B(amt(cum))}`, context: roll ? `每天 ${tot(avg)}` : `${md(n.firstSeen)} 起` },
      visual: t ? { kind: "spark14", values: spark(d, n.app.id, r.refDay) } : undefined,
      tip: [`一共 ${durShort(cum)}，${age} 天里有 ${used} 天用过${used ? `，用的那些天平均 ${tot(cum / used)}` : ""}`],
      to: `/app/${n.app.id}`, w: 0.8, strength: Math.min(1.5, cum / (20 * H)) * (age <= 30 ? 1 : 0.75), sig: true,
    });
  }
  return out;
}

/** A4 the first ever use of an app inside the period. */
function aNew(c: InsightCtx, d: D): Cand[] {
  if (d.morning) return [];
  const list = c.b.newApps.filter((n) => n.seconds >= 10 * M && !INSTALLER.test(n.app.name) && !INSTALLER.test(nm(n.app)) && !SYS.test(n.app.name));
  return list.map((n) => {
    const ah = d.day ? d.appHours(n.app.id) : zero24();
    const fh = ah.findIndex((v) => v > 0);
    let lh = fh;
    ah.forEach((v, h) => v > 0 && (lh = h));
    const name = nm(n.app);
    return {
      id: "new_app", family: "new", group: 2, key: `a4:${n.app.id}`, subject: appSubject(n.app), mark: appSubject(n.app),
      headline: `第一次用 ${N(name)}，用了 ${B(tot(n.seconds))}`,
      context: d.day && fh >= 0 ? `${clockWord(fh)}开始` : `${d.dayWord(n.firstSeen)}开始`,
      short: { headline: `新应用 ${N(name)}`, context: d.day && fh >= 0 ? `${fh} 点起` : `${d.dayWord(n.firstSeen)}起` },
      visual: d.day && fh >= 0 ? { kind: "when24", hours: ah, span: [fh, lh + 1] } : undefined,
      tip: [`${md(n.firstSeen)} 第一次用`, "安装程序不算"],
      to: `/app/${n.app.id}`, w: 0.8, strength: n.seconds / H, sig: true,
    } satisfies Cand;
  });
}

/** A5 an app back after a break of ≥ 14 days. */
function aComeback(c: InsightCtx, d: D): Cand[] {
  // a long range has no "before" inside the 90-day trends: skip
  if (d.morning || (d.range && d.len > 62)) return [];
  const out: Cand[] = [];
  const si = d.tIdx(c.r.start);
  for (const t of c.b.trends) {
    const xv = d.periodSec.get(t.app.id) ?? 0;
    if (xv < 15 * M || SYS.test(t.app.name)) continue;
    let last = -1;
    for (let i = Math.min(si, t.series.length) - 1; i >= 0; i--) if (t.series[i] > 0) { last = i; break; }
    let gap: number;
    if (last >= 0) gap = si - last - 1;
    else if ((c.x.cum.get(t.app.id) ?? 0) - sum(t.series) > 120 && d.ageOf(t.app.id) == null) gap = Math.max(si, 90);
    else continue;
    if (gap < 14) continue;
    const name = nm(t.app);
    out.push({
      id: "comeback_app", family: "comeback", group: 2, key: `a5:${t.app.id}`, subject: appSubject(t.app), mark: appSubject(t.app),
      headline: `隔了${ago(gap)}又打开 ${N(name)}，用了 ${B(tot(xv))}`,
      context: last >= 0 ? `上次 ${md(sd(c.b.trendStart, last))}` : "三个多月没开过",
      short: { headline: `又用 ${N(name)}`, context: last >= 0 ? `上次 ${md(sd(c.b.trendStart, last))}` : "三个多月没开" },
      tip: ["隔了两周以上、用了 15 分钟以上才算"],
      to: `/app/${t.app.id}`, w: 0.75, strength: Math.min(1, gap / 60) * Math.min(1, xv / (30 * M)) + 0.2, sig: true,
    });
  }
  return out;
}

/** A6 an app used daily before that has not been opened for ≥ 7 days. */
function aDropped(c: InsightCtx, d: D): Cand[] {
  const end = d.tIdx(c.r.refDay);
  const out: Cand[] = [];
  for (const t of c.b.trends) {
    if (SYS.test(t.app.name)) continue;
    let last = -1;
    for (let i = end; i >= 0; i--) if (t.series[i] > 0) { last = i; break; }
    if (last < 0) continue;
    const n = end - last;
    if (n < 7) continue;
    const prior = t.series.slice(Math.max(0, last - 27), last + 1);
    const recN = prior.filter((_, k) => d.rec(sd(c.b.trendStart, Math.max(0, last - 27) + k))).length;
    const used = prior.filter((v) => v > 0).length;
    const avg = sum(prior) / Math.max(1, recN);
    if (used < 5 || avg < 20 * M) continue;
    const name = nm(t.app);
    out.push({
      id: "dropped_app", family: "dropped", group: 2, key: `a6:${t.app.id}:${n}`, subject: appSubject(t.app), mark: appSubject(t.app),
      headline: `${N(name)} 已经 ${B(`${n} 天`)}没打开了`, context: `以前每天 ${tot(avg)}`,
      short: { headline: `${N(name)} ${B(`${n} 天`)}没开`, context: `以前 ${tot(avg)}` },
      visual: { kind: "spark14", values: spark(d, t.app.id, c.r.refDay) },
      tip: [`最后一次是 ${md(sd(c.b.trendStart, last))}`],
      to: `/app/${t.app.id}`, w: 0.6, strength: Math.min(1, n / 14) * Math.min(1, avg / H) + 0.25, sig: true,
    });
  }
  return out;
}

/** A7 an app in hours where it is normally absent (day view, not live morning). */
function aHour(c: InsightCtx, d: D): Cand[] {
  if (!d.day || d.morning) return [];
  const out: Cand[] = [];
  // the top riser carries its own "when" strip (A1), so A7 is folded into it (§9.1.5)
  let top = { id: -1, dd: 0 };
  for (const [id, xv] of d.cmp.cur) {
    const dd = xv - (d.cmp.base.get(id) ?? 0);
    if (dd > top.dd && (d.ageOf(id) ?? 99) >= 28) top = { id, dd };
  }
  const seen = new Set<number>([top.id]);
  for (const list of c.b.hourApps) for (const a of list) {
    if (seen.has(a.app.id) || SYS.test(a.app.name)) continue;
    seen.add(a.app.id);
    const prof = d.profOf(a.app.id);
    if (!prof) continue;
    const ah = d.appHours(a.app.id);
    let best: { s: number; n: number; x: number; u: number; st: number } | null = null;
    for (let n = 1; n <= 3; n++) for (let s = 0; s + n <= 24; s++) {
      const win = ah.slice(s, s + n);
      if (win.some((v) => v < 5 * M)) continue;
      const xv = sum(win);
      const u = sum(prof.slice(s, s + n));
      if (xv < 20 * M || u > xv / 3) continue;
      const st = (xv / (40 * M)) * (1 - u / xv);
      if (!best || st > best.st) best = { s, n, x: xv, u, st };
    }
    if (!best) continue;
    const name = nm(a.app);
    const sw = spanWord(best.s, best.s + best.n);
    out.push({
      id: "app_hour", family: "apphour", group: 2, key: `a7:${a.app.id}:${best.s}`, subject: appSubject(a.app), mark: appSubject(a.app),
      headline: `${N(name)} ${sw}用了 ${B(tot(best.x))}，${best.u < 5 * M ? "平时这时候几乎不开" : `平时这时候只有 ${tot(best.u)}`}`,
      context: `平时这时候 ${tot(best.u)}`,
      short: { headline: `${N(name)} ${sw}`, context: `平时 ${tot(best.u)}` },
      visual: { kind: "when24", hours: ah, span: [best.s, best.s + best.n] },
      tip: [d.basisTip],
      to: `/app/${a.app.id}`, w: 0.7, strength: best.st, sig: true,
    });
  }
  return out;
}

/** web data is usable: web ÷ browser-app time is at least 0.6 × its usual ratio (never shown itself, §2) */
function webOk(c: InsightCtx, d: D): boolean {
  const web = c.b.web;
  if (!c.webEnabled || !web || web.fallback) return false;
  const bIds = c.b.trends.filter((t) => BROWSERS.test(t.app.name)).map((t) => t.app.id);
  if (!bIds.length) return false;
  const curDays = d.day ? [c.r.anchor] : c.r.elapsed;
  const br = sum(curDays.flatMap((x) => bIds.map((id) => d.tVal(id, x))));
  const wv = web.summary?.totalSeconds ?? 0;
  const bBr = sum(d.baseDays.flatMap((x) => bIds.map((id) => d.tVal(id, x))));
  const bWeb = sum(d.baseDays.map((x) => web.daily.get(x) ?? 0));
  if (wv < 10 * M || br <= 0 || bBr <= 0 || bWeb <= 0) return false;
  return wv / br >= 0.6 * (bWeb / bBr);
}
/** A8 a site far above / below its usual daily level (web-coverage guard). */
function aSite(c: InsightCtx, d: D): Cand[] {
  if (d.morning || (d.range && d.len > 62) || !webOk(c, d)) return [];
  const si = (x: string) => dayDiff(x, c.x.siteStart);
  const out: Cand[] = [];
  const curDays = d.day ? [c.r.anchor] : c.r.elapsed.filter(d.rec);
  for (const t of c.x.siteTrends) {
    const xv = (d.day ? 1 : curDays.length) * mean(curDays.map((x) => t.series[si(x)] ?? 0));
    const bv = (d.day ? 1 : curDays.length) * mean(d.baseDays.map((x) => t.series[si(x)] ?? 0)) * d.frac;
    const dd = xv - bv;
    const rel = Math.abs(dd) / Math.max(bv, 1);
    if (Math.abs(dd) < 10 * M || rel < 0.15 || !(bv > 0)) continue;
    const name = siteLabel(t.site);
    const sub: Subject = { kind: "site", id: t.site.id, icon: t.site.iconFile || undefined, name };
    out.push({
      id: "site_shift", family: "site", group: 2, key: `a8:${t.site.id}:${Math.round(dd / 600)}`, subject: sub, mark: sub,
      headline: `${N(name)} ${d.day ? "" : d.pnoun}看了 ${B(tot(xv))}，${vs(xv, bv, "平时")}`, context: `平时 ${tot(bv)}`,
      short: { headline: `${N(name)} ${B(tot(xv))}`, context: `平时 ${tot(bv)}` },
      visual: { kind: "pair", now: xv, usual: bv, live: d.liveDay },
      tip: [`平时 = 过去 4 周里用过电脑的 ${d.baseDays.length} 天`],
      to: `/site/${t.site.id}`, w: 0.7, strength: Math.abs(dd) / (1.5 * H), sig: Math.abs(dd) >= 15 * M && rel >= 0.25,
    });
  }
  return out.sort((a, b) => b.strength - a.strength).slice(0, 2);
}

// ================================================================== group 3: 小纪录
/** R1 current streak at the selected day (days the computer was not used do not break it; ubiquitous apps skipped). */
function rStreak(c: InsightCtx, d: D): Cand[] {
  const { r, x } = c;
  const out: Cand[] = [];
  const i0 = (dd: string) => dayDiff(dd, x.allStart);
  for (const [id, series] of x.appDaily) {
    const app = d.apps.get(id);
    if (!app || SYS.test(app.name)) continue;
    const v = (dd: string) => series[i0(dd)] ?? 0;
    let n = 0;
    let start = r.refDay;
    let pending = false;
    let total = 0;
    for (let dd = r.refDay; dd >= x.allStart; dd = sd(dd, -1)) {
      if (!d.rec(dd)) continue;
      if (v(dd) > 0) {
        n++;
        total += v(dd);
        start = dd;
        continue;
      }
      if (dd === r.today && r.live && n === 0) {
        pending = true;
        continue;
      }
      break;
    }
    if (n <= 5) continue;
    // longest, first use and how common the app is
    let best = 0;
    let run = 0;
    let first = "";
    let active = 0;
    let recSince = 0;
    for (let dd = x.allStart; dd <= r.refDay; dd = sd(dd, 1)) {
      const used = v(dd) > 0;
      if (used && !first) first = dd;
      if (!d.rec(dd)) continue;
      if (first) recSince++;
      if (used) {
        active++;
        run++;
        best = Math.max(best, run);
      } else if (!(dd === r.today && r.live)) run = 0;
    }
    if (recSince > 0 && active / recSince >= 0.9) continue;
    const avg = total / n;
    if (avg < 10 * M) continue;
    const isRec = n >= best;
    const name = nm(app);
    const cells = daysBetween(sd(r.refDay, -13), r.refDay).map((dd) => (!d.rec(dd) ? "none" : v(dd) > 0 ? "on" : "off") as "on" | "off" | "none");
    out.push({
      id: "streak", family: "streak", group: 3, key: `r1:${id}:${n}`, subject: appSubject(app), mark: appSubject(app),
      headline: `已经连着 ${B(`${n} 天`)}用 ${N(name)}`,
      context: pending ? "今天还没开" : isRec ? `${md(start)} 起，历来最长` : `最长连着 ${best} 天`,
      short: { headline: `连着 ${B(`${n} 天`)}`, context: pending ? "今天未开" : isRec ? `${md(start)} 起` : `最长 ${best} 天` },
      visual: { kind: "dots", cells },
      tip: [`从 ${md(start)} 起，用的那些天平均 ${tot(avg)}`, "没开电脑的日子不算中断"],
      to: `/app/${id}`, w: 0.85, strength: Math.min(1, n / 30) * Math.min(1, avg / H) + (isRec ? 0.3 : 0), sig: true,
    });
  }
  return out;
}

/** R2 an app's most in N days (day view, finished days). */
function rAppHigh(c: InsightCtx, d: D): Cand[] {
  if (!d.day || c.r.live) return [];
  const out: Cand[] = [];
  const i = d.tIdx(c.r.anchor);
  for (const a of c.b.apps.slice(0, 10)) {
    const t = d.trendBy.get(a.app.id);
    if (!t || a.seconds < 30 * M || SYS.test(a.app.name)) continue;
    let j = i - 1;
    while (j >= 0 && t.series[j] < a.seconds) j--;
    const n = i - j;
    if (n < 21) continue;
    const name = nm(a.app);
    const span = j >= 0 ? ago(n) : "三个多月";
    out.push({
      id: "app_n_day_high", family: "apphigh", group: 3, key: `r2:${a.app.id}:${c.r.anchor}`, subject: appSubject(a.app), mark: appSubject(a.app),
      headline: `${N(name)} 用了 ${B(tot(a.seconds))}，${span}来最多的一天`,
      context: j >= 0 ? `上次更多是 ${md(sd(c.b.trendStart, j))}` : "",
      short: { headline: `${N(name)} ${span}来最多`, context: j >= 0 ? `上次 ${md(sd(c.b.trendStart, j))}` : "" },
      visual: { kind: "spark14", values: spark(d, a.app.id, c.r.anchor) },
      tip: [j >= 0 ? `${md(sd(c.b.trendStart, j))} 用了 ${tot(t.series[j])}` : ""],
      to: `/app/${a.app.id}`, w: 0.5, strength: Math.min(1.5, n / 90) * Math.min(1, a.seconds / H), sig: true,
    });
  }
  return out;
}

/** R3 how the day sits in the last 3 months (significant only near either end; FB in the middle). Week: the most extreme finished day. */
function rRank(c: InsightCtx, d: D): Cand[] {
  const { r } = c;
  if (d.morning || (d.day && r.live)) return [];
  const days = d.day ? [r.anchor] : r.elapsed.filter((x) => x < r.today && d.rec(x));
  let best: { day: string; k: number; short: boolean; vals: number[]; x: number; pos: number } | null = null;
  for (const day of days) {
    const x = d.dailyOf(day);
    if (!(x > 0)) continue;
    const vals = daysBetween(sd(day, -89), day).filter(d.rec).map(d.dailyOf);
    if (vals.length < 21) continue;
    const asc = [...vals].sort((a, b) => a - b);
    const kS = asc.indexOf(x) + 1;
    const kL = asc.length - asc.lastIndexOf(x);
    const short = kS < kL;
    const k = short ? kS : kL;
    if (!best || k < best.k) best = { day, k, short, vals, x, pos: (kS - 1) / Math.max(1, asc.length - 1) };
  }
  if (!best) return [];
  const who = d.day ? d.noun : d.range && d.len > 7 ? `${md(best.day)} 这天` : d.dayWord(best.day);
  const lo = Math.min(...best.vals);
  const hi = Math.max(...best.vals);
  const med = median(best.vals);
  const end = best.k <= 5;
  if (!end && (best.pos < 0.3 || best.pos > 0.7)) return [];
  let headline: string;
  let short: string;
  let ctx: string;
  let sctx: string;
  if (end) {
    const word = best.short ? "少" : "多";
    headline = best.k === 1 ? `${who}是过去 3 个月用得最${word}的一天` : `过去 3 个月，只有 ${B(`${best.k - 1} 天`)}比${who}用得${word}`;
    short = `3 个月里少有的${word}`;
    ctx = best.short ? `最少那天 ${tot(lo)}` : `最多那天 ${tot(hi)}`;
    sctx = best.short ? `最少 ${tot(lo)}` : `最多 ${tot(hi)}`;
  } else {
    headline = `${who}用得不多不少，过去 3 个月一半的日子比它多`;
    short = "不多不少的一天";
    ctx = `一般一天 ${tot(med)}`;
    sctx = tot(med);
  }
  return [{
    id: "day_rank", family: "rank", group: 3, key: `r3:${best.day}:${best.k}`, mark: "calendar",
    headline, context: ctx, short: { headline: short, context: sctx },
    tip: [`${md(best.day)} ${wdOf(best.day)}用了 ${tot(best.x)}`, `过去 3 个月里用过电脑的 ${best.vals.length} 天，一般一天 ${tot(med)}`],
    w: d.day ? 0.6 : 0.4, strength: end ? 0.7 + (5 - best.k) * 0.1 : 0.3, sig: end,
  }];
}

const MILESTONES = [100, 250, 500, 1000, 2000, 3000, 5000];
/** R4 cumulative milestones crossed inside the period: an app's hours, or this year passing last year's total. */
function rMilestone(c: InsightCtx, d: D): Cand[] {
  const { r, x } = c;
  const out: Cand[] = [];
  // window in which a crossing counts
  const wStart = d.liveDay ? sd(r.today, -6) : r.start;
  const wEnd = r.refDay;
  const when = (day: string) => (!d.day ? d.dayWord(day) : day === r.today ? "今天" : day === d.y1 ? "昨天" : dayDiff(r.today, day) < 7 ? wdOf(day) : md(day));
  // year total vs last year (Nov–Dec only)
  const Y = Number(r.refDay.slice(0, 4));
  const mon = Number(r.refDay.slice(5, 7));
  if (mon >= 11) {
    const daysPrev = daysBetween(`${Y - 1}-01-01`, `${Y - 1}-12-31`);
    const prevTot = sum(daysPrev.map(d.dailyOf));
    const prevRec = daysPrev.filter(d.rec).length;
    if (prevRec >= 100 && prevTot > 0) {
      let acc = 0;
      let cross = "";
      for (const day of daysBetween(`${Y}-01-01`, r.refDay)) {
        acc += d.dailyOf(day);
        if (!cross && acc >= prevTot) cross = day;
      }
      const ph = Math.round(prevTot / H);
      if (cross && cross >= wStart && cross <= wEnd) {
        out.push({
          id: "year_total", family: "milestone", group: 3, key: `r4y:${Y}`, mark: "trophy",
          headline: `今年一共用了 ${B(`${Math.round(acc / H)} 小时`)}，已经超过去年一整年`, context: `去年 ${ph} 小时，${when(cross)}超过`,
          short: { headline: `今年 ${B(`${Math.round(acc / H)} 小时`)}，超过去年`, context: `${when(cross)}超过` },
          tip: [`${Y} 年到 ${md(r.refDay)} 一共 ${durShort(acc)}，去年一整年 ${durShort(prevTot)}`],
          w: 0.8, strength: 1, sig: true,
        });
      } else if (!cross) {
        const gap = prevTot - acc;
        const dayMean = mean(d.baseDays.map(d.dailyOf));
        if (gap > 0 && dayMean > 0 && gap < 3 * dayMean) {
          out.push({
            id: "year_total", family: "milestone", group: 3, key: `r4y:${Y}:near`, mark: "trophy",
            headline: `今年再用 ${B(amt(gap))} 就赶上去年一整年了`, context: `去年 ${ph} 小时`,
            short: { headline: `再 ${B(amt(gap))} 追平去年`, context: `去年 ${ph}h` },
            tip: [`${Y} 年到 ${md(r.refDay)} 一共 ${durShort(acc)}，去年一整年 ${durShort(prevTot)}，还差 ${durShort(gap)}`],
            w: 0.5, strength: 0.6, sig: false,
          });
        }
      }
    }
  }
  // app hours
  const periodOf = (id: number) => (d.cmp.mode === "roll" ? (d.cmp.cur.get(id) ?? 0) * d.cmp.curDays.length : d.periodSec.get(id) ?? 0);
  const cands = new Map<number, App>();
  for (const a of c.b.apps.slice(0, 15)) cands.set(a.app.id, a.app);
  for (const n of x.young) cands.set(n.app.id, n.app);
  const firstOf = new Map(x.young.map((n) => [n.app.id, n.firstSeen]));
  for (const [id, app] of cands) {
    const end = x.cum.get(id) ?? 0;
    const start = end - periodOf(id);
    const age = d.ageOf(id);
    const ms = age != null ? [10, 20, 50, ...MILESTONES] : MILESTONES;
    ms.forEach((m, k) => {
      if (!(start < m * H && m * H <= end)) return;
      const f = firstOf.get(id);
      out.push({
        id: "milestone", family: "milestone", group: 3, key: `r4:${id}:${m}`, subject: appSubject(app), mark: appSubject(app),
        headline: `${N(nm(app))} 一共用满 ${B(`${m} 小时`)}了`, context: f ? `从 ${md(f)} 开始用` : "",
        short: { headline: `${N(nm(app))} 满 ${B(`${m} 小时`)}`, context: f ? `${md(f)} 起` : "" },
        tip: [`一共 ${durShort(end)}`],
        to: `/app/${id}`, w: 0.8, strength: 0.5 + 0.1 * k, sig: true,
      });
    });
  }
  return out;
}

const TEMPLATES: ((c: InsightCtx, d: D) => Cand[])[] = [g1, g2, g3, g4, g5, g6, g8, g9, gRoll, aMovers, aYoung, aNew, aComeback, aDropped, aHour, aSite, rStreak, rAppHigh, rRank, rMilestone];
/** display order inside group 1: the day's story, not the score */
const G1_ORDER = ["total_vs_base", "longest_run", "start_end_shift", "late_night", "rest_gap", "yesterday_recap", "concentration", "first_app"];

// ------------------------------------------------------------------ novelty (live periods only)
const SEEN_KEY = "tai.ov.seen.v1";
type Seen = Record<string, string[]>;
function readSeen(): Seen {
  try {
    return JSON.parse(localStorage.getItem(SEEN_KEY) ?? "{}") as Seen;
  } catch {
    return {};
  }
}
export function markShown(list: Insight[], today: string) {
  const s = readSeen();
  for (const i of list) {
    if (i.pin) continue;
    const ds = s[i.key] ?? [];
    if (!ds.includes(today)) s[i.key] = [...ds, today].slice(-4);
  }
  for (const k of Object.keys(s)) if (!s[k].some((d) => d >= sd(today, -7))) delete s[k];
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify(s));
  } catch {
    /* ignore */
  }
}

// ------------------------------------------------------------------ selection (§9.1.4)
function select(all: Insight[], n: number, morning: boolean): Insight[] {
  const maxG: Record<Group, number> = { 1: morning ? Math.min(3, Math.ceil(0.4 * n)) : Math.ceil(0.4 * n), 2: Math.ceil(0.45 * n), 3: n };
  const out: Insight[] = [];
  const cnt: Record<Group, number> = { 1: 0, 2: 0, 3: 0 };
  const fam = new Map<Family, number>();
  const subj = new Map<string, Group[]>();
  const famMax = (f: Family) => (f === "riser" || f === "faller" ? 2 : 1);
  const can = (i: Insight, relax = false) => {
    if (out.length >= n || out.includes(i)) return false;
    if (!relax && cnt[i.group] >= maxG[i.group]) return false;
    if (morning && i.group === 1 && cnt[1] >= 3) return false;
    // the two pinned totals (today, the last week) are different families of facts
    if (!i.pin && (fam.get(i.family) ?? 0) >= famMax(i.family)) return false;
    if (i.subject.kind !== "none") {
      const gs = subj.get(`${i.subject.kind}:${i.subject.id}`) ?? [];
      // one row per subject; 小纪录 may add a second one for a subject shown elsewhere
      if (gs.length && !(i.group === 3 && gs.length === 1 && gs[0] !== 3)) return false;
    }
    return true;
  };
  const add = (i: Insight) => {
    out.push(i);
    cnt[i.group]++;
    if (!i.pin) fam.set(i.family, (fam.get(i.family) ?? 0) + 1);
    if (i.subject.kind !== "none") {
      const k = `${i.subject.kind}:${i.subject.id}`;
      subj.set(k, [...(subj.get(k) ?? []), i.group]);
    }
  };
  const rank = (a: Insight, b: Insight) => (a.tier === b.tier ? b.score - a.score : a.tier === "sig" ? -1 : 1);
  const sorted = [...all].sort(rank);
  for (const i of sorted) if (i.pin && can(i)) add(i);
  for (const g of [1, 2, 3] as Group[]) if (!cnt[g]) {
    const best = sorted.find((i) => i.group === g && can(i));
    if (best) add(best);
  }
  for (const i of sorted) if (i.tier === "sig" && can(i)) add(i);
  for (const i of sorted) if (i.tier === "fb" && can(i)) add(i);
  for (const i of sorted) if (can(i, true)) add(i);
  return out;
}

// ------------------------------------------------------------------ entry
export function buildInsights(c: InsightCtx, limit: number): InsightResult {
  const d = derive(c);
  const { r } = c;
  const basis = d.day ? "和你平时比" : d.range ? `和${d.ref}比` : "和前几周比";
  if (d.recordedAll < 7) return { groups: [], young: d.recordedAll, basis };
  const seen = r.live ? readSeen() : {};
  const y2 = sd(r.today, -2);
  let all: Insight[] = [];
  for (const t of TEMPLATES) {
    let list: Cand[] = [];
    try {
      list = t(c, d);
    } catch (e) {
      console.warn("insight template failed", t.name, e);
      list = [];
    }
    for (const cand of list) {
      const ins = mk(cand);
      const ds = seen[ins.key];
      if (ds && ds.includes(d.y1) && ds.includes(y2)) ins.score *= 0.6;
      all.push(ins);
    }
  }
  // G5 and a late start tell one fact twice (§9.5.3): keep the start
  if (d.day && all.some((i) => i.id === "start_end_shift" && i.key.includes(":start:") && i.key.includes(r.anchor))) all = all.filter((i) => i.id !== "rest_gap");
  const out = select(all, Math.max(1, limit), d.morning);
  const labels: Record<Group, string> = { 1: d.day ? d.noun : d.pnoun, 2: d.cmp.mode === "roll" ? "最近一周" : "应用", 3: "小纪录" };
  const rank = (a: Insight, b: Insight) => (a.pin !== b.pin ? (a.pin ? -1 : 1) : a.tier === b.tier ? b.score - a.score : a.tier === "sig" ? -1 : 1);
  const g1rank = (a: Insight, b: Insight) => G1_ORDER.indexOf(a.id) - G1_ORDER.indexOf(b.id);
  const groups = ([1, 2, 3] as Group[])
    .map((g) => ({ group: g, label: labels[g], rows: out.filter((i) => i.group === g).sort(g === 1 ? g1rank : rank) }))
    .filter((g) => g.rows.length > 0);
  return { groups, young: null, basis };
}
