// Categories page + members page (design 16) — data contract, period wording and the pure rules the cards share.
// Rust: crates/tai-core/src/categories.rs (+ catalog.rs for the period sums), commands in src-tauri/src/insight_app.rs.
// Seconds everywhere; days "yyyy-MM-dd". Category id 0 = 未分类 (ids of deleted categories are mapped to 0 here and
// in tai-core). "Item" = records with the same display name (merge key = lower case without spaces): one row on
// screen, moved together (16 §3.3-1 / §13: display-only merge, the records stay separate in the database).
import { ref } from "vue";
import {
  api,
  type CatalogKind,
  type Category,
  type CategoryBucket,
  type CategoryTimeline,
  type CategoryYear,
  type DayTop,
  type ItemLine,
  type UncHint,
  type WebCategory,
} from "./api";
import { siteName } from "./actions";
import { catalogRange, durShort, loadCatalog, shortName, type CatalogItem, type CatalogRange } from "./catalog";
import { appCats, webCats } from "./charts";
import { state } from "./store";
import { addDays, isLiveRange, parseYmd, rangeOf, spanDays, today, ymd, type Sel } from "./time";

export type { CatalogKind };
export type AnyCategory = Category | WebCategory;

// ------------------------------------------------------------------ thresholds (16 §5 / §6 / §7)

/** A category "was used" on a day with at least this many seconds. */
export const USED_DAY_SECS = 60;
/** 分类大事记 thresholds per kind (§6.1): category events + item arrivals / peak months. */
export const EVENT_MIN: Record<CatalogKind, { cat: number; item: number; peak: number; footStop: number }> = {
  app: { cat: 20 * 3600, item: 20 * 3600, peak: 100 * 3600, footStop: 100 * 3600 },
  site: { cat: 10 * 3600, item: 10 * 3600, peak: 50 * 3600, footStop: 50 * 3600 },
};
/** 近 13 个月 markers (§5): new big items (>= 20 h / 10 h) and the stopped category (>= 150 h, >= 45 days ago). */
export const TREND_MARK_MIN: Record<CatalogKind, number> = { app: 20 * 3600, site: 10 * 3600 };
export const TREND_STOP_MIN = 150 * 3600;
/** 时间花在哪几类: categories below this share join `其余 N 类` (§4). */
export const MEKKO_MIN_SHARE = 0.025;
/** "数据太少" (§4): a non-day period with less than this falls back to the 30-day view. */
export const LOW_DATA_SECS = 3600;
/** Item merge key: lower case, no whitespace ("T3 Code" == "t3code"). Same as tai-core `name_key`. */
export const nameKey = (s: string) => s.replace(/\s+/g, "").toLowerCase();
/** Site display name for merging (16 §12, tai-core `site_display`): alias, else the stored title unless it is junk
 *  (empty, or the host is an IP / localhost), else the domain. */
export function siteDisplay(s: { title: string; domain: string; alias: string }): string {
  return siteName(s);
}
/** The catalogue as the Categories pages name it: sites by `siteDisplay` (alias / stored site title / domain — the
 *  name tai-core merges and the hints use), not the 明细 list's top page title ("哔哩哔哩", not the home page title). */
export function catNamed(items: CatalogItem[]): CatalogItem[] {
  return items.map((it) => {
    if (!it.site) return it;
    const name = siteDisplay(it.site);
    return name === it.name ? it : { ...it, name, sub: it.site.domain && it.site.domain !== name ? it.site.domain : "" };
  });
}
/** `loadCatalog` + `catNamed`. */
export async function loadCatCatalog(kind: CatalogKind, range: CatalogRange): Promise<CatalogItem[]> {
  return catNamed(await loadCatalog(kind, range));
}
/** Items that count in the category totals: with 设置 › 行为 「统计里不算已忽略的应用」 on (default), ignored apps are
 *  left out like tai-core leaves them out of every total (the 明细 list keeps them). Sites are unaffected. */
export function statsItems(items: CatalogItem[]): CatalogItem[] {
  return state.config?.General.HideIgnoredInStats === false ? items : items.filter((i) => i.kind !== "app" || !i.ignored);
}
/** Merge key of a catalogue item: the same display name tai-core merges by (apps: `item.name`; sites: `siteDisplay`). */
export const itemKey = (it: CatalogItem) => nameKey(it.site ? siteDisplay(it.site) : it.name);

// ------------------------------------------------------------------ categories + colours

export interface CatInfo {
  id: number;
  name: string;
  iconFile: string;
  /** display colour (DB colour through lib/charts normalizeColor; palette fallback) */
  color: string;
  cat: AnyCategory | null;
}
/** Bumped on every random-palette roll (09 §2: `tai:palette`), so colours that fall back to the palette re-theme live. */
const paletteTick = ref(0);
if (typeof window !== "undefined") window.addEventListener("tai:palette", () => paletteTick.value++);
const HEX = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;
/** Categories (+ 未分类 id 0, last) with theme-normalised colours (same hue as every chart). Reactive (state + theme +
 *  palette). DB colours win (normalised by lib/charts); a category without a valid colour uses the live palette slot
 *  as a CSS var (`var(--chart-N)`) so a palette roll re-themes it without a reload; 未分类 = `var(--chart-uncategorized)`.
 *  `kind`: "app" | "site" ("web" accepted for the overview's old call). */
export function catInfos(kind: CatalogKind | "web"): CatInfo[] {
  void paletteTick.value;
  const app = kind === "app";
  const list: AnyCategory[] = app ? state.categories : state.webCategories;
  const metas = new Map((app ? appCats() : webCats()).map((m) => [m.id, m.color]));
  const out: CatInfo[] = list.map((c, i) => ({
    id: c.id,
    name: c.name,
    iconFile: c.iconFile,
    color: HEX.test(c.color) ? (metas.get(c.id) ?? `var(--chart-${(i % 8) + 1})`) : `var(--chart-${(i % 8) + 1})`,
    cat: c,
  }));
  out.push({ id: 0, name: "未分类", iconFile: "", color: "var(--chart-uncategorized)", cat: null });
  return out;
}

