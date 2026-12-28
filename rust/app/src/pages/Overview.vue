<script setup lang="ts">
// 概览 · design/13-header-insights.md §8 (chosen layout, authoritative) over 12-dense-varied.md / 11-shadcn-bento.md.
// 8 cards, 8 questions; 12 columns × 3 equal rows and the timeline, gap 8, padding 12, no header row (the period title
// goes to #tb-title and PeriodNav to #tb-period in the top bar):
//
//   base 1360–1599            narrow < 1360               wide ≥ 1600
//   A A A A A I I I I B B B   A A A A A I I I I B B B     A A A A A I I I I B B B
//   E E E E E F F F F D D D   E E E E E E F F F D D D     F F F F F E E E E D D D
//   N N N N N F F F F D D D   N N N N N N F F F D D D     N N N N N N N N N D D D
//   T T T T T T T T T T T T   T T T T T T T T T T T T     T T T T T T T T T T T T
//
// Without websites N takes the place under F in every size (`flat`).
// A 屏幕时间 = bars stacked by category (#441; range 今天|7天|30天|90天), I 洞察 = ranked text lines (components/overview/insights.ts),
// B 分类 = 今天/平时 100% strip + category rows (CategoryStrip, §9.4), E 时段热力 = square grid (cell size from the card, never stretched: "热力图太宽"), F 网站 = treemap,
// D 应用排行 = meter list (a short list shrinks to its rows and 什么时候用的 = app lanes fills the column, §9.6), N 应用走势 · 近 8 周 = bump line, T 时间线 = one day from left to right (#243).
// Item colours = icon colours (lib/iconColor), category colours only in A and B. No focus, rings, goals or productivity.
// URL state: ?r=week, ?d=yyyy-MM-dd.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { t as tx, tn } from "../i18n";
import { cap } from "../i18n/core";
import { clockWord, dateRange, dateText, dayAxis } from "../i18n/fmt";
import { usageNow } from "../lib/dayStart";
import { api, dataGen, type App, type CategoryBucket, type WebSite } from "../lib/api";
import { state, fail } from "../lib/store";
import { appMenu, displayName, siteMenu } from "../lib/actions";
import { parseYmd, rangeOf, selFromQuery, selToQuery, sameSelQuery, today, ymd, type Period } from "../lib/time";
import { hourRange, tip, tipAppRow, tipTitle, type CalloutContent } from "../lib/charts";
import { iconColor, itemColor } from "../lib/iconColor";
import PeriodNav from "../components/PeriodNav.vue";
import Icon from "../components/Icon.vue";
import { IconButton, Skeleton } from "../components/ui";
import { openDialogs } from "../components/ui/dialogs";
import { TreemapChart, type TreemapItem } from "../components/charts";
import { REST_ID } from "../components/charts/TreemapChart.vue";
import HourPopover from "../components/overview/HourPopover.vue";
import { catInfos } from "../lib/categories";
import { daysBetween, rangeFor, sd, sum, type CRange, type Mode } from "../components/overview/data";
import { dayId, dayTitle, deltaOf, durShort, md, pctOf, rangeTitle, signedDur, siteLabel, weekId, weekTitle, weekdayOf, wordsOf } from "../components/overview/fmt";
import { clearCaches, loadBento, loadInsightExtra, type BData, type InsightExtra } from "../components/overview/load";
import { buildInsights, markShown, type Insight, type InsightResult } from "../components/overview/insights";
import BCard from "../components/overview/BCard.vue";
import { catBars, slotRows, slotTitle, unitFor, type CatUnit } from "../components/overview/catBars";
import CategoryStrip, { type CatDef } from "../components/overview/CategoryStrip.vue";
import { loadCatNorm, type CatNorm } from "../components/overview/catNorm";
import type { Ref } from "../components/overview/words";
import DeltaBadge from "../components/overview/DeltaBadge.vue";
import Fill from "../components/overview/Fill.vue";
import ScreenChart, { type StripApp } from "../components/overview/ScreenChart.vue";
import AppRank, { rankNeed, rankNeedMax, type RankRow } from "../components/overview/AppRank.vue";
import AppLanes, { lanesNeed, type Lane } from "../components/overview/AppLanes.vue";
import ShrinkStack from "../components/overview/ShrinkStack.vue";
import { useSize } from "../components/overview/useSize";
import { askEdit, BLOCKS, isBlock, useBoard, type BlockId } from "../components/overview/board";
import BoardFrames from "../components/overview/BoardFrames.vue";
import BoardPanel from "../components/overview/BoardPanel.vue";
import { autoTitle, forget, goOn } from "../components/overview/recipe";
import RecipeCard from "../components/overview/RecipeCard.vue";
import { openMenu } from "../lib/ui";
import HeatCard from "../components/overview/HeatCard.vue";
import CardRange from "../components/overview/CardRange.vue";
import SiteHourPopover from "../components/web/HourPopover.vue";
import InsightBlock from "../components/overview/InsightBlock.vue";
import AppBump, { type BumpLane } from "../components/overview/AppBump.vue";
import TimelineCard from "../components/overview/TimelineCard.vue";

const route = useRoute();
const router = useRouter();
const myPath = route.path;

// ------------------------------------------------------------------ URL state (?r=week&d=yyyy-MM-dd · ?r=custom&s=&e=)
/** 月 / 年 run as a range of that calendar month / year (clipped to today), like 自定义 (top-bar consistency with the
 *  other pages: 日/周/月/年/自定义) */
const PERIODS: Period[] = ["day", "week", "month", "year", "custom"];
const readQuery = () => selFromQuery(route.query, "r", PERIODS, "day");
const init = readQuery();
const period = ref<Period>(init.period);
const anchor = ref<Date>(init.anchor);
/** custom range: the last day (inclusive); null for 日 / 周 */
const endD = ref<Date | null>(init.end);
const mode = computed<Mode>(() => (period.value === "week" ? "week" : period.value === "day" ? "day" : "range"));
/** the CRange of the current selection: 月 / 年 become their calendar range (end clipped by rangeFor) */
function curRange() {
  if (period.value === "month" || period.value === "year") {
    const x = rangeOf(period.value, anchor.value);
    return rangeFor("range", x.start, x.end);
  }
  return rangeFor(mode.value, anchor.value, endD.value);
}
const selNow = () => ({ period: period.value, anchor: anchor.value, end: period.value === "custom" ? endD.value : null });
watch([period, anchor, endD], () => {
  const q = selToQuery(selNow(), "r", "day", route.query);
  if (sameSelQuery(q, route.query, "r")) return;
  router.replace({ query: q });
});
watch(
  () => [route.query.r, route.query.d, route.query.s, route.query.e],
  () => {
    if (route.path !== myPath) return;
    const q = readQuery();
    if (q.period !== period.value) period.value = q.period;
    if (ymd(q.anchor) !== ymd(anchor.value)) anchor.value = q.anchor;
    const e = q.end ? ymd(q.end) : null;
    if (e !== (endD.value ? ymd(endD.value) : null)) endD.value = q.end;
  },
);
const webEnabled = computed(() => state.config?.General.IsWebEnabled ?? true);

// ------------------------------------------------------------------ viewport → layout
const vw = ref(window.innerWidth);
const vh = ref(window.innerHeight);
const onResize = () => {
  vw.value = window.innerWidth;
  vh.value = window.innerHeight;
};
onMounted(() => window.addEventListener("resize", onResize, { passive: true }));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));
const layout = computed(() => (vw.value >= 1600 ? "wide" : vw.value >= 1360 ? "base" : "narrow"));
/** row height < 225px or window < 1200px: descriptions go, legends / Δ shrink (13 §8.2). A keeps its description: the comparison
 *  and what a bar stands for are only there */
