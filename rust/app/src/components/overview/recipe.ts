// What a card of the user's own shows (discussion 450): which data, by what, split by what, of which days, drawn how.
// The records are loaded as rows (day, hour, item, category, seconds) and every chart is folded from them.
import { ref } from "vue";
import { t as tx, tn } from "../../i18n";
import { dateRange, dateText, hourNum, hourRange, weekdays } from "../../i18n/fmt";
import { api, type App, type AppTime } from "../../lib/api";
import { insights } from "../../lib/insights";
import { displayName, siteName } from "../../lib/actions";
import { catInfos, catOfId, knownCats } from "../../lib/categories";
import { chartVar } from "../../lib/charts";
import { iconColor, itemColor } from "../../lib/iconColor";
import { parseYmd } from "../../lib/time";
import { usageNow } from "../../lib/dayStart";
import { daysBetween, sd, weekStartOf, type CRange } from "./data";
import { checkStatsKey, registerCacheClear } from "./load";

/** Time in apps, time on websites, and how many apps / websites / pages. */
export type Measure = "app" | "web" | "apps" | "sites" | "pages";
export type Dim = "none" | "hour" | "weekday" | "day" | "week" | "month" | "item" | "cat";
export type Form =
  | "number" | "rank" | "bars" | "group" | "combo" | "share" | "line" | "area" | "cumul" | "stream" | "ridge" | "multi" | "bump"
  | "donut" | "radial" | "waffle" | "tree" | "bubble" | "sunburst" | "sankey" | "pareto" | "change" | "dumbbell" | "scatter" | "box" | "hist"
  | "radar" | "clock" | "heat" | "dots" | "gantt" | "year" | "table";
export interface Datum {
  m: Measure;
  /** Only these categories, by name ("" = 未分类): Tai keeps the names up to date (tai-core overview.rs). */
  cats?: string[];
  /** Only these apps (process names) or websites (domains). */
  items?: string[];
}
export interface Recipe {
  data: Datum[];
  by: Dim;
  split: Dim;
  /** "page" = the period of the page, else the last n days */
  range: "page" | number;
  form: Form;
  /** Per day instead of the sum. */
  avg?: boolean;
  /** With the same span before. */
  prev?: boolean;
  /** Entries shown; the rest is one entry. */
  top?: number;
  title?: string;
}

export const MEASURES: Measure[] = ["app", "web", "apps", "sites", "pages"];
export const DIMS: Dim[] = ["none", "hour", "day", "week", "month", "weekday", "item", "cat"];
export const RANGES: Recipe["range"][] = ["page", 7, 30, 90, 365];
const TIME: Dim[] = ["hour", "day", "week", "month", "weekday"];
export const isTime = (d: Dim) => TIME.includes(d);
export const isWeb = (m: Measure) => m === "web" || m === "sites" || m === "pages";
export const isCount = (m: Measure) => m !== "app" && m !== "web";

/** A recipe from the settings file; null = not one this version can draw. */
export function readRecipe(v: unknown): Recipe | null {
  const r = v as Partial<Record<keyof Recipe, unknown>> | null;
  if (!r || !Array.isArray(r.data) || !r.data.length || r.data.length > 4) return null;
  const texts = (l: unknown) => (Array.isArray(l) && l.length && l.every((x) => typeof x === "string") ? (l as string[]) : undefined);
  const data = r.data.map((d): Datum => ({ m: d?.m, cats: texts(d?.cats), items: texts(d?.items) }));
  if (!data.every((d) => MEASURES.includes(d.m))) return null;
  const days = typeof r.range === "number" && r.range >= 1 && r.range <= 3660 ? Math.round(r.range) : null;
  const n: Recipe = {
    data,
    by: DIMS.includes(r.by as Dim) ? (r.by as Dim) : "item",
    split: DIMS.includes(r.split as Dim) ? (r.split as Dim) : "none",
    range: days ?? "page",
    form: r.form as Form,
    avg: r.avg === true || undefined,
    prev: r.prev === true || undefined,
    top: typeof r.top === "number" && r.top >= 1 && r.top <= 1000 ? Math.round(r.top) : undefined,
    title: typeof r.title === "string" && r.title ? r.title.slice(0, 40) : undefined,
  };
  const m = { ...mend({ ...n, range: 365 }, 365), range: n.range };
  const fit = (days ? [days] : [1, 7, 30, 365]).map((x) => formsFor(m, x));
  if (fit.some((l) => l.includes(n.form))) m.form = n.form;
  return JSON.parse(JSON.stringify(m));
}

export const measureName = (m: Measure) => tx(`bd.m.${m}`);
export function dimName(d: Dim, m: Measure): string {
  return d === "item" ? tx(isWeb(m) ? "common.site" : "common.app") : tx(`bd.by.${d}`);
}
export const rangeName = (r: Recipe["range"]) => (r === "page" ? tx("bd.range.page") : r === 365 ? tx("bd.range.year") : tn("bd.range.days", r));
export const formName = (f: Form) => tx(`bd.form.${f}`);
/** 应用时长 · 每天 · 按分类. */
export function autoTitle(r: Recipe): string {
  const what = r.data.map(datumName).join(tx("common.listSep"));
  const by = [r.by, r.data.length > 1 ? "none" : r.split].filter((d) => d !== "none");
  return [what, ...by.map((d) => (d === "item" ? tx("bd.t.item", { x: dimName(d, r.data[0].m) }) : tx(`bd.t.${d as Exclude<Dim, "item" | "none">}`)))].join(" · ");
}
/** The number of apps by app says nothing. */
export const dimsFor = (m: Measure): Dim[] => DIMS.filter((d) => d !== "item" || (m !== "apps" && m !== "sites"));