/** Existing category ids of a kind (anything else counts as 未分类). */
export function knownCats(kind: CatalogKind): Set<number> {
  return new Set((kind === "app" ? state.categories : state.webCategories).map((c) => c.id));
}
/** Mapped category of a raw id: unknown → 0. */
export const catOfId = (id: number, known: Set<number>) => (id && known.has(id) ? id : 0);

/** `AI 类` / `游戏类` / `python 类`: a space only after a Latin name (§6.1). */
export function catNameWord(name: string): string {
  const last = name.codePointAt(name.length - 1) ?? 0;
  return last && last < 0x2e80 ? `${name} 类` : `${name}类`;
}
/** 应用 / 网站 noun of a kind. */
export const itemNoun = (k: CatalogKind) => (k === "app" ? "应用" : "网站");

// ------------------------------------------------------------------ period wording (§9)

export interface CatWords {
  /** 本期词 PW: 今天 / 这天 / 本周 / 那周 / 本月 / 11 月 / 今年 / 2025 年 / 这 28 天. */
  pw: string;
  /** PW in descriptions: a past week reads `12/7 那周`, otherwise = pw. */
  pwLong: string;
  /** 上期词 (legend / facts): 昨天这时 / 前一天 / 上周这时 / 上一周 / 11 月同期 / 10 月 / 去年同期 / 2024 年 / 前 28 天. */
  prev: string;
  /** 上期没用: 昨天没用 / 前一天没用 / 上周没用 / 上一周没用 / 11 月没用 / 10 月没用 / 去年没用 / 2024 年没用 / 之前没用. */
  prevNone: string;
  /** Top-bar tag: `本周 · 12/14–12/20` (narrow: dates only). */
  tag: string;
  tagNarrow: string;
  live: boolean;
}
const md = (d: Date) => `${d.getMonth() + 1}/${d.getDate()}`;

/** §9 words for a selection. Ranges + cuts come from `catalogRange(sel)` (lib/catalog). */
export function catWords(sel: Sel): CatWords {
  const r = rangeOf(sel.period, sel.anchor, sel.end);
  const live = isLiveRange(r);
  const pm = new Date(r.start.getFullYear(), r.start.getMonth() - 1, 1).getMonth() + 1;
  const span = spanDays(r);
  let pw: string, pwLong: string, prev: string, prevNone: string;
  switch (sel.period) {
    case "day":
      pw = pwLong = live ? "今天" : "这天";
      prev = live ? "昨天这时" : "前一天";
      prevNone = live ? "昨天没用" : "前一天没用";
      break;
    case "week":
      pw = live ? "本周" : "那周";
      pwLong = live ? "本周" : `${md(r.start)} 那周`;
      prev = live ? "上周这时" : "上一周";
      prevNone = live ? "上周没用" : "上一周没用";
      break;
    case "month":
      pw = pwLong = live ? "本月" : `${r.start.getMonth() + 1} 月`;
      prev = live ? `${pm} 月同期` : `${pm} 月`;
      prevNone = `${pm} 月没用`;
      break;
    case "year":
      pw = pwLong = live ? "今年" : `${r.start.getFullYear()} 年`;
      prev = live ? "去年同期" : `${r.start.getFullYear() - 1} 年`;
      prevNone = live ? "去年没用" : `${r.start.getFullYear() - 1} 年没用`;
      break;
    case "custom":
      pw = pwLong = `这 ${span} 天`;
      prev = `前 ${span} 天`;
      prevNone = "之前没用";
      break;
  }
  const t = today();
  const yr = r.start.getFullYear() !== t.getFullYear() || r.end.getFullYear() !== t.getFullYear();
  const f = (d: Date) => (yr ? `${d.getFullYear()}/` : "") + md(d);
  const dates = span === 1 ? f(r.start) : `${f(r.start)}–${f(r.end)}`;
  return { pw, pwLong, prev, prevNone, tag: `${pw} · ${dates}`, tagNarrow: dates, live };
}
/** §9 names: 本期词 / 上期词 / 上期没用. */
export const catWord = (sel: Sel) => catWords(sel).pw;
export const catPrevWord = (sel: Sel) => catWords(sel).prev;
export const catPrevNone = (sel: Sel) => catWords(sel).prevNone;

/** 比较词 of a ledger row (§2). `kind`: up = `--up` orange, down = muted, same = `--subtle`, none = nothing. */
export interface CmpWord { text: string; kind: "up" | "down" | "same" | "none"; ratio: string }
export function cmpWord(cur: number, prev: number, sel: Sel): CmpWord {
  if (cur <= 0 && prev <= 0) return { text: "", kind: "none", ratio: "" };
  if (prev <= 0) return { text: catPrevNone(sel), kind: "up", ratio: "" };
  if (cur <= 0) return { text: `少 ${durShort(prev)}`, kind: "down", ratio: "" };
  const d = cur - prev;
  if (Math.abs(d) < 15 * 60 && Math.abs(d) < 0.1 * prev) return { text: "差不多", kind: "same", ratio: "" };
  const ratio = cur >= 2 * prev && prev >= 600 ? `(${(cur / prev).toFixed(1)} 倍)` : "";
  return d > 0 ? { text: `多 ${durShort(d)}`, kind: "up", ratio } : { text: `少 ${durShort(-d)}`, kind: "down", ratio: "" };
}