/** 时段热力 shows many rows (年 / long 自定义): the card reports the height its rows need (px, 0 = none) and the middle
 *  grid row gets it, as far as the top / bottom rows keep the height they need to read normally (owner: "年度时间就太小了，
 *  看看如何动态调解", §9.8.8): mid = clamp(even third, need, inner − 2 gaps − TOP_MIN − BOT_MIN), where `inner` has no timeline in it */
const heatNeed = ref(0);
const ovEl = ref<HTMLElement>();
const { w: ovW, h: ovH } = useSize(ovEl);
const scrEl = ref<HTMLElement>();
const { h: scrH } = useSize(scrEl);
const rowEl = ref<HTMLElement>();
const { w: rowW } = useSize(rowEl);
const ROW_GAP = 8;
/** height of the timeline */
const lineH = computed(() => (vh.value <= 800 ? 74 : 84));
/** least height the top / bottom rows keep when the heat row grows. Short windows (≤ 800px tall, e.g. 1080×720 or
 *  1366×768) let them give more, since their cards already run compact there (no descriptions) and a 年 view of
 *  12 rows otherwise gets ~12px rows (audit: "年度时间就太小了" still at 1080) */
const rowMins = computed(() => (vh.value <= 800 ? { top: 172, bot: 150 } : { top: 210, bot: 190 }));
const rowsStyle = computed(() => {
  const line = `${lineH.value}px`;
  const thirds = { gridTemplateRows: `repeat(3, minmax(0, 1fr)) ${line}` };
  const inner = ovH.value - 24 - ROW_GAP - lineH.value; // .ov padding 12 + 12
  const even = (inner - 2 * ROW_GAP) / 3;
  if (!(heatNeed.value > even) || inner <= 0) return thirds;
  const TOP_MIN = rowMins.value.top;
  const BOT_MIN = rowMins.value.bot;
  const mid = Math.max(even, Math.min(heatNeed.value, inner - 2 * ROW_GAP - TOP_MIN - BOT_MIN));
  if (mid <= even) return thirds;
  const rest = inner - 2 * ROW_GAP - mid;
  // what is left: top : bottom ≈ 1 : 0.88, never under their minimums (fr values keep the sum exact)
  const bot = Math.max(BOT_MIN, Math.round((rest * 0.88) / 1.88));
  const top = Math.max(TOP_MIN, rest - bot);
  return { gridTemplateRows: `minmax(0, ${top}fr) minmax(0, ${mid}fr) minmax(0, ${rest - top}fr) ${line}` };
});
// ------------------------------------------------------------------ the user's own arrangement (components/overview/board.ts)
const names = computed<Record<BlockId, string>>(() => ({
  a: tx("ov.screen.title"), i: tx("ov.insights"), b: tx("nav.categories"), e: tx("ov.heat.title"), f: tx("common.sites"), d: tx("ov.rank.title"), n: tx("ov.trend.title"), t: tx("ov.line.title"),
}));
const cardName = (id: string): string => {
  const own = board.recipeOf(id);
  return isBlock(id) ? names.value[id] : own ? own.title || autoTitle(own) : "";
};
const board = useBoard({ root: rowEl, board: ovEl, scroller: scrEl, w: ovW, fullW: computed(() => Math.min(1920, rowW.value)), h: scrH, name: cardName });
const { panel, on: free } = board;
const place = (id: string) => ({ "data-card": id, style: board.at(id), inert: panel.value ? true : undefined });
if (askEdit.value) {
  askEdit.value = false;
  panel.value = "add";
}
/** A card is moved by its title. */
function grab(e: PointerEvent) {
  const el = e.target as HTMLElement;
  const id = el.closest<HTMLElement>("[data-card]")?.dataset.card;
  if (id && el.closest(".bc-h") && !el.closest("button, a, input, [role=radio]")) board.move(e, id);
}
function boardMenu(e: MouseEvent) {
  const at = document.elementsFromPoint(e.clientX, e.clientY).map((x) => (x as HTMLElement).dataset);
  const id = at.map((x) => x?.card ?? x?.frame).find(Boolean);
  // the default cards have menus of their own for apps and websites
  if (e.defaultPrevented && (!id || isBlock(id))) return;
  e.preventDefault();
  const own = id && board.recipeOf(id);
  openMenu(e, [
    ...(id && own ? [{ label: tx("common.edit"), icon: "edit", run: () => (panel.value = { id }) }, { label: tx("common.copy"), icon: "copy", run: () => void board.copy(id) }] : []),
    ...(id ? [{ label: tx("common.delete"), icon: "trash", run: () => board.del(id) }, "-" as const] : []),
    { label: tx("bd.add"), icon: "plus", run: () => (panel.value = "add") },
    ...(board.custom.value ? [{ label: tx("ov.edit.reset"), icon: "restore", run: board.reset }] : []),
  ]);
}
const onEsc = (e: KeyboardEvent) => e.key === "Escape" && !e.defaultPrevented && !openDialogs.length && !board.held.value && (panel.value = null);
onMounted(() => window.addEventListener("keydown", onEsc));
onBeforeUnmount(() => window.removeEventListener("keydown", onEsc));
const compact = computed(() => vw.value < 1200 || (free.value ? 28 * board.u.value - 8 : (vh.value - 44 - 24 - 3 * ROW_GAP - lineH.value) / 3) < 225);