/** Categories with what is in them: the only two parts of which one holds the other. */
export const isNest = (r: Recipe) => r.data.length === 1 && [r.by, r.split].sort().join() === "cat,item";
/** With two parts: the one that goes across. The hours, else what is a time, else `by`. */
export const across = (r: Recipe): Dim => ([r.by, r.split].includes("hour") ? "hour" : isTime(r.by) || !isTime(r.split) ? r.by : r.split);
/** Can it be shown with the same span before? (`change` and `dumbbell` always are.) */
export const canPrev = (r: Recipe) => r.form === "number" || (r.split === "none" && (r.form === "radar" || (["hour", "weekday", "day", "week"].includes(r.by) && ["bars", "line", "area", "cumul", "table"].includes(r.form))));
/** Numbers of different things have no average per day here. */
export const isAvg = (r: Recipe) => !!r.avg && !r.data.some((d) => isCount(d.m));
/** They say something about many days. */
const MANY: Form[] = ["box", "hist", "bump"];
/** The forms that can show a recipe, the most suitable first. `days` = how many it is about. */
export function formsFor(r: Recipe, days = 30): Form[] {
  const count = r.data.some((d) => isCount(d.m));
  // numbers of different things cannot be added up: nothing that shows parts of a whole
  const sums = (...f: Form[]): Form[] => (count ? [] : f);
  const list = (): Form[] => {
    if (r.by === "none") return ["number"];
    if (r.data.length > 1) return ["bars", ...(count && !r.data.every((d) => isCount(d.m)) ? [] : (["line"] as Form[])), "combo", ...(r.data.length === 2 ? (["scatter"] as Form[]) : []), ...sums("cumul"), "table"];
    if (r.split === "none") {
      if (r.by === "day") return ["bars", "line", "area", "year", ...sums("cumul"), "change", "hist", "table"];
      if (r.by === "hour") return ["bars", ...sums("clock"), "line", "area", ...sums("cumul"), "change", "box", "table"];
      if (r.by === "weekday") return ["bars", "radar", "line", "change", "box", "table"];
      if (isTime(r.by)) return ["bars", "line", "area", ...sums("cumul"), ...(r.by === "week" ? (["change"] as Form[]) : []), "box", "table"];
      return ["rank", ...sums("donut", "tree", "bubble"), "bars", "change", "dumbbell", ...(r.by === "cat" ? (["radar"] as Form[]) : []), ...sums("pareto", "waffle", "radial"), ...(r.by === "item" && !count && days >= 7 ? (["scatter"] as Form[]) : []), "box", "table"];
    }
    if (isNest(r)) return [...sums("sunburst", "tree", "sankey", "bars", "share"), "heat", "table"];
    const [x, y] = [across(r), across(r) === r.by ? r.split : r.by];
    if (isTime(y)) return ["heat", "dots", "ridge", "multi", ...(isTime(r.by) ? (["line"] as Form[]) : []), "table"];
    const exact = r.data[0].m === "app" && (x === "day" || (x === "hour" && days === 1));
    return [
      ...(isTime(r.by) ? sums("bars", "area", "share") : []),
      // so many days side by side are only noise
      ...(x === "day" && days > 60 ? [] : sums("stream")),
      ...(isTime(r.by) ? (["line", "group"] as Form[]) : []),
      "multi", "ridge",
      ...(x === "hour" || x === "weekday" ? [] : sums("bump")),
      ...(exact ? (["gantt"] as Form[]) : []),
      ...(isTime(r.by) && x === "hour" ? sums("clock") : []),
      ...(isTime(r.by) && x === "weekday" ? (["radar"] as Form[]) : []),
      "heat", "dots",
      ...(isTime(r.by) ? [] : sums("bars", "share")),
      "table",
    ];
  };
  return list().filter((f) => days >= 7 || !MANY.includes(f));
}
/** The page can have other days than when the form was chosen: what is drawn then. */
export function fitting(r: Recipe, pageDays: number): Recipe {
  const forms = formsFor(r, r.range === "page" ? pageDays : r.range);
  return forms.includes(r.form) ? r : { ...r, form: forms[0] };
}
/** Changes of one part that make another part impossible or empty change that one too. `pageDays` = days of the page. */
export function mend(r: Recipe, pageDays: number): Recipe {
  const n: Recipe = { ...r };
  if (n.data.length > 1 && !isTime(n.by)) n.by = "day";
  if (!dimsFor(n.data[0].m).includes(n.by)) n.by = "cat";
  if (!dimsFor(n.data[0].m).includes(n.split)) n.split = "none";
  if (n.data.length > 1 || n.by === "none" || n.split === n.by) n.split = "none";
  const need = Math.max(...[n.by, n.split].map((d) => ({ day: 7, weekday: 7, week: 28, month: 92 })[d as string] ?? 1));
  const has = n.range === "page" ? pageDays : n.range;
  if (has < need) n.range = need <= 7 ? 30 : need <= 28 ? 90 : 365;
  const fit = formsFor(n, n.range === "page" ? pageDays : n.range);
  if (!fit.includes(n.form)) n.form = fit[0];
  return n;
}