/** `上次 12/6` / `上次 2025/11` / `没用过` (§2 unused grid). `day` "" = never. */
export function lastText(day: string, now: Date = today()): string {
  if (!day) return "没用过";
  const d = parseYmd(day);
  return d.getFullYear() === now.getFullYear() ? `上次 ${md(d)}` : `上次 ${d.getFullYear()}/${d.getMonth() + 1}`;
}
/** `11/22 起` / `2025/12 起` (§3.2). */
export function sinceText(day: string, now: Date = today()): string {
  if (!day) return "";
  const d = parseYmd(day);
  return d.getFullYear() === now.getFullYear() ? `${md(d)} 起` : `${d.getFullYear()}/${d.getMonth() + 1} 起`;
}
/** 最近用 (§8.3): 今天 / 昨天 / M/D / YYYY/M. */
export function recentText(day: string, now: Date = today()): string {
  if (!day) return "—";
  const d = parseYmd(day);
  const n = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - d.getTime()) / 86400000);
  if (n <= 0) return "今天";
  if (n === 1) return "昨天";
  return d.getFullYear() === now.getFullYear() ? md(d) : `${d.getFullYear()}/${d.getMonth() + 1}`;
}
/** Hours for chart labels: `8.4h` (< 10 h one decimal), `679h`, `45m`, `0`. Same as the mocks' `hf`. */
export function hoursText(sec: number): string {
  const m = sec / 60;
  if (m <= 0) return "0";
  if (m < 59.5) return `${Math.max(1, Math.round(m))}m`;
  const h = m / 60;
  return h < 10 ? `${h.toFixed(1)}h` : `${Math.round(h)}h`;
}

// ------------------------------------------------------------------ page data (catalogue → categories)

/** One row of a category: an item merged by display name from catalogue rows (period sums). */
export interface CatMember {
  key: string;
  /** Biggest record first (all time). */
  ids: number[];
  name: string;
  short: string;
  iconFile: string;
  /** Mapped category of the biggest record. */
  cat: number;
  period: number;
  prev: number;
  total: number;
  firstDay: string;
  lastDay: string;
  lastUsed: string;
  hidden: boolean;
  items: CatalogItem[];
}
/** One ledger row: a category (or 未分类) with its period sums. `members` counts every record filed there (from the
 *  timeline, used or not); `rows` are the merged items with any time ever, biggest in the period first. */
export interface CatRow {
  info: CatInfo;
  id: number;
  period: number;
  prev: number;
  total: number;
  members: number;
  rows: CatMember[];
  used: number;
  /** Last day with any time ("" = never). */
  lastAny: string;
}
export interface CatPage {
  kind: CatalogKind;
  range: CatalogRange;
  items: CatalogItem[];
  /** 未分类 first, then used categories by period seconds, then unused by last use (newest first). */
  rows: CatRow[];
  period: number;
  prev: number;
  /** Seconds of named categories in the period / all. */
  classified: number;
  timeline: CategoryTimeline;
}

/** Merge catalogue items by display name (tai-core `name_key`). Biggest (all time) first inside an item. */
export function mergeItems(items: CatalogItem[], known: Set<number>): CatMember[] {
  const by = new Map<string, CatalogItem[]>();
  for (const it of items) {
    const k = itemKey(it);
    const v = by.get(k);
    if (v) v.push(it);
    else by.set(k, [it]);
  }
  const out: CatMember[] = [];
  for (const [key, v] of by) {
    v.sort((a, b) => b.total - a.total || a.id - b.id);
    const big = v[0];
    out.push({
      key,
      ids: v.map((x) => x.id),
      name: big.name,
      short: shortName(big.name),
      iconFile: big.iconFile,
      cat: catOfId(big.categoryId, known),
      period: v.reduce((s, x) => s + x.period, 0),
      prev: v.reduce((s, x) => s + x.prev, 0),
      total: v.reduce((s, x) => s + x.total, 0),
      firstDay: v.reduce((m, x) => (x.firstDay < m ? x.firstDay : m), big.firstDay),
      lastDay: v.reduce((m, x) => (x.lastDay > m ? x.lastDay : m), big.lastDay),
      lastUsed: v.reduce((m, x) => (x.lastUsed > m ? x.lastUsed : m), big.lastUsed),
      hidden: v.every((x) => x.hidden),
      items: v,
    });
  }
  return out;
}

/** Group a catalogue into ledger rows. Records of one display name filed in different categories stay in each. */
export function groupCatalog(kind: CatalogKind, items: CatalogItem[], timeline: CategoryTimeline): CatRow[] {
  const known = knownCats(kind);
  const infos = new Map(catInfos(kind).map((c) => [c.id, c]));
  const lines = new Map(timeline.cats.map((c) => [c.id, c]));
  const per = new Map<number, CatalogItem[]>();
  for (const it of items) {
    const c = catOfId(it.categoryId, known);
    const v = per.get(c);
    if (v) v.push(it);
    else per.set(c, [it]);
  }
  const rows: CatRow[] = [...infos.values()].map((info) => {
    const its = per.get(info.id) ?? [];
    const merged = mergeItems(its, known).map((m) => ({ ...m, cat: info.id }));
    merged.sort((a, b) => b.period - a.period || b.total - a.total || a.ids[0] - b.ids[0]);
    const line = lines.get(info.id);
    return {
      info,
      id: info.id,
      period: its.reduce((s, x) => s + x.period, 0),
      prev: its.reduce((s, x) => s + x.prev, 0),
      total: its.reduce((s, x) => s + x.total, 0),
      members: line?.members ?? its.length,
      rows: merged,
      used: merged.filter((m) => m.period > 0).length,
      lastAny: line?.lastAny ?? its.reduce((m, x) => (x.lastDay > m ? x.lastDay : m), ""),
    };
  });
  const unc = rows.filter((r) => r.id === 0);
  const used = rows.filter((r) => r.id !== 0 && r.period > 0).sort((a, b) => b.period - a.period || a.id - b.id);
  const idle = rows
    .filter((r) => r.id !== 0 && r.period <= 0)
    .sort((a, b) => (a.lastAny === b.lastAny ? a.id - b.id : a.lastAny < b.lastAny ? 1 : -1));
  return [...unc, ...used, ...idle];
}