// ------------------------------------------------------------------ data
const r = ref(curRange());
const data = ref<BData | null>(null);
const extra = ref<InsightExtra | null>(null);
/** 分类 card: usual per category (§9.4.4); null while loading */
const catNorm = ref<CatNorm | null>(null);
const loaded = ref(false);
/** The cards there are; the data on the page is for those in `got`. */
const shown = computed(() => BLOCKS.filter(board.isShown).join(""));
const got = ref("");
const has = (id: BlockId) => loaded.value && got.value.includes(id);
const dim = ref(false);
const iconTick = ref(0);
/** A 屏幕时间 range: "p" = the period itself (today / this week), else a rolling window ending refDay */
type ARange = "p" | 7 | 30 | 90 | "custom";
const aRange = ref<ARange>("p");
/** A 自定义: the card-local range (yyyy-MM-dd); reset with the page period like aRange */
const aCustom = ref<{ s: string; e: string } | null>(null);
/** daily totals fetched for an A custom range outside b.daily */
const aExtra = ref<Map<string, number>>(new Map());
/** what the bars of A stand for, and their data */
interface ASpan { unit: CatUnit; s: string; e: string; key: string }
const aCats = shallowRef<(ASpan & { buckets: CategoryBucket[] }) | null>(null);
const catsOf = async (q: ASpan) => ({ ...q, buckets: await api.categorySeries(q.unit === "hour" ? "hour" : "day", q.s, q.e) });
let ticket = 0;
/** The cards the newest load is for. */
let wanted = "";
async function load(silent = false) {
  const s = ++ticket;
  const rr = curRange();
  const want = shown.value;
  wanted = want;
  goOn(rr.today);
  let t: ReturnType<typeof setTimeout> | undefined;
  if (!silent) t = setTimeout(() => s === ticket && (dim.value = true), 150);
  try {
    const [d, bars] = await Promise.all([
      loadBento(rr, webEnabled.value, new Set(want) as Set<BlockId>),
      want.includes("a") && catsOf(aSpanOf(rr)).catch((e) => (s === ticket && fail(e), null)),
    ]);
    if (s !== ticket) return;
    if (rr.mode !== r.value.mode || rr.anchor !== r.value.anchor) {
      extra.value = null;
      catNorm.value = null;
    }
    r.value = rr;
    data.value = d;
    got.value = want;
    if (bars && bars.key === aSpan.value.key) aCats.value = bars;
    else syncBars();
    loaded.value = true;
    resolveIcons(d);
    if (want.includes("b")) loadCatNorm(rr, d).then((n) => s === ticket && (catNorm.value = n), () => s === ticket && (catNorm.value = { cut: new Map(), full: new Map(), n: 0 }));
    if (!want.includes("i")) return;
    const x = await loadInsightExtra(rr, d, webEnabled.value);
    if (s === ticket) extra.value = x;
  } catch (e) {
    if (s !== ticket) return;
    wanted = got.value;
    fail(e);
  } finally {
    clearTimeout(t);
    if (s === ticket) dim.value = false;
  }
}
/** resolve icon colours of everything on screen, then re-colour once */
function resolveIcons(d: BData) {
  const files = new Set<string>();
  for (const a of d.apps.slice(0, 30)) if (a.app.iconFile) files.add(a.app.iconFile);
  for (const t of d.trends.slice(0, 20)) if (t.app.iconFile) files.add(t.app.iconFile);
  for (const l of d.hourApps) if (l[0]?.app.iconFile) files.add(l[0].app.iconFile);
  for (const s of d.web?.sites ?? []) if (s.site.iconFile) files.add(s.site.iconFile);
  Promise.allSettled([...files].map((f) => iconColor(f))).then(() => iconTick.value++);
}
watch(
  [period, anchor, endD],
  ([p], old) => {
    if (!old || old[0] !== p) loaded.value = false;
    aRange.value = "p";
    aCustom.value = null;
    load();
  },
  { immediate: true },
);
watch(webEnabled, () => load(true));
// a card is back
watch(shown, (now) => [...now].some((x) => !wanted.includes(x)) && load(true));
watch(
  () => state.tick,
  () => r.value.live && load(true),
);
function reload() {
  clearCaches();
  forget();
  load(true);
}
// Records deleted or moved by something that does not reload this page itself (撤销 clicked after coming here)
watch(dataGen, () => {
  const n = ticket;
  setTimeout(() => n === ticket && load(true), 200);
});
// 「统计里不算已忽略的应用」 or the ignore list changed: every total / ranking / chart changes (tai-core recomputes)
watch(
  () => JSON.stringify([state.config?.General.HideIgnoredInStats, state.config?.Behavior.IgnoreProcessList]),
  () => reload(),
);

// ------------------------------------------------------------------ shared derived
/** week or custom range: multi-day views (a custom range is handled like the week, §9.8.5 E) */
const isWeek = computed(() => r.value.mode !== "day");
const isRange = computed(() => r.value.mode === "range");
const rlen = computed(() => r.value.days.length);
const words = computed(() => wordsOf(r.value));
const d = computed(() => data.value);
const summary = computed(() => d.value?.summary ?? null);
const total = computed(() => summary.value?.totalSeconds ?? 0);
const prevTotal = computed(() => d.value?.prevSoFar ?? summary.value?.prevTotalSeconds ?? 0);
const web = computed(() => d.value?.web ?? null);
const webTotal = computed(() => web.value?.summary?.totalSeconds ?? 0);
const appCount = computed(() => summary.value?.appCount ?? 0);
/** the previous period for legends (前天 / 上周): inside a sentence, and as a label */
const prevWord = computed(() => words.value.prevName);
const prevLabel = computed(() => cap(prevWord.value));
const noneText = computed(() => tx("cats.noRecords", { period: words.value.nounIn }));

const cats = computed(() => catInfos("app"));
const catById = computed(() => new Map(cats.value.map((c) => [c.id, c])));
const isKnownCat = (id: number) => id > 0 && catById.value.has(id);
const catName = (id: number) => (id < 0 ? tx("common.other") : isKnownCat(id) ? catById.value.get(id)!.name : tx("cat.uncategorized"));
const catColor = (id: number) => (id < 0 ? "var(--chart-other)" : isKnownCat(id) ? catById.value.get(id)!.color : "var(--chart-uncategorized)");
const webCatName = (id: number) => state.webCategories.find((c) => c.id === id)?.name ?? tx("cat.uncategorized");
const shortDay = (day: string) => dateText("date.mdNum", day);

/** item colour (13 §3): cached icon colour → user category colour → --chart-n by rank. Re-reads after icons resolve. */
const rankOf = computed(() => new Map((d.value?.apps ?? []).map((a, i) => [a.app.id, i])));
function appColor(id: number, iconFile: string | null | undefined, categoryId: number): string {
  void iconTick.value;
  return itemColor(iconFile, isKnownCat(categoryId) ? catColor(categoryId) : "", rankOf.value.get(id) ?? id);
}
const colorOfApp = (a: App) => appColor(a.id, a.iconFile, a.categoryId);

// ------------------------------------------------------------------ top bar title
const topTitle = computed(() => {
  const x = r.value;
  if (isRange.value) return tn("period.rangeDays", rlen.value, { range: rangeTitle(x) });
  // 今天 / 上周 … need their date behind them; for other days and weeks the name is the date
  if (isWeek.value) return weekId(x) === "week" ? weekTitle(x) : `${weekTitle(x)} · ${dateRange(x.start, x.end, "plain")}`;
  const isDate = dayId(x.anchor, x.today) === "day";
  const date = dateText(isDate && x.anchor.slice(0, 4) !== x.today.slice(0, 4) ? "date.ymdw" : "date.mdw", x.anchor);
  return isDate ? date : `${dayTitle(x.anchor, x.today)} · ${date}`;
});
const emptyLive = computed(() => loaded.value && r.value.live && !isWeek.value && total.value < 60);
const goYesterday = () => (anchor.value = parseYmd(sd(ymd(today()), -1)));

// ------------------------------------------------------------------ A · 屏幕时间 (bars, range control)
const lastDays = (...ns: number[]) => ns.map((n) => ({ v: String(n), l: tx("ov.screen.days", { n }) }));
const aOptions = computed<{ v: string; l: string }[]>(() =>
  isRange.value
    ? [{ v: "p", l: words.value.noun }, ...lastDays(30, 90).filter((o) => o.v !== String(rlen.value))]
    : isWeek.value
      ? [{ v: "p", l: tx("period.name.thisWeek") }, ...lastDays(30, 90)]
      : [{ v: "p", l: tx(r.value.anchor === r.value.today ? "date.today" : "ov.screen.thatDay") }, ...lastDays(7, 30, 90)],
);
const aKey = computed(() => String(aRange.value));
/** narrow windows: the period itself + one rolling window (+ the active one) + 自定义 — never folded into a single
 *  button, so 自定义 stays visible (audit) */