// ------------------------------------------------------------------ records
interface Row { d: string; h: number; id: number; cat: number; s: number; page?: string }
/** `key`: how a recipe names it. */
interface Named { key: string; name: string; icon: string; cat: number }
const cache = new Map<string, Promise<Row[]>>();
/** The exact times of a day. */
const dayTimes = new Map<string, Promise<AppTime[]>>();
/** Bumped when the records of a card have to be read again. */
export const recordsGen = ref(0);
const items = { app: new Map<number, Named>(), site: new Map<number, Named>() };
/** 1.x data can have a name in other letters. */
export const keyOf = (name: string) => name.trim().toLowerCase();
const itemKeys = { app: new Map<string, Named>(), site: new Map<string, Named>() };
function know(kind: "app" | "site", id: number, x: Named) {
  items[kind].set(id, x);
  itemKeys[kind].set(keyOf(x.key), x);
}
let apps: Promise<unknown> | null = null;
registerCacheClear(() => {
  cache.clear();
  dayTimes.clear();
  apps = null;
});
/** The records of `day`, or all of them, are read again. */
export function forget(day = "") {
  for (const m of [cache, dayTimes]) for (const k of [...m.keys()]) if (k.endsWith(day)) m.delete(k);
  apps = null;
  recordsGen.value++;
}
let last = { at: 0, day: "" };
/** `day` is today: it goes on, and once a minute is enough for these charts. */
export function goOn(day: string) {
  if (last.day === day && Date.now() - last.at < 60000) return;
  // the day before was read before it was over
  forget(last.day === day ? day : "");
  last = { at: Date.now(), day };
}
const loadApps = () =>
  (apps ??= api.allApps().then((l: App[]) => l.forEach((a) => know("app", a.id, { key: a.name, name: displayName(a), icon: a.iconFile ?? "", cat: a.categoryId }))));

const at = (time: string) => ({ d: time.slice(0, 10), h: Number(time.slice(11, 13)) });
type Source = "total" | "cats" | "totalHours" | "catHours" | "apps" | "web";
/** The hours come one day at a time. */
const eachDay = async <T>(s: string, e: string, get: (day: string) => Promise<T[]>): Promise<T[]> => (await Promise.all(daysBetween(s, e).map(get))).flat();
async function read(src: Source, s: string, e: string): Promise<Row[]> {
  if (src === "total" || src === "totalHours") {
    const l = src === "total" ? await api.appSeries("day", s, e) : await eachDay(s, e, (day) => api.appSeries("hour", day, day));
    return l.filter((b) => b.seconds > 0).map((b) => ({ ...at(b.time), id: 0, cat: 0, s: b.seconds }));
  }
  if (src === "cats" || src === "catHours") {
    const l = src === "cats" ? await api.categorySeries("day", s, e) : await eachDay(s, e, (day) => api.categorySeries("hour", day, day));
    return l.flatMap((b) => b.values.filter((v) => v[1] > 0).map(([cat, sec]) => ({ ...at(b.time), id: 0, cat, s: sec })));
  }
  if (src === "apps") {
    const [rows] = await Promise.all([api.appCatCells(s, e), loadApps()]);
    return rows.map((c) => ({ ...at(c.hour), id: c.id, cat: c.cat, s: c.seconds }));
  }
  const out: Row[] = [];
  for (let off = 0; ; ) {
    const p = await insights.webHistory(s, e, 5000, off);
    for (const v of p.rows) {
      know("site", v.siteId, { key: v.domain, name: siteName({ alias: v.siteAlias, title: v.siteTitle, domain: v.domain }), icon: v.iconFile, cat: v.categoryId });
      out.push({ ...at(v.logTime), id: v.siteId, cat: v.categoryId, s: v.seconds, page: v.url });
    }
    off += p.rows.length;
    if (!p.rows.length || off >= p.total) return out;
  }
}
function kept(src: Source, s: string, e: string): Promise<Row[]> {
  checkStatsKey();
  const key = `${src} ${s} ${e}`;
  let p = cache.get(key);
  if (!p) {
    for (const k of cache.keys()) if (cache.size >= 60) cache.delete(k);
    const own = (p = read(src, s, e));
    cache.set(key, own);
    own.catch(() => cache.get(key) === own && cache.delete(key));
  }
  return p;
}
function timesOf(day: string): Promise<AppTime[]> {
  checkStatsKey();
  let p = dayTimes.get(day);
  if (!p) {
    if (dayTimes.size >= 100) dayTimes.clear();
    const own = (p = api.appTimes(day));
    dayTimes.set(day, own);
    own.catch(() => dayTimes.get(day) === own && dayTimes.delete(day));
  }
  return p;
}
/** The last day apart: when it is today, only that one is read again. */
const rowsFor = async (src: Source, s: string, e: string): Promise<Row[]> => (s === e ? kept(src, s, e) : (await Promise.all([kept(src, s, sd(e, -1)), kept(src, e, e)])).flat());