/** Everything the main page's ledger / mekko / unc card need for one (kind, period). */
export async function loadCatPage(kind: CatalogKind, sel: Sel): Promise<CatPage> {
  const range = catalogRange(sel);
  const [all, timeline] = await Promise.all([loadCatCatalog(kind, range), api.categoryTimeline(kind, ymd(today()), 3600)]);
  const items = statsItems(all);
  const rows = groupCatalog(kind, items, timeline);
  const period = rows.reduce((s, r) => s + r.period, 0);
  return {
    kind,
    range,
    items,
    rows,
    period,
    prev: rows.reduce((s, r) => s + r.prev, 0),
    classified: rows.filter((r) => r.id !== 0).reduce((s, r) => s + r.period, 0),
    timeline,
  };
}

/** "数据太少" fallback window (§4): the 30 days ending the period's data end. */
export function fallbackRange(range: CatalogRange): CatalogRange {
  const e = parseYmd(range.dataEnd);
  const s = addDays(e, -29);
  return { start: ymd(s), end: ymd(e), prevStart: ymd(addDays(s, -30)), prevEnd: ymd(addDays(s, -1)), prevCutHour: null, live: false, dataEnd: ymd(e) };
}
/** §4 low-data rule: a non-day period under 1 h, or (sites) records stopped before the period. */
export function isLowData(sel: Sel, period: number): boolean {
  return sel.period !== "day" && period < LOW_DATA_SECS;
}
/** §4 warning chip: records stopped >= 2 days before today. `last` = the kind's last recorded day ("" = none). */
export function recordsStopped(last: string, now: Date = today()): boolean {
  if (!last) return false;
  return Math.round((now.getTime() - parseYmd(last).getTime()) / 86400000) >= 2;
}

// ------------------------------------------------------------------ 未分类 · 先归大头 (§3)

/** One row of the backlog: an uncategorised item (merged by display name; installers / local sites excluded). */
export interface UncRow {
  /** `ids[0]` = the row's record (icon / detail page); move them all. */
  ids: number[];
  name: string;
  short: string;
  /** Period seconds (from the catalogue), all-time and 30-day seconds (from the hints). */
  period: number;
  total: number;
  recent: number;
  first: string;
  last: string;
  hint: UncHint;
}
export interface Backlog {
  /** Used in the period, biggest first. */
  used: UncRow[];
  /** Not used in the period but in the last 30 days (淡行), biggest 30-day first. */
  recent: UncRow[];
  /** Every listable uncategorised item (全部 view), biggest all-time first. */
  all: UncRow[];
  /** Records of the 全部 count (§3: all uncategorised members incl. never used, installers and local sites). */
  allCount: number;
  /** 安装 / 更新程序 (apps) / 本机地址 (sites): ids for 一键移到. */
  junk: number[];
  /** Sites: local addresses used in the period (merged into one `本机地址` row when >= 2). */
  localUsed: number[];
}

/** Backlog rows from the hints + the period catalogue (`items` = all catalogue rows of the kind). */
export function buildBacklog(kind: CatalogKind, hints: UncHint[], items: CatalogItem[]): Backlog {
  const period = new Map(items.map((i) => [i.id, i.period]));
  // 忽略 records are hidden here like on the 明细 page (后台程序 stay: their time is still uncategorised time)
  const ignored = new Set(items.filter((i) => i.ignored).map((i) => i.id));
  const groups = new Map<string, UncHint[]>();
  const junk: number[] = [];
  const localUsed: number[] = [];
  for (const h of hints) {
    if (ignored.has(h.id)) continue;
    if (h.installer || h.local) {
      junk.push(h.id);
      if (h.local && (period.get(h.id) ?? 0) > 0) localUsed.push(h.id);
      continue;
    }
    const k = h.group?.length ? `g${h.group[0]}` : `i${h.id}`;
    const v = groups.get(k);
    if (v) v.push(h);
    else groups.set(k, [h]);
  }
  const rows: UncRow[] = [...groups.values()].map((v) => {
    v.sort((a, b) => b.total - a.total || a.id - b.id);
    const big = v[0];
    const hint: UncHint = { ...big, like: v.find((x) => x.like)?.like, same: big.same ?? v.find((x) => x.same)?.same };
    return {
      ids: v.map((x) => x.id),
      name: big.name,
      short: shortName(big.name),
      period: v.reduce((s, x) => s + (period.get(x.id) ?? 0), 0),
      total: v.reduce((s, x) => s + x.total, 0),
      recent: v.reduce((s, x) => s + x.recent, 0),
      first: v.reduce((m, x) => (x.first && (!m || x.first < m) ? x.first : m), ""),
      last: v.reduce((m, x) => (x.last > m ? x.last : m), ""),
      hint,
    };
  });
  const used = rows.filter((r) => r.period > 0).sort((a, b) => b.period - a.period || a.ids[0] - b.ids[0]);
  const recent = rows.filter((r) => r.period <= 0 && r.recent > 0).sort((a, b) => b.recent - a.recent || a.ids[0] - b.ids[0]);
  const all = [...rows].sort((a, b) => b.total - a.total || a.ids[0] - b.ids[0]);
  void kind;
  return { used, recent, all, allCount: hints.length, junk, localUsed };
}

/** Hint word of a backlog row (§3.3), at most one: `2 个版本` > `像 AI 里的 Cursor` > `同目录多在 游戏`.
 *  `nameOf(id)` resolves the AI example; `catName(id)` a category; `narrow` drops `里的 X`. `via` = §8.5 `在 QQ 目录下`. */