const aShownOptions = computed(() => (vw.value >= 1200 ? aOptions.value : aOptions.value.filter((o, i) => i < 2 || o.v === aKey.value)));
function pickA(v: string) {
  aRange.value = v === "p" ? "p" : (Number(v) as 7 | 30 | 90);
}
async function pickACustom(c: { s: string; e: string }) {
  aCustom.value = c;
  aRange.value = "custom";
  const len = daysBetween(c.s, c.e).length;
  const ps = sd(c.s, -len);
  const b = d.value;
  if (b && (ps < b.dailyStart || c.e > r.value.refDay)) {
    try {
      const list = await api.appSeries("day", ps, c.e);
      const m = new Map<string, number>();
      for (const x of list) m.set(x.time.slice(0, 10), (m.get(x.time.slice(0, 10)) ?? 0) + x.seconds);
      aExtra.value = m;
    } catch {
      aExtra.value = new Map();
    }
  }
}
const hourlyA = computed(() => !isWeek.value && aRange.value === "p");
const nowHour = computed(() => (r.value.live && !isWeek.value ? usageNow().getHours() : 23));
const dayVal = (day: string): number | null => {
  if (day > r.value.today) return null;
  const v = d.value?.daily.get(day) ?? aExtra.value.get(day) ?? 0;
  return v > 0 ? v : null;
};
/** the days the card shows on the page range `x`; null = the hours of its day */
function aWindow(x: CRange): string[] | null {
  if (aRange.value === "p") return x.mode === "day" ? null : x.days;
  if (aRange.value === "custom" && aCustom.value) return daysBetween(aCustom.value.s, aCustom.value.e);
  const n = aRange.value === "custom" ? 7 : aRange.value;
  return daysBetween(sd(x.refDay, -(n - 1)), x.refDay);
}
function aSpanOf(x: CRange): ASpan {
  const w = aWindow(x);
  const unit = w ? unitFor(w.length) : "hour";
  const [s, e] = w ? [w[0], w[w.length - 1]] : [x.anchor, x.anchor];
  return { unit, s, e, key: `${unit} ${s} ${e}` };
}
const aSpan = computed(() => aSpanOf(r.value));
/** multi-day window: the days and the previous equal window */
const aDays = computed(() => {
  const days = aWindow(r.value);
  return days && { days, prev: days.map((x) => sd(x, -days.length)) };
});
const screen = computed(() => {
  const x = d.value;
  if (hourlyA.value) {
    const fut = (h: number) => h > nowHour.value;
    return {
      apps: (x?.hours ?? []).map((v, h) => (fut(h) ? null : v)),
      prev: [] as number[],
      days: [] as string[],
    };
  }
  const w = aDays.value!;
  return {
    apps: w.days.map(dayVal),
    prev: w.prev.map(dayVal),
    days: w.days,
  };
});
const aStats = computed(() => {
  const s = screen.value;
  if (hourlyA.value) return { total: total.value, prev: prevTotal.value, avg: 0, prevAvg: 0, rec: 0, n: 0 };
  const live = s.days.includes(r.value.today);
  const full = s.days.map((day, i) => ({ v: s.apps[i], p: s.prev[i], day })).filter((x) => !(live && x.day === r.value.today));
  const cur = full.map((x) => x.v).filter((v): v is number => v != null);
  const prv = full.map((x) => x.p).filter((v): v is number => v != null);
  // the period itself (本周 / 这 N 天): the summary's comparison; rolling / custom windows: the window sums
  const own = aRange.value === "p";
  return {
    total: own ? total.value : sum(s.apps.map((v) => v ?? 0)),
    prev: own ? prevTotal.value : sum(s.prev.map((v) => v ?? 0)),
    avg: cur.length ? sum(cur) / cur.length : 0,
    prevAvg: prv.length ? sum(prv) / prv.length : 0,
    rec: s.apps.filter((v) => v != null).length,
    n: s.days.filter((x) => x <= r.value.today).length,
  };
});
const aDelta = computed(() => {
  if (!has("a")) return null;
  const s = aStats.value;
  if (hourlyA.value || aRange.value === "p") return deltaOf(s.total, s.prev, tx("cmp.total", { ref: cap(words.value.prev), dur: durShort(s.prev) }));
  return deltaOf(s.avg, s.prevAvg, tn("ov.screen.prevAvg", screen.value.days.length, { dur: durShort(s.prevAvg) }));
});
/** hourly: each hour's leading app (icon row under the hour axis; null under 1m) */
const aStrip = computed<(StripApp | null)[]>(() => {
  if (!hourlyA.value) return [];
  return (d.value?.hourApps ?? []).map((l) => {
    const t = l[0];
    return t && t.seconds >= 60 ? { id: t.app.id, name: displayName(t.app), icon: t.app.iconFile ?? "", color: colorOfApp(t.app), seconds: t.seconds } : null;
  });
});
/** strip hover: the hour's total + top 3 apps (icons) */
function stripTip(h: number): string | null {
  const top = (d.value?.hourApps[h] ?? []).slice(0, 3);
  if (!top.length) return null;
  return tip(tipTitle(`${hourRange(h)} · ${durShort(screen.value.apps[h] ?? 0)}`), ...top.map((t) => tipAppRow(t.app, durShort(t.seconds))));
}
let asked = "";
/** The bars of the range just picked on the card (a page range brings its own, see `load`). */
async function syncBars() {
  const q = aSpan.value;
  if (aCats.value?.key === q.key || asked === q.key || !shown.value.includes("a")) return;
  asked = q.key;
  let got: typeof aCats.value = { ...q, buckets: [] };
  try {
    got = await catsOf(q);
  } catch (e) {
    fail(e);
  }
  if (asked === q.key) asked = "";
  if (aSpan.value.key === q.key) aCats.value = got;
}
watch(() => aSpan.value.key, syncBars);
const aBars = computed(() => (aCats.value ? catBars("app", aCats.value.buckets, aCats.value.unit) : null));
/** `h` = height of the chart: caps rows so the tooltip stays compact */
function screenCallout(i: number, h: number): CalloutContent | null {
  const b = aBars.value;
  const s = b?.slots[i];
  if (!b || !s) return null;
  const hour = b.unit === "hour";
  // the same hour of the day before, or the same day of the range before
  const pd = sd(s.s, -b.slots.length);
  const prev = hour ? (d.value?.prevHours[i] ?? 0) : b.unit === "day" ? (dayVal(pd) ?? 0) : 0;
  if (!s.total && !prev) return null;
  const rows = slotRows(b, i, Math.max(2, Math.floor((h - 16) / 15) - (prev ? 1 : 0)));
  if (prev) rows.unshift({ color: "transparent", name: hour ? tx("ov.screen.sameHour", { ref: prevLabel.value }) : dateText("date.mdw", pd), value: durShort(prev) });
  return {
    value: s.total || hour ? durShort(s.total) : tx("chart.noneDay"),
    label: slotTitle(b, i),
    rows,
  };
}
function onScreenPick(i: number, popAnchor: PopAnchor = null) {
  const b = aBars.value;
  const s = b?.slots[i];
  if (!b || !s) return;
  if (b.unit === "day") return pickDay(s.s);
  if (!s.total) return;
  if (b.unit === "hour") return openHour(s.s, i, popAnchor);
  period.value = b.unit;
  anchor.value = parseYmd(s.s);
  endD.value = null;
}
const aDesc = computed(() => {
  if (hourlyA.value) {
    const p = prevTotal.value;
    const ref = words.value.prev;
    const cmp = p > 0 ? tx("ov.screen.vs", { ref, delta: signedDur(total.value - p) }) : tx("ov.screen.nonePrev", { ref });
    return [cmp, webTotal.value >= 60 ? tx("ov.screen.webDur", { dur: durShort(webTotal.value) }) : ""].filter(Boolean).join(" · ");
  }
  const { unit, s, e } = aSpan.value;
  const what = unit === "day" ? [aBars.value?.shade.length ? tx("ov.screen.weekend") : "", aStats.value.avg > 0 ? tx("ov.screen.mark") : ""] : [tx(unit === "week" ? "ov.screen.perWeek" : "ov.screen.perMonth")];
  const days = s === e ? dateText(s.slice(0, 4) === r.value.today.slice(0, 4) ? "date.mdw" : "date.ymdw", s) : dateRange(s, e, "long");
  return [days, ...what].filter(Boolean).join(" · ");
});