// ------------------------------------------------------------------ folding
export interface Entry { id: string; name: string; /** In tooltips. */ long: string; color: string; icon?: string; kind?: "app" | "site"; link?: string }
export interface Series extends Entry { count: boolean; values: number[]; dashed?: boolean }
/** Uses with their exact times: a row for every day, or for every app / category of one day. */
export interface TimeRow { entry: Entry; day: string; uses: AppTime[] }
export interface Result {
  keys: Entry[]; series: Series[]; total: number; before: number; count: boolean; days: string[]; trend: number[];
  /** What is in each category (sunburst, tree, sankey), most first. */
  nest?: { cat: Entry; value: number; items: { entry: Entry; value: number }[] }[];
  /** The value of every day (box: for each key, hist: only one list). */
  samples?: number[][];
  /** On how many days, by key (scatter). */
  used?: number[];
  /** Ranks by period (bump). */
  lanes?: { entry: Entry; ranks: (number | null)[]; values: number[] }[];
  /** The last period is not over yet (bump). */
  open?: boolean;
  times?: TimeRow[];
  who?: Map<number, Entry>;
}

const REST = "rest";
export function spanOf(r: Recipe, page: CRange): { s: string; e: string } {
  return r.range === "page" ? { s: page.start, e: page.refDay } : { s: sd(page.refDay, 1 - r.range), e: page.refDay };
}
function slot(d: Dim, r: Row): string {
  switch (d) {
    case "hour": return String(r.h);
    case "weekday": return String((parseYmd(r.d).getDay() + 6) % 7);
    case "day": return r.d;
    case "week": return weekStartOf(r.d);
    case "month": return r.d.slice(0, 7);
    case "item": return String(r.id);
    case "cat": return String(r.cat);
    default: return "";
  }
}
function timeKeys(d: Dim, days: string[]): string[] {
  if (d === "hour") return Array.from({ length: 24 }, (_, i) => String(i));
  if (d === "weekday") return Array.from({ length: 7 }, (_, i) => String(i));
  return [...new Set(days.map((day) => slot(d, { d: day, h: 0, id: 0, cat: 0, s: 0 })))];
}
function entry(d: Dim, id: string, web: boolean, rank: number, days: string[]): Entry {
  if (id === REST) return { id, name: tx("common.other"), long: tx("common.other"), color: "var(--chart-other)" };
  if (d === "cat") {
    const c = catInfos(web ? "web" : "app").find((x) => x.id === Number(id));
    const name = c?.name ?? tx("cat.uncategorized");
    return { id, name, long: name, color: c?.color ?? "var(--chart-uncategorized)" };
  }
  if (d === "item") {
    const it = (web ? items.site : items.app).get(Number(id));
    const name = it?.name ?? "?";
    const cat = catInfos(web ? "web" : "app").find((x) => x.id === it?.cat);
    return { id, name, long: name, color: itemColor(it?.icon, cat?.id ? cat.color : "", rank), icon: it?.icon ?? "", kind: web ? "site" : "app", link: `/${web ? "site" : "app"}/${id}` };
  }
  const color = chartVar(rank);
  if (d === "hour") return { id, name: String(hourNum(Number(id))), long: hourRange(Number(id)), color };
  if (d === "weekday") return { id, name: weekdays("narrow")[Number(id)], long: weekdays("short")[Number(id)], color };
  if (d === "month") return { id, name: dateText("date.m", `${id}-01`), long: dateText("date.ym", `${id}-01`), color };
  if (d === "week") {
    const to = sd(id, 6) > days[days.length - 1] ? days[days.length - 1] : sd(id, 6);
    return { id, name: dateText("date.mdNum", id), long: dateRange(id < days[0] ? days[0] : id, to, "long"), color };
  }
  return { id, name: dateText(days.length <= 7 ? "date.axisDay" : "date.mdNum", id), long: dateText("date.mdw", id), color };
}
/** How many entries a form can show before the rest becomes one entry. */
const ROOM: Partial<Record<Form, number>> = { donut: 6, bars: 10, group: 10, share: 10, tree: 24, bubble: 24, pareto: 14, waffle: 6, radial: 5, radar: 8, heat: 10, dots: 10, rank: 40, scatter: 40, box: 10, ridge: 9, multi: 12, stream: 8, table: 60 };
/** The same for the second part. */
const PARTS: Partial<Record<Form, number>> = { heat: 12, dots: 12, table: 12, multi: 12, ridge: 9, stream: 8, radar: 3, group: 4 };
/** These show only the largest ones, without a rest. */
const ONLY_TOP: Form[] = ["rank", "box", "scatter", "radar", "ridge", "multi"];
const COLORS: Record<Measure, string> = { app: "var(--primary)", web: "var(--web)", apps: "var(--chart-3)", sites: "var(--chart-4)", pages: "var(--chart-5)" };