export function hintWord(
  kind: CatalogKind,
  r: UncRow,
  catName: (id: number) => string,
  nameOf: (id: number) => string,
  narrow = false,
  via?: string,
): string {
  if (r.ids.length > 1) return `${r.ids.length} 个版本`;
  const h = r.hint;
  if (h.like) return narrow ? `像 ${catName(h.like.catId)}` : `像 ${catName(h.like.catId)} 里的 ${shortName(nameOf(h.like.exampleId))}`;
  if (via) return `在 ${via} 目录下`;
  if (h.same) return `${kind === "app" ? "同目录" : "同域名"}多在 ${catName(h.same.catId)}`;
  return "";
}

/** One step of the staircase (§3.1): `x0..x1` as fractions of the period, `cum` = classified share after it. */
export interface Stair { ids: number[]; secs: number; x0: number; x1: number; cum: number }
/** Staircase: classified share first, then the first `n` rows (or the selection) while each is >= `minPx` wide.
 *  Returns the steps and the share reached. */
export function staircase(period: number, classified: number, rows: { ids: number[]; period: number }[], widthPx: number, n = 3, minPx = 18) {
  const steps: Stair[] = [];
  if (period <= 0) return { steps, base: 0, reach: 0 };
  let x = classified / period;
  for (const r of rows.slice(0, n)) {
    const w = r.period / period;
    if (w * widthPx < minPx) break;
    steps.push({ ids: r.ids, secs: r.period, x0: x, x1: x + w, cum: x + w });
    x += w;
  }
  return { steps, base: classified / period, reach: x };
}

// ------------------------------------------------------------------ 近 13 个月 (§5)