// ------------------------------------------------------------------ I · 洞察 (components/overview/InsightBlock.vue, §9.1)
/** rows that fit the card, measured by the block (ResizeObserver) */
const insLimit = ref(0);
const insight = computed<InsightResult | null>(() => {
  const x = extra.value;
  const b = d.value;
  if (!x || !b || !insLimit.value || !got.value.includes("i")) return null;
  return buildInsights({ r: r.value, b, x, now: usageNow(), webEnabled: webEnabled.value }, insLimit.value);
});
watch(insight, (v) => v && r.value.live && markShown(v.groups.flatMap((g) => g.rows), r.value.today));
function insFallback(l: Insight, i: number): string {
  void iconTick.value;
  const s = typeof l.mark === "string" ? l.subject : l.mark;
  if (s.kind === "cat") return catColor(s.id);
  if (s.kind === "app") return appColor(s.id, s.icon, s.cat ?? 0);
  if (s.kind === "site") return itemColor(s.icon, "", i + 1);
  return "var(--chart-1)";
}

// ------------------------------------------------------------------ B · 分类 (§9.4: 今天/平时 strip + category rows)
const catDefs = computed<CatDef[]>(() => cats.value.filter((c) => c.id > 0).map((c) => ({ id: c.id, name: c.name, color: c.color })));
/** main bar label (§9.5.1 noun): 今天 · 昨天 · 周X (last 7 days) · 这天; week: 这周 */
const catLabel = computed(() => {
  if (isRange.value) return tx("ov.cats.label.span");
  if (isWeek.value) return tx("ov.cats.label.week");
  const back = daysBetween(r.value.anchor, r.value.today).length - 1;
  return back === 0 ? tx("date.today") : back === 1 ? tx("date.yesterday") : back < 7 ? weekdayOf(r.value.anchor) : tx("ov.cats.label.day");
});
/** what "平时" is in the card; range: 前几段 (4 equal windows, ≤ 28 days) / 前 N 天 (the previous equal range) */
const catRef = computed<Ref>(() => {
  if (isRange.value) return rlen.value <= 28 ? { id: "spans" } : { id: "prevDays", n: rlen.value };
  if (isWeek.value) return { id: r.value.live ? "weeksNow" : "weeks" };
  return { id: r.value.live ? "usualNow" : "usual" };
});
const catNote = computed(() => {
  if (isRange.value) return rlen.value <= 28 ? tx("ov.cats.vs.spans") : tn("ov.cats.vs.prevDays", rlen.value);
  if (isWeek.value) return tx(r.value.live ? "ov.cats.vs.weeksNow" : "ov.cats.vs.weeks");
  return tx(r.value.live ? "ov.cats.vs.usualNow" : "ov.cats.vs.usual");
});

// ------------------------------------------------------------------ D · 应用排行
const newIds = computed(() => new Set((d.value?.newApps ?? []).map((n) => n.app.id)));
const rankRows = computed<RankRow[]>(() =>
  (d.value?.apps ?? []).map((a) => ({
    id: a.app.id,
    name: displayName(a.app),
    icon: a.app.iconFile ?? "",
    value: a.seconds,
    prev: d.value?.prevApps.get(a.app.id) ?? 0,
    color: colorOfApp(a.app),
    cat: catName(isKnownCat(a.app.categoryId) ? a.app.categoryId : 0),
    isNew: newIds.value.has(a.app.id),
  })),
);
const appByKey = computed(() => {
  const m = new Map<number, App>();
  for (const t of d.value?.trends ?? []) m.set(t.app.id, t.app);
  for (const a of d.value?.apps ?? []) m.set(a.app.id, a.app);
  return m;
});
function openAppId(id: string | number) {
  const a = appByKey.value.get(Number(id));
  if (a) router.push(`/app/${a.id}`);
}
function appIdMenu(p: { id: string | number; event: MouseEvent }) {
  const a = appByKey.value.get(Number(p.id));
  if (a) appMenu(p.event, a, router, reload);
}

// ------------------------------------------------------------------ D companion · 什么时候用的 (§9.6 dynamic column)
// D shrinks to its rows when the list is short; the freed height (≥ 120px) goes to app lanes: the top apps × the 24
// hours (day) or the 7 days (week), so the column never ends in a blank area. Hidden when the list fills the card.
const rankShown = computed(() => rankRows.value.filter((x) => x.value >= 60).length);
const lanes = computed<Lane[]>(() => {
  const b = d.value;
  if (!b) return [];
  const top = b.apps.filter((a) => a.seconds >= 60).slice(0, 8);
  if (!isWeek.value)
    return top.map((a) => ({
      id: a.app.id,
      name: displayName(a.app),
      icon: a.app.iconFile ?? "",
      color: colorOfApp(a.app),
      total: a.seconds,
      slots: b.hourApps.map((l) => l.find((x) => x.app.id === a.app.id)?.seconds ?? 0),
    }));
  const tr = new Map(b.trends.map((t) => [t.app.id, t.series]));
  const at = (day: string) => Math.round((parseYmd(day).getTime() - parseYmd(b.trendStart).getTime()) / 86400000);
  const slots = laneSlots.value;
  return top
    .filter((a) => tr.has(a.app.id))
    .map((a) => ({
      id: a.app.id,
      name: displayName(a.app),
      icon: a.app.iconFile ?? "",
      color: colorOfApp(a.app),
      total: a.seconds,
      slots: slots.map((sl) => sum(daysBetween(sl.s, sl.e).map((day) => (day > r.value.refDay ? 0 : tr.get(a.app.id)![at(day)] ?? 0)))),
    }));
});
/** lanes slots for multi-day views: the days (≤ 31) or equal chunks of the range (≤ 31 slots) */
const laneSlots = computed(() => {
  const days = r.value.days;
  const k = Math.ceil(days.length / 31);
  const out: { s: string; e: string }[] = [];
  for (let i = 0; i < days.length; i += k) out.push({ s: days[i], e: days[Math.min(days.length, i + k) - 1] });
  return out;
});
const laneAxis = computed(() => {
  if (isRange.value) {
    const sl = laneSlots.value;
    const step = Math.max(1, Math.ceil(sl.length / 6));
    const k = daysBetween(sl[0].s, sl[0].e).length;
    return {
      ticks: sl.map((x, i) => ({ at: i + 0.5, t: i % step === 0 ? shortDay(x.s) : "" })).filter((t) => t.t),
      names: sl.map((x) => (x.s === x.e ? dateText("date.mdw", x.s) : dateRange(x.s, x.e, "plain"))),
      future: sl.length,
      full: 4 * 3600 * k,
    };
  }
  if (isWeek.value) {
    const days = r.value.days;
    return {
      ticks: days.map((day, i) => ({ at: i + 0.5, t: dateText("date.axisDay", day) })),
      names: days.map((day) => dateText("date.wdMdLong", day)),
      future: r.value.live ? r.value.elapsed.length : days.length,
      full: 4 * 3600,
    };
  }
  return {
    ticks: [0, 6, 12, 18, 24].map((h) => ({ at: h, t: dayAxis(h) })),
    names: Array.from({ length: 24 }, (_, h) => clockWord(h)),
    future: r.value.live ? nowHour.value + 1 : 24,
    full: 3600,
  };
});
const laneDesc = computed(() => {
  const n = rlen.value;
  const k = laneSlots.value.length;
  if (isRange.value) return k < n ? tx("ov.when.desc.parts", { n, k }) : tn("ov.when.desc.days", n);
  return tx(isWeek.value ? "ov.when.desc.week" : "ov.when.desc.day");
});