export async function cook(r: Recipe, page: CRange): Promise<Result> {
  const { s, e } = spanOf(r, page);
  const days = daysBetween(s, e);
  const n = days.length;
  const split = r.data.length > 1 ? "none" : r.split;
  const one = async (d: Datum, s: string, e: string, cut = false) => {
    const web = isWeb(d.m);
    const byItem = r.by === "item" || split === "item" || !!d.items?.length || d.m === "apps";
    const byCat = r.by === "cat" || split === "cat" || !!d.cats?.length;
    const known = knownCats(web ? "site" : "app");
    const hours = cut || r.by === "hour" || split === "hour" || (r.form === "number" && s === e);
    let rows = await rowsFor(web ? "web" : byItem || r.form === "gantt" ? "apps" : byCat ? (hours ? "catHours" : "cats") : hours ? "totalHours" : "total", s, e);
    if (d.cats?.length || d.items?.length) {
      const cats = new Set(catInfos(web ? "web" : "app").filter((c) => d.cats?.includes(catKey(c))).map((c) => c.id));
      const own = new Set(d.items?.map(keyOf));
      const of = web ? items.site : items.app;
      const ids = new Set(own.size ? [...of].filter(([, x]) => own.has(keyOf(x.key))).map(([id]) => id) : []);
      rows = rows.filter((x) => ids.has(x.id) || cats.has(catOfId(x.cat, known)));
    }
    if (cut) {
      const now = usageNow();
      const h = now.getHours();
      const part = now.getMinutes() / 60;
      // the records know only the hour: of the present one a part of the time, and things that are counted from its half on
      rows = rows.filter((x) => x.h < h || (x.h === h && (!isCount(d.m) || part >= 0.5))).map((x) => (x.h === h ? { ...x, s: x.s * part } : x));
    }
    return rows.map((x) => ({ ...x, cat: catOfId(x.cat, known) }));
  };
  /** How many days the time before lies back: that of the page, and whole weeks when weeks or their days are compared. */
  const back = r.by === "week" || r.by === "weekday" ? Math.ceil(n / 7) * 7 : r.range === "page" ? daysBetween(page.prevStart, s).length - 1 : n;
  /** Today is not over: the day before only up to this time, like on the cards of the default overview. Beside each other the hours show it themselves. */
  const before = (d: Datum) => one(d, sd(s, -back), sd(e, -back), n === 1 && e === page.today && (r.by !== "hour" || r.form === "change"));
  /** Seconds, or the number of different apps / websites / pages, of each cell. */
  const fold = (rows: Row[], m: Measure, cell: (x: Row) => string) => {
    const out = new Map<string, number>();
    if (isCount(m)) {
      const seen = new Map<string, Set<string>>();
      for (const x of rows) {
        const k = cell(x);
        let q = seen.get(k);
        if (!q) seen.set(k, (q = new Set()));
        q.add(m === "pages" ? x.page! : String(x.id));
      }
      for (const [k, q] of seen) out.set(k, q.size);
    } else if (isWeb(m)) {
      // pages of the same hour can overlap: an hour has at most one hour, of one website and of all together
      const hours = new Map<string, number>();
      for (const x of rows) {
        const k = `${cell(x)}\n${x.d} ${x.h}`;
        hours.set(k, Math.min(3600, (hours.get(k) ?? 0) + x.s));
      }
      for (const [k, v] of hours) out.set(k.split("\n")[0], (out.get(k.split("\n")[0]) ?? 0) + v);
    } else for (const x of rows) out.set(cell(x), (out.get(cell(x)) ?? 0) + x.s);
    return out;
  };

  const lists = await Promise.all(r.data.map((d) => one(d, s, e)));
  const first = r.data[0];
  const web = isWeb(first.m);
  const count = isCount(first.m);
  const usedIn = (rows: Row[]) => new Set(rows.map((x) => x.d));
  const used = usedIn(lists.flat());
  /** How many of the used days a cell is the sum of. */
  const daysIn = (used: Set<string>, ...parts: Dim[]) => {
    const of = parts.map((d) => ["day", "week", "month", "weekday"].includes(d));
    const m = new Map<string, number>();
    for (const day of used) {
      const k = parts.map((d, i) => (of[i] ? slot(d, { d: day, h: 0, id: 0, cat: 0, s: 0 }) : "")).join("|");
      m.set(k, (m.get(k) ?? 0) + 1);
    }
    return (...ids: string[]) => m.get(ids.map((id, i) => (of[i] ? id : "")).join("|")) ?? 1;
  };
  const wants = isAvg(r);

  const ranked = (d: Dim, max: number): { ids: string[]; into: (id: string) => string } => {
    if (isTime(d)) {
      const ids = timeKeys(d, days);
      return { ids, into: (id) => id };
    }
    const tot = [...fold(lists[0], first.m, (x) => slot(d, x))].sort((a, b) => b[1] - a[1] || Number(a[0]) - Number(b[0]));
    const ids = tot.slice(0, tot.length > max + 1 ? max : tot.length).map((x) => x[0]);
    const keep = new Set(ids);
    // numbers of different things cannot be added up
    return tot.length > ids.length && !count && !ONLY_TOP.includes(r.form) ? { ids: [...ids, REST], into: (id) => (keep.has(id) ? id : REST) } : { ids, into: (id) => id };
  };
  const top = (r.form !== "donut" && r.top) || ROOM[r.form] || 12;
  const compares = r.form === "change" || r.form === "dumbbell";
  const main = r.by === "none" ? { ids: [""], into: () => "" } : ranked(r.by, top);
  if (compares && !isTime(r.by)) {
    // also what was used only before
    const [now, was] = [lists[0], await before(first)].map((l) => {
      const div = wants ? Math.max(1, usedIn(l).size) : 1;
      return new Map([...fold(l, first.m, (x) => slot(r.by, x))].map(([id, v]) => [id, v / div]));
    });
    const size = (id: string) => (r.form === "change" ? Math.abs((now.get(id) ?? 0) - (was.get(id) ?? 0)) : Math.max(now.get(id) ?? 0, was.get(id) ?? 0));
    main.ids = [...new Set([...now.keys(), ...was.keys()])].filter((id) => size(id) > 0).sort((a, b) => size(b) - size(a) || Number(a) - Number(b)).slice(0, r.top || 30);
    main.into = (id) => id;
  }
  const icons = [...(r.by === "item" ? main.ids : [])];
  const keys = () => main.ids.map((id, i) => (r.by === "none" ? { id, name: "", long: "", color: COLORS[first.m] } : entry(r.by, id, web, i, days)));

  let series: () => Series[];
  if (split === "none") {
    /** All data by the same days: a part is never more than the whole. */
    const values = (all: Row[][]) => {
      const div = daysIn(usedIn(all.flat()), r.by);
      return all.map((rows, i) => {
        const f = fold(rows, r.data[i].m, (x) => main.into(slot(r.by, x)));
        return main.ids.map((k) => (f.get(k) ?? 0) / (wants ? div(k) : 1));
      });
    };
    const shift = r.by === "day" || r.by === "week" ? back : 0;
    const now = values(lists);
    const old = compares || (r.prev && r.form !== "number" && canPrev(r)) ? values((await Promise.all(r.data.map(before))).map((l) => (shift ? l.map((x) => ({ ...x, d: sd(x.d, shift) })) : l))) : null;
    series = () =>
      r.data.flatMap((d, i) => {
        const was = old?.[i];
        const same = r.data.filter((x) => x.m === d.m).length > 1;
        const name = r.data.length > 1 ? datumName(d) : measureName(d.m);
        const own: Series = { id: `${d.m}${i}`, name, long: name, color: same && i ? chartVar(i + 1) : COLORS[d.m], count: isCount(d.m), values: now[i] };
        const past = r.data.length > 1 ? `${name} · ${tx("bd.before")}` : tx("bd.before");
        return was ? [own, { ...own, id: own.id + "p", name: past, long: past, color: r.data.length > 1 ? own.color : "var(--muted-foreground)", dashed: true, values: was }] : [own];
      });
  } else {
    const parts = ranked(split, isTime(split) ? 99 : (PARTS[r.form] ?? 6));
    if (split === "item") icons.push(...parts.ids);
    const f = fold(lists[0], first.m, (x) => `${main.into(slot(r.by, x))}|${parts.into(slot(split, x))}`);
    const div = daysIn(used, r.by, split);
    const rows = parts.ids.map((p) => main.ids.map((k) => (f.get(`${k}|${p}`) ?? 0) / (wants ? div(k, p) : 1)));
    series = () => parts.ids.map((p, i) => ({ ...entry(split, p, web, i, days), count, values: rows[i] }));
  }

  // ---------------------------------------------------------------- what only some forms need
  const more: Partial<Result> = {};
  /** Filled in once the colours of the icons are known. */
  let late = () => {};
  const cells = (rows: Row[], a: (x: Row) => string, b: (x: Row) => string) => {
    const out = new Map<string, Map<string, number>>();
    for (const [k, v] of fold(rows, first.m, (x) => `${a(x)}|${b(x)}`)) {
      const [p, q] = k.split("|");
      let m = out.get(p);
      if (!m) out.set(p, (m = new Map()));
      m.set(q, v);
    }
    return out;
  };
  if (isNest(r) && ["sunburst", "tree", "sankey"].includes(r.form)) {
    const all = [...cells(lists[0], (x) => String(x.cat), (x) => String(x.id))].map(([cat, m]) => {
      const l = [...m].sort((a, b) => b[1] - a[1] || Number(a[0]) - Number(b[0]));
      return { cat, l, value: l.reduce((a, x) => a + x[1], 0) };
    }).filter((c) => c.value > 0).sort((a, b) => b.value - a.value);
    const sum = all.reduce((a, c) => a + c.value, 0);
    const kept = all.map((c) => {
      const big = r.form === "tree" ? c.l : c.l.filter((x, i) => i < 8 && (i === 0 || x[1] >= sum * 0.012));
      const rest = c.value - big.reduce((a, x) => a + x[1], 0);
      return { ...c, big: rest > 0 ? [...big, [REST, rest] as [string, number]] : big };
    });
    icons.push(...kept.flatMap((c) => c.big.slice(0, 12).map((x) => x[0])));
    const div = wants ? Math.max(1, used.size) : 1;
    late = () => {
      more.nest = kept.map((c, i) => {
        const cat = entry("cat", c.cat, web, i, days);
        return { cat, value: c.value / div, items: c.big.map(([id, v], k) => ({ entry: id === REST ? { ...entry("item", id, web, k, days), id: `${REST}${c.cat}` } : entry("item", id, web, k, days), value: v / div })) };
      });
    };
  }
  if (r.form === "box" || r.form === "scatter") {
    const by = cells(lists[0], (x) => slot(r.by, x), (x) => x.d);
    const all = [...used];
    // a time that was not used counts as 0, an app only on the days it was used
    const of = (id: string) => (r.by === "hour" ? all : isTime(r.by) ? all.filter((d) => slot(r.by, { d, h: 0, id: 0, cat: 0, s: 0 }) === id) : [...(by.get(id)?.keys() ?? [])]);
    more.samples = main.ids.map((id) => of(id).map((d) => by.get(id)?.get(d) ?? 0));
    more.used = more.samples.map((l) => l.length);
  }
  if (r.form === "hist") more.samples = [[...fold(lists[0], first.m, (x) => x.d).values()].filter((v) => v > 0)];
  if (r.form === "bump") {
    const [x, y] = [across(r), across(r) === r.by ? split : r.by];
    const by = cells(lists[0], (a) => slot(x, a), (a) => slot(y, a));
    const spans = timeKeys(x, days);
    const ranks = spans.map((k) => new Map([...(by.get(k) ?? [])].filter((v) => v[1] > 0).sort((a, b) => b[1] - a[1] || Number(a[0]) - Number(b[0])).map((v, i) => [v[0], i + 1])));
    const total = (id: string) => spans.reduce((a, k) => a + (by.get(k)?.get(id) ?? 0), 0);
    const ids = [...new Set(ranks.flatMap((m) => [...m].filter((v) => v[1] <= 5).map((v) => v[0])))].sort((a, b) => total(b) - total(a)).slice(0, 24);
    if (y === "item") icons.push(...ids);
    const div = daysIn(used, x);
    const last = days[n - 1];
    more.open = x === "week" ? sd(weekStartOf(last), 6) > last : x === "month" && sd(last, 1).slice(0, 7) === last.slice(0, 7);
    late = () => {
      more.lanes = ids.map((id, i) => ({ entry: entry(y, id, web, i, days), ranks: ranks.map((m) => m.get(id) ?? null), values: spans.map((k) => (by.get(k)?.get(id) ?? 0) / (wants ? div(k) : 1)) }));
    };
  }
  if (r.form === "gantt") {
    const x = across(r);
    const y = x === r.by ? split : r.by;
    const shown = days.slice(-31);
    const there = new Map<string, Set<number>>();
    for (const v of lists[0]) (there.get(v.d) ?? there.set(v.d, new Set()).get(v.d)!).add(v.id);
    const uses = await Promise.all(shown.map(async (d) => (await timesOf(d)).filter((t) => there.get(d)?.has(t.id))));
    // the time of a website or a window can count in another category than its app: the one with most of it
    const cats = y === "cat" ? new Map([...cells(lists[0], (v) => String(v.id), (v) => String(v.cat))].map(([id, m]) => [id, [...m].reduce((a, b) => (b[1] > a[1] ? b : a))[0]])) : null;
    const of = (id: number) => (cats ? (cats.get(String(id)) ?? "") : String(id));
    const secs = fold(lists[0], first.m, (v) => slot(y, v));
    const order = [...secs].sort((a, b) => b[1] - a[1]).map((v) => v[0]);
    if (y === "item") icons.push(...order.slice(0, 20));
    late = () => {
      const look = new Map(order.map((id, i) => [id, entry(y, id, false, i, days)]));
      more.who = new Map([...items.app.keys()].flatMap((id) => (look.has(of(id)) ? [[id, look.get(of(id))!] as [number, Entry]] : [])));
      more.times = x === "day"
        ? shown.map((d, i) => ({ entry: entry("day", d, false, 0, days), day: d, uses: uses[i] })).filter((v) => v.uses.length)
        : order.slice(0, r.top || 20).map((id) => ({ entry: look.get(id)!, day: shown[shown.length - 1], uses: uses[uses.length - 1].filter((t) => of(t.id) === id) })).filter((v) => v.uses.length);
    };
  }

  const files = icons.map((id) => (web ? items.site : items.app).get(Number(id))?.icon).filter((x): x is string => !!x);
  await Promise.race([Promise.allSettled(files.map((x) => iconColor(x))), new Promise((ok) => setTimeout(ok, 1200))]);

  const sumOf = (rows: Row[]) => fold(rows, first.m, () => "").get("") ?? 0;
  const div = wants ? Math.max(1, used.size) : 1;
  let was = 0;
  if (r.form === "number" && r.prev) {
    const rows = await before(first);
    was = sumOf(rows) / (wants ? Math.max(1, new Set(rows.map((x) => x.d)).size) : 1);
  }
  late();
  const line = r.form === "number" ? fold(lists[0], first.m, (x) => (n > 1 ? x.d : String(x.h))) : null;
  return {
    keys: keys(),
    series: series(),
    total: sumOf(lists[0]) / div,
    before: was,
    count,
    days,
    trend: line ? (n > 1 ? days : timeKeys("hour", days)).map((k) => line.get(k) ?? 0) : [],
    ...more,
  };
}
/** 应用时长, or with its filter: 应用时长（编程、浏览器）. */
export function datumName(d: Datum): string {
  const web = isWeb(d.m);
  const cats = (d.cats ?? []).map((name) => name || tx("cat.uncategorized"));
  const its = (d.items ?? []).map((key) => itemKeys[web ? "site" : "app"].get(keyOf(key))?.name ?? key);
  const all = [...cats, ...its];
  return all.length ? all.slice(0, 2).join(tx("common.listSep")) + (all.length > 2 ? ` +${all.length - 2}` : "") : measureName(d.m);
}