export interface ShareMonth { month: string; total: number; by: Map<number, number> }
/** The 13 months ending at the period's end month (not after today): `[first day, last day]`. */
export function trendWindow(sel: Sel): { start: string; end: string; months: string[] } {
  const r = rangeOf(sel.period, sel.anchor, sel.end);
  const t = today();
  const end = r.end > t ? t : r.end;
  const m0 = new Date(end.getFullYear(), end.getMonth() - 12, 1);
  const months: string[] = [];
  for (let i = 0; i < 13; i++) {
    const d = new Date(m0.getFullYear(), m0.getMonth() + i, 1);
    months.push(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`);
  }
  return { start: ymd(m0), end: ymd(end), months };
}
/** Daily category buckets (category_series "day" / web_category_series) → months, deleted ids → 0. */
export function foldMonths(days: CategoryBucket[], months: string[], known: Set<number>): ShareMonth[] {
  const out = new Map(months.map((m) => [m, { month: m, total: 0, by: new Map<number, number>() }]));
  for (const b of days) {
    const m = out.get(b.time.slice(0, 7));
    if (!m) continue;
    for (const [id, v] of b.values) {
      const k = catOfId(id, known);
      m.by.set(k, (m.by.get(k) ?? 0) + v);
      m.total += v;
    }
  }
  return months.map((m) => out.get(m)!);
}
export async function loadShareMonths(kind: CatalogKind, sel: Sel): Promise<ShareMonth[]> {
  const w = trendWindow(sel);
  const days = kind === "app" ? await api.categorySeries("day", w.start, w.end) : await api.webCategorySeries(w.start, w.end);
  return foldMonths(days, w.months, knownCats(kind));
}
/** Layers (§5): categories with >= 5 % of the 13 months (most first), then `rest` (-1), then 未分类 (0) on top. */
export function shareLayers(months: ShareMonth[]): { keys: number[]; rest: number[] } {
  const tot = new Map<number, number>();
  for (const m of months) for (const [k, v] of m.by) tot.set(k, (tot.get(k) ?? 0) + v);
  const all = [...tot.values()].reduce((s, v) => s + v, 0) || 1;
  const keys = [...tot.entries()].filter(([k, v]) => k !== 0 && v / all >= 0.05).sort((a, b) => b[1] - a[1] || a[0] - b[0]).map((x) => x[0]);
  const rest = [...tot.entries()].filter(([k, v]) => k !== 0 && !keys.includes(k) && v > 0).map((x) => x[0]);
  return { keys, rest };
}
/** Trend markers (§5): new big uncategorised items inside the window (first day > window start + 20 days), most
 *  hours first, `take` of them; and the stopped category (>= 150 h, last day inside the window, >= 45 days ago). */
export function trendMarks(kind: CatalogKind, tl: CategoryTimeline, win: { start: string; end: string }, take: number, now: Date = today()) {
  const s0 = ymd(addDays(parseYmd(win.start), 20));
  const items = tl.items
    .filter((i) => i.allUnc && i.total >= TREND_MARK_MIN[kind] && i.first > s0 && i.first <= win.end)
    .slice(0, take)
    .sort((a, b) => (a.first < b.first ? -1 : 1));
  const stops = tl.cats
    .filter((c) => c.id !== 0 && c.total >= TREND_STOP_MIN && c.last && c.last >= win.start && c.last <= win.end)
    .filter((c) => (now.getTime() - parseYmd(c.last).getTime()) / 86400000 >= 45)
    .sort((a, b) => b.total - a.total);
  return { items, stop: stops[0] ?? null };
}
/** 近半年 sentence (§5 foot) as parts; the page joins `lead` and adds ` · 每月已归类 a%→b%` when it fits. */
export function trendFoot(months: ShareMonth[], keys: number[], catName: (id: number) => string): { lead: string; covered: [number, number] } {
  const n = months.length;
  const h = Math.max(3, Math.floor(n / 2));
  const share = (m: ShareMonth, k: number) => (m.total ? (m.by.get(k) ?? 0) / m.total : 0);
  const avg = (k: number, a: number, b: number) => months.slice(a, b).reduce((s, m) => s + share(m, k), 0) / Math.max(1, b - a);
  const ch = keys.map((k) => ({ k, a: avg(k, 0, h), b: avg(k, n - h, n) }));
  const parts: string[] = [];
  const up = [...ch].sort((x, y) => y.b - y.a - (x.b - x.a))[0];
  const dn = [...ch].sort((x, y) => x.b - x.a - (y.b - y.a))[0];
  if (up && up.b - up.a >= 0.04) {
    const r = up.b / Math.max(1e-6, up.a);
    parts.push(`${catName(up.k)}占比` + (r >= 1.8 && r < 2.5 ? "翻倍" : r >= 2.5 ? `涨到 ${Math.round(r)} 倍` : `从 ${Math.round(up.a * 100)}% 涨到 ${Math.round(up.b * 100)}%`));
  }
  if (dn && dn.a - dn.b >= 0.04)
    parts.push(catName(dn.k) + (dn.b < 0.25 * dn.a ? "几乎没了" : `从 ${Math.round(dn.a * 100)}% 降到 ${Math.round(dn.b * 100)}%`));
  const cov = (m: ShareMonth | undefined) => (m && m.total ? Math.round((1 - (m.by.get(0) ?? 0) / m.total) * 100) : 0);
  return { lead: parts.length ? "近半年" + parts.join("，") : "各类占比一直差不多", covered: [cov(months[0]), cov(months[n - 1])] };
}

// ------------------------------------------------------------------ 分类大事记 (§6)

export type EventKind = "cat_first" | "cat_last" | "item_new" | "item_peak";
export interface CatEvent {
  kind: EventKind;
  /** "yyyy-MM-dd": the day (category events) or the 1st of the month (item events). */
  date: string;
  /** "yyyy-MM" of the solid bar. */
  month: string;
  /** Category of the row (items: the category of their biggest record; 0 = 未分类). */
  cat: number;
  /** Item events: the item (ids[0] = icon / detail page). */
  item: ItemLine | null;
  /** Monthly series of the row's object (from `month0`). */
  series: number[];
  /** All-time seconds (selection weight). */
  weight: number;
  /** Item arrivals: every record uncategorised. */
  unc: boolean;
  /** cat_first: the first member's merge key; cat_last: days since. */
  topKey: string;
  ago: number;
  /** Headline + second line (§6.1 wording). */
  head: string;
  ctx: string;
}
const monthIdx = (month0: string, m: string) => (+m.slice(0, 4) - +month0.slice(0, 4)) * 12 + (+m.slice(5, 7) - +month0.slice(5, 7));
const monthAt = (month0: string, i: number) => {
  const d = new Date(+month0.slice(0, 4), +month0.slice(5, 7) - 1 + i, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
};
const daysDiff = (a: string, b: string) => Math.round((parseYmd(b).getTime() - parseYmd(a).getTime()) / 86400000);

/** Every event candidate of a timeline (§6.1). `nameOf(id)` = display name of a record (for 第一个是 X / 那天是 X). */
export function detectEvents(kind: CatalogKind, tl: CategoryTimeline, catName: (id: number) => string, nameOf: (id: number) => string): CatEvent[] {
  if (!tl.first || !tl.month0) return [];
  const th = EVENT_MIN[kind];
  const known = knownCats(kind);
  const out: CatEvent[] = [];
  const itemOf = new Map<number, ItemLine>();
  for (const it of tl.items) for (const id of it.ids) itemOf.set(id, it);
  const short = (id: number) => shortName(itemOf.get(id)?.name ?? nameOf(id));
  for (const c of tl.cats) {
    if (c.id === 0 || !known.has(c.id) || c.total < th.cat || !c.first) continue;
    const cw = catNameWord(catName(c.id));
    if (daysDiff(tl.first, c.first) > 30) {
      const m = c.first.slice(0, 7);
      out.push({
        kind: "cat_first", date: c.first, month: m, cat: c.id, item: null, series: c.months, weight: c.total, unc: false,
        topKey: nameKey(itemOf.get(c.topFirst)?.name ?? nameOf(c.topFirst)), ago: 0,
        head: `开始有 ${cw}`,
        ctx: `第一个是 ${short(c.topFirst)} · 当月 ${hoursText(c.months[monthIdx(tl.month0, m)] ?? 0)} · 到现在 ${hoursText(c.total)}`,
      });
    }
    const ago = daysDiff(c.last, tl.last);
    if (ago >= 30) {
      out.push({
        kind: "cat_last", date: c.last, month: c.last.slice(0, 7), cat: c.id, item: null, series: c.months, weight: c.total, unc: false,
        topKey: "", ago, head: `${cw}最后一次`, ctx: `之后 ${ago} 天没再用 · 那天是 ${short(c.topLast)}`,
      });
    }
  }
  for (const it of tl.items) {
    const cat = known.has(it.catId) ? it.catId : 0;
    const nm = shortName(it.name);
    const peakI = it.months.reduce((b, v, i) => (v > it.months[b] ? i : b), 0);
    const peakM = monthAt(tl.month0, peakI);
    if (it.total >= th.item && daysDiff(tl.first, it.first) > 30) {
      const fi = it.months.findIndex((v) => v >= 3600);
      const fm = fi >= 0 ? monthAt(tl.month0, fi) : it.first.slice(0, 7);
      const fv = it.months[monthIdx(tl.month0, fm)] ?? 0;
      const where = it.allUnc ? "" : `归在 ${catName(cat)} · `;
      out.push({
        kind: "item_new", date: `${fm}-01`, month: fm, cat, item: it, series: it.months, weight: it.total, unc: it.allUnc, topKey: nameKey(it.name), ago: 0,
        head: `${nm} 来了` + (it.allUnc ? "，没归类" : ""),
        ctx: `${where}当月 ${hoursText(fv)}` + (peakM !== fm ? ` · 最多 ${+peakM.slice(5)} 月 ${hoursText(it.months[peakI])}` : "") + ` · 一共 ${hoursText(it.total)}`,
      });
    }
    if (it.total >= th.peak && daysDiff(it.last, tl.last) >= 30) {
      out.push({
        kind: "item_peak", date: `${peakM}-01`, month: peakM, cat, item: it, series: it.months, weight: it.total, unc: it.allUnc, topKey: nameKey(it.name), ago: 0,
        head: `${nm} 用得最多的一个月`,
        ctx: `${hoursText(it.months[peakI])} · ${cat ? catNameWord(catName(cat)) : "未分类"} · ${+it.last.slice(0, 4)}/${+it.last.slice(5, 7)} 之后就没用了`,
      });
    }
  }
  return out;
}
/** Row count for a body height (§6.2): clamp(3, 9, floor((bodyH − 14) / 38)). */
export const eventRows = (bodyH: number) => Math.max(3, Math.min(9, Math.floor((bodyH - 14) / 38)));
/** Quota selection (§6.2), newest first (same day: cat_first first). */
export function selectEvents(evs: CatEvent[], n: number): CatEvent[] {
  // an item_new whose item is a cat_first's 第一个 within ±1 month (its month = first month with >= 1 h) is dropped
  const starts = evs.filter((e) => e.kind === "cat_first");
  const mi = (m: string) => +m.slice(0, 4) * 12 + +m.slice(5, 7);
  const pool = evs.filter((e) => !(e.kind === "item_new" && starts.some((c) => c.topKey === e.topKey && Math.abs(mi(c.month) - mi(e.month)) <= 1)));
  const byW = (xs: CatEvent[]) => [...xs].sort((a, b) => b.weight - a.weight);
  const quota: [CatEvent[], number][] = [
    [pool.filter((e) => e.kind === "cat_last").sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0)), 4],
    [byW(pool.filter((e) => e.kind === "item_new" && e.unc)), 2],
    [byW(pool.filter((e) => e.kind === "cat_first")), 1],
    [byW(pool.filter((e) => e.kind === "item_peak")), 1],
  ];
  const picked: CatEvent[] = [];
  for (const [xs, q] of quota) picked.push(...xs.slice(0, Math.max(0, Math.min(q, n - picked.length))));
  picked.push(...byW(pool.filter((e) => !picked.includes(e))).slice(0, Math.max(0, n - picked.length)));
  return picked.sort((a, b) => (a.date !== b.date ? (a.date < b.date ? 1 : -1) : (a.kind === "cat_first" ? 0 : 1) - (b.kind === "cat_first" ? 0 : 1)));
}
/** Foot (§6.2): the biggest stopped category (>= 100 h / 50 h) + the uncategorised arrivals from 120 days before its
 *  stop on (2, most hours). `null` stop → `N 类都还在用 · 最早的记录 Y/M/D`. */
export function eventsFoot(kind: CatalogKind, evs: CatEvent[], tl: CategoryTimeline) {
  const stops = evs.filter((e) => e.kind === "cat_last" && e.weight >= EVENT_MIN[kind].footStop);
  if (!stops.length) {
    const stopped = new Set(evs.filter((e) => e.kind === "cat_last").map((e) => e.cat));
    const n = tl.cats.filter((c) => c.id !== 0 && c.total > 0 && !stopped.has(c.id)).length;
    return { stop: null as CatEvent | null, news: [] as CatEvent[], inUse: n, first: tl.first };
  }
  const stop = stops.reduce((a, b) => (b.weight > a.weight ? b : a));
  const from = ymd(addDays(parseYmd(stop.date), -120));
  const news = evs.filter((e) => e.kind === "item_new" && e.unc && e.item && e.item.first >= from).sort((a, b) => b.weight - a.weight).slice(0, 2);
  return { stop, news, inUse: 0, first: tl.first };
}

// ------------------------------------------------------------------ 每天用得最多的是哪类 (§7)

export const HEAT_UNC_KEY = "tai.cat.heat.unc";
export const heatWithUnc = () => localStorage.getItem(HEAT_UNC_KEY) !== "0";
export const setHeatWithUnc = (on: boolean) => localStorage.setItem(HEAT_UNC_KEY, on ? "1" : "0");

/** State of one calendar day: `cat` = coloured cell, `none` = 没有记录 (< 60 s), `pre` = before the first record,
 *  `fut` = after today, `gap` = (sites) after the last record. */
export type DayState = "cat" | "none" | "pre" | "fut" | "gap";
export interface HeatDay { day: string; state: DayState; cat: number; secs: number; total: number }

/** Every day of `year` (§7.1). `withUnc` false → the top named category (a day with only 未分类 stays 0). Deleted
 *  category ids were already mapped to 0 by tai-core. `kind` "site" marks days after the last record as `gap`. */
export function heatDays(y: CategoryYear, withUnc: boolean, kind: CatalogKind, now: Date = today()): HeatDay[] {
  const by = new Map<string, DayTop>(y.days.map((d) => [d.day, d]));
  const t = ymd(now);
  const out: HeatDay[] = [];
  for (let d = new Date(y.year, 0, 1); d.getFullYear() === y.year; d = addDays(d, 1)) {
    const s = ymd(d);
    const x = by.get(s);
    let state: DayState;
    if (s > t) state = "fut";
    else if (!y.first || s < y.first) state = "pre";
    else if (kind === "site" && y.last && s > y.last) state = "gap";
    else state = x && x.total >= USED_DAY_SECS ? "cat" : "none";
    const cat = state === "cat" && x ? (withUnc ? x.top : x.named) : 0;
    const secs = state === "cat" && x ? (withUnc ? x.topSecs : x.namedSecs) : 0;
    out.push({ day: s, state, cat, secs, total: x?.total ?? 0 });
  }
  return out;
}
/** Year tabs (§7): newest `max` years with data. Default year = the period's end year if it has data, else newest. */
export function heatYears(y: CategoryYear, max = 5): number[] {
  return y.years.slice(-max);
}
export function defaultHeatYear(sel: Sel, years: number[]): number {
  const r = rangeOf(sel.period, sel.anchor, sel.end);
  const t = today();
  const yr = (r.end > t ? t : r.end).getFullYear();
  return years.includes(yr) ? yr : (years[years.length - 1] ?? yr);
}
/** Per month (0..11): average seconds per recorded day (`cat` days), null = no record. */
export function monthAverages(days: HeatDay[]): (number | null)[] {
  const sum = Array(12).fill(0);
  const n = Array(12).fill(0);
  for (const d of days) {
    if (d.state !== "cat") continue;
    const m = +d.day.slice(5, 7) - 1;
    sum[m] += d.total;
    n[m]++;
  }
  return sum.map((s, i) => (n[i] ? s / n[i] : null));
}
/** Legend / foot (§7.2): days led per category, most first (ties: lower id). */
export function ledDays(days: HeatDay[]): { cat: number; days: number; secs: number }[] {
  const m = new Map<number, { cat: number; days: number; secs: number }>();
  for (const d of days) {
    if (d.state !== "cat") continue;
    const e = m.get(d.cat) ?? { cat: d.cat, days: 0, secs: 0 };
    e.days++;
    e.secs += d.secs;
    m.set(d.cat, e);
  }
  return [...m.values()].sort((a, b) => b.days - a.days || a.cat - b.cat);
}
/** `5/24 才开始记录` / `12/21 – 12/31 还没到` / `12/14 之后没有网站记录` (§7.2) for a dashed area of `state`. */
export function dashedText(state: "pre" | "fut" | "gap", days: HeatDay[], y: CategoryYear, short = false): string {
  const own = days.filter((d) => d.state === state);
  if (!own.length) return "";
  if (short) return state === "pre" ? "还没开始记录" : state === "fut" ? "还没到" : "没有网站记录";
  const f = (s: string) => `${+s.slice(5, 7)}/${+s.slice(8, 10)}`;
  if (state === "pre") return `${f(y.first)} 才开始记录`;
  if (state === "gap") return `${f(y.last)} 之后没有网站记录`;
  const a = own[0].day;
  const b = own[own.length - 1].day;
  return a === b ? `${f(a)} 还没到` : `${f(a)} – ${f(b)} 还没到`;
}

// ------------------------------------------------------------------ members page (§8)

/** 两年里每月 (§8.4): the 24 months ending with the period's end month → `[start, end]` for lifelines + labels. */
export function memberMonths(sel: Sel): { months: string[]; end: string } {
  const r = rangeOf(sel.period, sel.anchor, sel.end);
  const t = today();
  const end = r.end > t ? t : r.end;
  const months: string[] = [];
  for (let i = 23; i >= 0; i--) {
    const d = new Date(end.getFullYear(), end.getMonth() - i, 1);
    months.push(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`);
  }
  return { months, end: ymd(end) };
}
/** Pick `months` out of a lifeline series that starts at `month0` (missing → 0). */
export function sliceMonths(series: number[], month0: string, months: string[]): number[] {
  return months.map((m) => {
    const i = monthIdx(month0, m);
    return i >= 0 && i < series.length ? series[i] : 0;
  });
}
/** Y tick step of the month stacks (§8.4): 20 / 30 / 50 h by the max (<= 80 / <= 120 / else). */
export const monthStep = (maxSecs: number) => (maxSecs <= 80 * 3600 ? 20 : maxSecs <= 120 * 3600 ? 30 : 50) * 3600;