// ------------------------------------------------------------------ E · 时段热力 (HeatCard: own range + icon mode, §9.8.4)
type PopAnchor = { left: number; top: number; right: number; bottom: number } | null;
function onHeatHour(p: { kind: "app" | "site"; date: string; hour: number; x: number; y: number; anchor?: PopAnchor }) {
  pointer.x = p.x;
  pointer.y = p.y;
  if (p.kind === "site") {
    sitePop.value = { open: false, hour: `${p.date} ${String(p.hour).padStart(2, "0")}:00:00`, x: p.x, y: p.y, anchor: p.anchor ?? null };
    requestAnimationFrame(() => (sitePop.value.open = true));
    return;
  }
  openHour(p.date, p.hour, p.anchor ?? null);
}
function onHeatMenu(p: { kind: "app" | "site"; item: App | WebSite; ev: MouseEvent }) {
  if (p.kind === "site") siteMenu(p.ev, p.item as WebSite, router, reload);
  else appMenu(p.ev, p.item as App, router, reload);
}
const sitePop = ref({ open: false, hour: "", x: 0, y: 0, anchor: null as PopAnchor });

// ------------------------------------------------------------------ F · 网站 (treemap, icon colours)
const siteItems = computed<TreemapItem[]>(() => {
  void iconTick.value;
  return (web.value?.sites ?? []).map((s, i) => {
    const cid = s.site.categoryId ?? 0;
    const known = cid > 0 && state.webCategories.some((c) => c.id === cid);
    return {
      id: s.site.id,
      name: siteLabel(s.site),
      value: s.seconds,
      color: itemColor(s.site.iconFile, "", i),
      icon: s.site.iconFile ?? "",
      kind: "site" as const,
      label: durShort(s.seconds),
      hours: s.hours,
      tip: [
        { label: tx("ov.sites.visits"), value: `${tn("common.nTimes", s.visits)} · ${tn("common.nPages", s.pages)}` },
        { label: tx("common.category"), value: known ? webCatName(cid) : tx("cat.uncategorized") },
        { label: tx("apps.col.domain"), value: s.site.domain },
      ],
    };
  });
});
/** F has something to show: it gets the room of two rows */
const sitesTall = computed(() => webEnabled.value && (!d.value || siteItems.value.length > 0));
// the borders of the default cards move without a new size of the page
watch([rowsStyle, layout, sitesTall], () => requestAnimationFrame(() => requestAnimationFrame(board.measure)), { flush: "post" });
const siteById = computed(() => new Map((web.value?.sites ?? []).map((s) => [s.site.id, s.site])));
const siteFoot = computed(() => {
  const sites = web.value?.sites ?? [];
  const top = sites[0];
  if (!top) return { foot: "", sub: "" };
  const tot = sum(sites.map((s) => s.seconds));
  const ws = web.value?.summary;
  return {
    foot: tx("ov.sites.most", { name: siteLabel(top.site), p: pctOf(top.seconds, tot) }),
    sub: web.value?.fallback ? tn("ov.sites.last7", sites.length) : ws ? `${tn("common.nSites", ws.sites)} · ${tn("common.nPages", ws.pages)}` : "",
  };
});
const siteDesc = computed(() => {
  if (!webEnabled.value) return tx("ov.sites.off");
  if (web.value?.fallback) return tx("ov.sites.desc.last7", { period: words.value.nounIn });
  return tx("ov.sites.desc", { period: words.value.noun });
});
function openSite(id: string | number) {
  router.push(id === REST_ID ? `/apps?tab=sites&${periodLink.value}` : `/site/${id}`);
}
function siteIdMenu(p: { id: string | number; event: MouseEvent }) {
  const s = siteById.value.get(Number(p.id));
  if (s) siteMenu(p.event, s, router, reload);
}

// ------------------------------------------------------------------ N · 应用走势 · 近 8 周 (bump)
const bump = computed(() => {
  const b = d.value;
  if (!b) return { lanes: [] as BumpLane[], windows: [] as string[], ticks: [] as string[], live: false, mover: "" };
  const week = r.value.mode === "week";
  const ends = Array.from({ length: 8 }, (_, k) => (week ? sd(r.value.start, -7 * (7 - k)) : sd(r.value.refDay, -7 * (7 - k))));
  let wins = ends.map((e) => (week ? { s: e, e: sd(e, 6) } : { s: sd(e, -6), e }));
  if (isRange.value) {
    // the range in 8 equal slices (one per day when shorter than 8 days), each ending at the slice end
    const n = rlen.value;
    const k = Math.max(1, Math.ceil(n / 8));
    const cnt = Math.min(8, Math.ceil(n / k));
    wins = Array.from({ length: cnt }, (_, i) => {
      const e = sd(r.value.refDay, -k * (cnt - 1 - i));
      return { s: sd(e, -(k - 1)), e };
    });
  }
  const W8 = wins.length;
  const idx = (day: string) => Math.round((parseYmd(day).getTime() - parseYmd(b.trendStart).getTime()) / 86400000);
  const secs = b.trends.map((t) => wins.map((w) => {
    let s = 0;
    for (let i = Math.max(0, idx(w.s)); i <= Math.min(t.series.length - 1, idx(w.e)); i++) s += t.series[i] ?? 0;
    return s;
  }));
  const ranks = b.trends.map(() => new Array<number | null>(W8).fill(null));
  for (let k = 0; k < W8; k++) {
    const order = b.trends.map((_, i) => i).filter((i) => secs[i][k] >= 60).sort((a, c) => secs[c][k] - secs[a][k]);
    order.forEach((i, rank) => (ranks[i][k] = rank + 1));
  }
  const cand = b.trends
    .map((t, i) => ({ t, i, best: Math.min(...ranks[i].map((x) => x ?? 99)) }))
    .filter((x) => x.best <= 5)
    .sort((a, c) => (ranks[a.i][W8 - 1] ?? 99) - (ranks[c.i][W8 - 1] ?? 99) || a.best - c.best)
    .slice(0, 7);
  const lanes: BumpLane[] = cand.map(({ t, i }) => ({ id: t.app.id, name: displayName(t.app), icon: t.app.iconFile ?? "", color: colorOfApp(t.app), ranks: ranks[i], secs: secs[i] }));
  const place = (n: number) => (n > 6 ? "6+" : tx("ov.trend.rankShort", { n }));
  let mover = "";
  let bestGain = 2;
  for (const l of lanes) {
    const first = l.ranks.find((x) => x != null) ?? null;
    const last = l.ranks[W8 - 1];
    if (first == null || last == null) continue;
    const gain = Math.min(first, 7) - Math.min(last, 7);
    if (Math.abs(gain) > bestGain) {
      bestGain = Math.abs(gain);
      mover = `${l.name} ${place(first)} → ${place(last)}`;
    }
  }
  const live = r.value.live && week;
  return {
    lanes,
    windows: wins.map((w) => (w.s === w.e ? md(w.s) : dateRange(w.s, w.e, "plain"))),
    ticks: wins.map((w, k) => (live && k === W8 - 1 ? tx("period.name.thisWeek") : week ? shortDay(w.s) : shortDay(w.e))),
    live,
    mover,
  };
});
const bumpDesc = computed(() =>
  isRange.value ? tn("ov.trend.desc.range", rlen.value, { k: bump.value.windows.length }) : tx(isWeek.value ? "ov.trend.desc.week" : "ov.trend.desc.day"),
);