/** How a recipe names a category. */
const catKey = (c: { id: number; name: string }) => (c.id ? c.name.trim() : "");
export interface Choice { key: string; name: string; icon?: string; color?: string }
/** What 只看 offers: the categories, and the apps / websites of the last year, most used first. */
export async function choices(web: boolean, end: string): Promise<{ cats: Choice[]; items: Choice[] }> {
  const cats = catInfos(web ? "web" : "app").map((c) => ({ key: catKey(c), name: c.name, color: c.color }));
  const s = sd(end, -364);
  if (web) return { cats, items: (await api.siteUsage(s, end, 2000)).map((x) => ({ key: x.site.domain, name: siteName(x.site), icon: x.site.iconFile ?? "" })) };
  return { cats, items: (await api.appUsage(s, end, 2000)).map((x) => ({ key: x.app.name, name: displayName(x.app), icon: x.app.iconFile ?? "" })) };
}

// ------------------------------------------------------------------ ready cards: recipes like any other
export const READY: Recipe[] = [
  { data: [{ m: "app" }], by: "none", split: "none", range: "page", form: "number", prev: true },
  { data: [{ m: "app" }], by: "item", split: "none", range: 7, form: "change" },
  { data: [{ m: "app" }], by: "cat", split: "item", range: 30, form: "sunburst" },
  { data: [{ m: "app" }], by: "day", split: "item", range: 7, form: "gantt" },
  { data: [{ m: "app" }], by: "hour", split: "cat", range: 30, form: "clock", avg: true },
  { data: [{ m: "app" }], by: "week", split: "item", range: 90, form: "bump" },
  { data: [{ m: "app" }], by: "item", split: "none", range: 30, form: "bubble" },
  { data: [{ m: "app" }], by: "weekday", split: "none", range: 90, form: "box" },
  { data: [{ m: "app" }], by: "day", split: "cat", range: 30, form: "stream" },
  { data: [{ m: "app" }], by: "cat", split: "item", range: 30, form: "sankey" },
  { data: [{ m: "app" }], by: "item", split: "hour", range: 30, form: "ridge", avg: true },
  { data: [{ m: "app" }], by: "day", split: "none", range: 90, form: "hist" },
  { data: [{ m: "app" }, { m: "web" }], by: "day", split: "none", range: 30, form: "line" },
  { data: [{ m: "app" }], by: "day", split: "cat", range: 30, form: "bars" },
  { data: [{ m: "app" }], by: "cat", split: "none", range: "page", form: "donut" },
  { data: [{ m: "app" }], by: "weekday", split: "hour", range: 90, form: "heat", avg: true },
  { data: [{ m: "app" }], by: "day", split: "none", range: 365, form: "year" },
  { data: [{ m: "web" }], by: "item", split: "none", range: "page", form: "rank" },
  { data: [{ m: "app" }], by: "week", split: "cat", range: 90, form: "share" },
  { data: [{ m: "app" }, { m: "apps" }], by: "day", split: "none", range: 30, form: "bars" },
  { data: [{ m: "app" }], by: "item", split: "weekday", range: 30, form: "heat" },
  { data: [{ m: "app" }], by: "weekday", split: "none", range: 90, form: "bars", avg: true },
  { data: [{ m: "web" }], by: "hour", split: "cat", range: 30, form: "area", avg: true },
];
export const BLANK: Recipe = { data: [{ m: "app" }], by: "item", split: "none", range: "page", form: "rank" };
/** What the cards of the default overview show, to start from when one of them is changed. */
export const LIKE: Partial<Record<string, Recipe>> = {
  a: { data: [{ m: "app" }], by: "hour", split: "cat", range: "page", form: "bars" },
  b: { data: [{ m: "app" }], by: "cat", split: "none", range: "page", form: "rank" },
  e: { data: [{ m: "app" }], by: "day", split: "hour", range: 7, form: "heat" },
  f: { data: [{ m: "web" }], by: "item", split: "none", range: "page", form: "tree" },
  d: { data: [{ m: "app" }], by: "item", split: "none", range: "page", form: "rank" },
  n: { data: [{ m: "app" }], by: "week", split: "item", range: 90, form: "line" },
};