/** Two hour-profile peaks (§8.2): the highest hour and the highest one >= 4 hours away. */
export function hourPeaks(v: number[]): number[] {
  const order = v.map((x, h) => [x, h] as const).filter(([x]) => x > 0).sort((a, b) => b[0] - a[0] || a[1] - b[1]);
  if (!order.length) return [];
  const p1 = order[0][1];
  const p2 = order.find(([, h]) => Math.min(Math.abs(h - p1), 24 - Math.abs(h - p1)) >= 4);
  return p2 ? [p1, p2[1]] : [p1];
}
/** §8.2 foot parts: start hour (first >= 30 % of the peak from 5 h), peak vs everything, the hour it fades after 18 h. */
export function hourFoot(cat: number[], all: number[]): { start: number | null; peak: number | null; allPeak: number | null; fade: number | null } {
  const max = Math.max(0, ...cat);
  if (max <= 0) return { start: null, peak: null, allPeak: null, fade: null };
  const peak = cat.indexOf(max);
  const allPeak = all.indexOf(Math.max(...all));
  let start: number | null = null;
  for (let h = 5; h < 24; h++) if (cat[h] >= 0.3 * max) { start = h; break; }
  let fade: number | null = null;
  for (let h = 18; h < 24; h++) if (cat.slice(h).every((x) => x < 0.3 * max)) { fade = h; break; }
  return { start, peak, allPeak, fade };
}

// ------------------------------------------------------------------ moves + undo (§8.6)

/** `[(id, original category)]` of a move; undo = one batch call per original category. */
export type MoveRecord = [number, number][];
/** Move `ids` to `to` and return the undo record (the ids' categories before the move, from the catalogue rows /
 *  hints the page holds; `before(id)` must return the raw category id). */
export async function moveTo(kind: CatalogKind, ids: number[], to: number, before: (id: number) => number): Promise<MoveRecord> {
  const rec: MoveRecord = ids.map((id) => [id, before(id)]);
  await api.setCategory(kind, ids, to);
  return rec;
}
export async function undoMove(kind: CatalogKind, rec: MoveRecord): Promise<void> {
  const by = new Map<number, number[]>();
  for (const [id, c] of rec) {
    const v = by.get(c);
    if (v) v.push(id);
    else by.set(c, [id]);
  }
  for (const [c, ids] of by) await api.setCategory(kind, ids, c);
}