// ------------------------------------------------------------------ interactions
const periodLink = computed(() =>
  period.value === "month" || period.value === "year"
    ? `p=${period.value}&d=${ymd(anchor.value)}`
    : isRange.value ? `p=custom&s=${r.value.start}&e=${r.value.end}` : `p=${r.value.mode}${r.value.anchor !== r.value.today ? `&d=${r.value.anchor}` : ""}`,
);
function pickDay(date: string | undefined) {
  if (!date || date > r.value.today) return;
  period.value = "day";
  anchor.value = parseYmd(date);
  endD.value = null;
}
function onAppMenu(app: App, ev: MouseEvent) {
  appMenu(ev, app, router, reload);
}
const pointer = { x: 0, y: 0 };
function trackPointer(e: PointerEvent) {
  pointer.x = e.clientX;
  pointer.y = e.clientY;
}
const pop = ref({ open: false, date: "", hour: null as number | null, x: 0, y: 0, anchor: null as PopAnchor });
function openHour(date: string, hour: number, popAnchor: PopAnchor = null) {
  pop.value = { open: false, date, hour, x: pointer.x, y: pointer.y, anchor: popAnchor };
  requestAnimationFrame(() => (pop.value.open = true));
}
</script>

<template>
  <div class="ov-root" @pointerdown.capture="trackPointer">
    <Teleport to="#tb-title" defer>
      <IconButton v-if="vw >= 960" icon="grid" size="sm" :active="!!panel" :title="tx('ov.edit')" @click="panel = panel ? null : 'add'" />
      <span class="tb-t" :title="topTitle">{{ topTitle }}</span>
      <span v-if="emptyLive" class="tb-hint">{{ tx("ov.few") }} · <button type="button" class="link" @click="goYesterday">{{ tx("ov.seeYesterday") }}</button></span>
    </Teleport>
    <Teleport to="#tb-period" defer>
      <PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="endD" :periods="PERIODS" hotkeys size="sm" />
    </Teleport>

    <div ref="rowEl" class="ov-main">
    <div ref="scrEl" class="scr" :class="{ free: free || panel }">
    <div ref="ovEl" class="ov" :class="[layout, { dim, compact, free, editing: !!panel, held: !!board.held.value, flat: !sitesTall }]" :style="[free ? { height: `${board.height.value}px` } : rowsStyle, { minWidth: panel ? `${board.least.value}px` : '' }]" @contextmenu="boardMenu" @pointerenter="board.measure" @pointerdown="grab">
      <!-- A · 屏幕时间 -->
      <BCard v-if="board.isShown('a')" v-bind="place('a')" class="ca" :title="tx('ov.screen.title')" :description="has('a') ? aDesc : ''">
        <template #meta>
          <span class="tot tnum">{{ has("a") ? durShort(aStats.total) : "—" }}</span>
          <DeltaBadge v-if="aDelta" v-bind="aDelta" />
          <span v-if="has('a') && !hourlyA && aStats.avg > 0" class="avg tnum" :title="tx('ov.screen.recorded', { n: aStats.rec, all: aStats.n })">{{ tx("apps.avg", { dur: durShort(aStats.avg) }) }}</span>
        </template>
        <template #right>
          <CardRange :options="aShownOptions" :value="aKey" :custom="aRange === 'custom' ? aCustom : null" @pick="pickA" @custom="pickACustom" />
        </template>
        <template v-if="has('a') && aBars?.layers.length" #footer>
          <span class="lgs">
            <span v-for="l in aBars.layers" :key="l.id" class="lg" :title="`${l.name} ${durShort(l.total)}`"><i :style="{ background: l.color }" /><span class="truncate">{{ l.name }}</span></span>
          </span>
        </template>
        <Skeleton v-if="!has('a') || !aBars" height="100%" :radius="6" />
        <Fill v-else v-slot="{ h }">
          <ScreenChart
            :class="{ old: aCats?.key !== aSpan.key }"
            :hourly="aBars.unit === 'hour'"
            :labels="aBars.labels"
            :layers="aBars.layers"
            :avg="aBars.unit === 'day' ? aStats.avg : 0"
            :shade="aBars.shade"
            :strip="aStrip"
            :strip-tip="stripTip"
            :callout="(i: number) => screenCallout(i, h)"
            :height="h"
            :empty-text="aRange === 'p' ? noneText : tx('common.noRecords')"
            @pick="onScreenPick"
          />
        </Fill>
      </BCard>

      <!-- I · 洞察 -->
      <BCard v-if="board.isShown('i')" v-bind="place('i')" class="ci" :title="tx('ov.insights')">
        <template #right>
          <span class="ins-basis">{{ insight?.basis ?? "" }}</span>
        </template>
        <InsightBlock :result="insight" :fallback="insFallback" :empty-text="isWeek && !isRange ? tx('ov.insights.noneWeek') : tx('ov.insights.none', { period: words.nounIn })" @open="(to: string) => router.push(to)" @limit="(n: number) => (insLimit = n)" />
      </BCard>

      <!-- B · 分类 -->
      <BCard v-if="board.isShown('b')" v-bind="place('b')" class="cb" :title="tx('nav.categories')">
        <template #right>
          <span v-if="has('b')" class="ins-basis">{{ catNote }}</span>
        </template>
        <Skeleton v-if="!has('b')" height="100%" :radius="6" />
        <CategoryStrip
          v-else
          :cats="d?.catTotals ?? []"
          :apps="d?.apps ?? []"
          :share="d?.siteShare ?? null"
          :windows="d?.windowShare ?? null"
          :norm="catNorm"
          :defs="catDefs"
          :label="catLabel"
          :week="isWeek"
          :base="catRef"
          :days="isRange ? rlen : 0"
          :live="r.live"
          :empty-text="noneText"
          @open="(to: string) => router.push(to)"
        />
      </BCard>

      <!-- E · 时段热力 -->
      <HeatCard v-if="board.isShown('e')" v-bind="place('e')" class="ce" :roomy="free" :r="r" :page-period="period" :web-enabled="webEnabled" :tick="state.tick" @hour="onHeatHour" @open="(to: string) => router.push(to)" @menu="onHeatMenu" @need="(v: number) => (heatNeed = v)" />

      <!-- F · 网站 -->
      <BCard v-if="board.isShown('f')" v-bind="place('f')" class="cf" :title="tx('common.sites')" :description="siteDesc" :foot="siteFoot.foot" :foot-sub="siteFoot.sub">
        <template v-if="webEnabled" #right>
          <button type="button" class="more" @click="router.push(`/apps?tab=sites&${periodLink}`)">{{ tx("common.all") }}<Icon name="right" :size="11" /></button>
        </template>
        <Skeleton v-if="!has('f')" height="100%" :radius="6" />
        <div v-else-if="!webEnabled" class="none">{{ tx("ov.sites.turnOn") }}</div>
        <Fill v-else v-slot="{ h }">
          <TreemapChart :items="siteItems" :height="h" :min-label-area="3584" :rest-label="(n: number) => tn('ov.sites.others', n)" :empty-text="tx('ov.sites.none')" @select="openSite" @menu="siteIdMenu" />
        </Fill>
      </BCard>

      <!-- D · 应用排行 (+ 什么时候用的 when the list is short, §9.6) -->
      <ShrinkStack v-if="board.isShown('d')" v-bind="place('d')" class="cd" :need="has('d') && rankShown ? rankNeed(rankShown) : null" :need-max="rankNeedMax(rankShown)" :comp-need="lanesNeed(lanes.length)" :on="has('d') && lanes.length >= 2">
        <BCard :title="tx('ov.rank.title')" :description="tx('ov.rank.desc', { ref: prevWord })">
          <template #right>
            <button type="button" class="more" @click="router.push(`/apps?tab=apps&${periodLink}`)">{{ tx("common.all") }}<Icon name="right" :size="11" /></button>
          </template>
          <Skeleton v-if="!has('d')" height="100%" :radius="6" />
          <Fill v-else>
            <AppRank :roomy="free" :rows="rankRows" :total="total" :prev-label="prevLabel" :app-count="appCount" :show-delta="vw >= 1200" :empty-text="noneText" @select="openAppId" @menu="appIdMenu" />
          </Fill>
        </BCard>
        <template #companion>
          <BCard class="cl" :title="tx('ov.when.title')" :description="laneDesc">
            <AppLanes :lanes="lanes" :ticks="laneAxis.ticks" :slot-names="laneAxis.names" :future="laneAxis.future" :full="laneAxis.full" @select="openAppId" />
          </BCard>
        </template>
      </ShrinkStack>

      <!-- N · 应用走势 · 近 8 周 -->
      <BCard v-if="board.isShown('n')" v-bind="place('n')" class="cn" :title="tx(isRange ? 'ov.trend.title' : 'ov.trend.title8')" :description="bumpDesc" :foot="bump.mover" :foot-sub="bump.mover ? tx('ov.trend.mover') : ''">
        <Skeleton v-if="!has('n')" height="100%" :radius="6" />
        <Fill v-else>
          <AppBump :lanes="bump.lanes" :windows="bump.windows" :ticks="bump.ticks" :live="bump.live" @select="openAppId" />
        </Fill>
      </BCard>

      <!-- T · 时间线 -->
      <TimelineCard v-if="board.isShown('t')" v-bind="place('t')" class="ct" :r="r" :color="colorOfApp" />

      <RecipeCard v-for="c in board.cards.value" :key="c.id" v-bind="place(c.id)" :recipe="c.recipe" :page="r" @open="(to: string) => router.push(to)" @change="(x) => board.edit(c.id, x)" />

      <BoardFrames :board="board" :name="cardName" />
    </div>
    </div>
    <BoardPanel v-if="panel" :board="board" :page="r" :web="webEnabled" :name="cardName" />
    </div>

    <HourPopover v-model:open="pop.open" :date="pop.date || r.anchor" :hour="pop.hour" :x="pop.x" :y="pop.y" :anchor="pop.anchor" @menu="onAppMenu" />
    <SiteHourPopover v-model:open="sitePop.open" :hour="sitePop.hour" :x="sitePop.x" :y="sitePop.y" :anchor="sitePop.anchor" @changed="reload" />
  </div>
</template>

<style scoped>
.ov-root {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background: var(--background);
}
.ov {
  max-width: var(--page-max);
  margin: 0 auto;
  height: 100%;
  min-height: 0;
  padding: 12px;
  box-sizing: border-box;
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(12, minmax(0, 1fr));
  /* the rows come from rowsStyle: the timeline has a fixed height, 时段热力 with many rows gets more */
  grid-template-areas:
    "a a a a a i i i i b b b"
    "e e e e e f f f f d d d"
    "n n n n n f f f f d d d"
    "t t t t t t t t t t t t";
  transition: opacity 0.15s;
}
.ov.narrow {
  grid-template-areas:
    "a a a a a i i i i b b b"
    "e e e e e e f f f d d d"
    "n n n n n n f f f d d d"
    "t t t t t t t t t t t t";
}
.ov.flat {
  grid-template-areas:
    "a a a a a i i i i b b b"
    "e e e e e f f f f d d d"
    "n n n n n n n n n d d d"
    "t t t t t t t t t t t t";
}
.ov.flat.narrow {
  grid-template-areas:
    "a a a a a i i i i b b b"
    "e e e e e e f f f d d d"
    "n n n n n n n n n d d d"
    "t t t t t t t t t t t t";
}
/* two rows of treemap are more than it needs here */
.ov.wide {
  grid-template-areas:
    "a a a a a i i i i b b b"
    "f f f f f e e e e d d d"
    "n n n n n n n n n d d d"
    "t t t t t t t t t t t t";
}
/* built by the user: placed by board.ts, may be higher than the window */
.ov-main {
  flex: 1;
  min-height: 0;
  display: flex;
}
.scr {
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.ov {
  position: relative;
}
.ov :deep(.bc-h) {
  cursor: grab;
}
.scr.free {
  overflow: auto;
}
.ov.free {
  display: block;
  padding: 0;
}
.ov.free > [data-card] {
  position: absolute;
}
.ov.free:not(.held) > [data-card] {
  transition: left 0.16s, top 0.16s, width 0.16s, height 0.16s;
}
/* its place belongs to the controls of the frame */
.ov.editing :deep(.bc-r) {
  visibility: hidden;
}
.ov.dim {
  opacity: 0.55;
}
.ca { grid-area: a; }
.ci { grid-area: i; }
.cb { grid-area: b; }
.cd { grid-area: d; }
.ce { grid-area: e; }
.cf { grid-area: f; }
.cn { grid-area: n; }
.ct { grid-area: t; }
.ov.compact > :not(.ca) :deep(.bc-h p) {
  display: none;
}

/* ---------------- top bar title ---------------- */
.tb-t {
  font-size: 12px;
  font-weight: 500;
  color: var(--muted-foreground);
  white-space: nowrap;
}
/* narrow windows: PeriodNav's label already shows the date, so the left title would repeat it */
@media (max-width: 1199px) {
  .tb-t {
    display: none;
  }
}
@media (max-width: 1439px) {
  html:not(:lang(zh)) .tb-t {
    display: none;
  }
}
.tb-hint {
  margin-left: 8px;
  font-size: 11px;
  color: var(--muted-foreground);
  white-space: nowrap;
}

/* ---------------- A header ---------------- */
.tot {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  line-height: 18px;
  letter-spacing: -0.02em;
  white-space: nowrap;
}
.avg {
  font-size: 11px;
  color: var(--muted-foreground);
  white-space: nowrap;
}
.narrow .avg {
  display: none;
}
.seg {
  display: inline-flex;
  height: 22px;
  padding: 2px;
  gap: 1px;
  box-sizing: border-box;
  border-radius: 6px;
  background: var(--muted);
}
.seg button {
  all: unset;
  padding: 0 7px;
  font-size: 11px;
  line-height: 18px;
  border-radius: 4px;
  color: var(--muted-foreground);
  cursor: pointer;
  white-space: nowrap;
}
.seg button:hover {
  color: var(--foreground);
}
.seg button.on {
  background: var(--card);
  color: var(--foreground);
  font-weight: 500;
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.08);
}

/* ---------------- A: the legend, one line; the longest names shrink first (grid tracks grow evenly to their content) ---------------- */
.lgs {
  flex: 1;
  min-width: 0;
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(0, max-content);
  justify-content: start;
  gap: 12px;
}
.compact .lgs {
  gap: 8px;
}
.lg {
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.lg i {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
}
/* bars of the range before while the picked one loads, like .ov.dim */
.old {
  opacity: 0.55;
  transition: opacity 0.1s 0.15s;
}
/* the tooltip has up to 8 rows: it may cover the legend */
.ca :deep(.fill) {
  overflow: visible;
}

/* ---------------- I 洞察 ---------------- */
.ins-basis {
  font-size: 11px;
  line-height: 17px;
  color: var(--muted-foreground);
  white-space: nowrap;
}
.ci :deep(.bc-b) {
  padding-bottom: 10px;
}

.cb :deep(.bc-b) {
  padding-bottom: 8px;
}

/* ---------------- misc ---------------- */
.more {
  all: unset;
  display: inline-flex;
  align-items: center;
  gap: 1px;
  height: 20px;
  padding: 0 6px;
  border: 1px solid var(--card-border);
  border-radius: 5px;
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  color: var(--foreground);
}
.more:hover {
  background: var(--muted);
}
.none {
  flex: 1;
  display: grid;
  place-items: center;
  text-align: center;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.link {
  all: unset;
  cursor: pointer;
  color: var(--primary-text);
}
.link:hover {
  text-decoration: underline;
}
</style>
