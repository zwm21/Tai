# 03 — Auto insights ("洞察")

Owner of the code described here: **page-overview** (`components/overview/insightRules.ts`,
`components/overview/insightData.ts`, `components/overview/InsightCard.vue`, `components/overview/InsightList.vue`).
Other pages (Apps, Web, AppDetail) **import** these files and must not edit them. All data comes from the fixed
contracts `lib/insights.ts` and `lib/api.ts`; nothing else is invented. All copy is Simplified Chinese.

---------------------------------------------------------------------------------------------------------------

## 1. Concepts

- An **insight** is a short auto-generated observation rendered as a small card: tone-tinted icon, title,
  optional big value, one-sentence detail, optional click-through route.
- **Rules** are pure functions `(input) => InsightCard | null`. Each rule self-gates with thresholds and
  returns `null` when it has nothing worth saying. Every rule MUST tolerate empty arrays / `null` fields
  (backend command missing, no data yet) and return `null` instead of throwing.
- **Score** (0–100) ranks cards. Each rule defines its own formula below; final score is clamped to `[0,100]`
  and rounded. Ties: rule order in `APP_RULES`/`WEB_RULES` (the order of this document).
- **Range kind**: `'day'` (anchored day, normally today) or `'week'` (Monday-based week containing the anchor).
  Insights describe the anchor period; when the anchor is the current day/week they compare **same elapsed
  period** (今天到此刻 vs 昨天到同一时刻).
- **refDay** = last day that has data: `day` → the anchor day; `week` → `min(today, weekEnd)`. All "trailing"
  windows (近 28 天 etc.) end at refDay, so a past period never peeks into the future.
- **isCurrent** = refDay is today. `now` = real `new Date()` if isCurrent, else `refDay 23:59:59`.
  `H = now.getHours()`, `frac = now.getMinutes() / 60` (for past periods H = 23, frac = 1).

### Shared helpers (implement privately in insightRules.ts; keep the module pure — no imports of
`lib/api.ts` values, `lib/store.ts`, `lib/actions.ts`, `@tauri-apps/*`; type-only imports are fine;
`lib/time.ts` is pure and may be imported)

```ts
import { dur, addDays, parseYmd, ymd, weekStart } from "../../lib/time";
const appName = (a: App) => a.alias || a.description || a.name;          // same as actions.displayName
const siteLabel = (s: WebSite) => s.alias || s.title || s.domain;          // same as actions.siteName
const hh = (h: number) => `${h}:00`;                                       // 9 -> "9:00"
const span = (s: number, e: number) => `${s}:00–${e}:00`;                  // en dash, e exclusive
const signedPct = (p: number) => `${p > 0 ? "+" : ""}${p}%`;               // "+32%" / "-18%"
const pct = (a: number, b: number) => Math.round(((a - b) / b) * 100);     // only call with b > 0
const share = (a: number, b: number) => (b > 0 ? a / b : 0);               // 0..1
const p100 = (x: number) => Math.round(x * 100);                           // share -> integer percent
const clip = (s: string, n = 22) => (s.length > n ? s.slice(0, n - 1) + "…" : s);
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
const median = (xs: number[]) => { const s = [...xs].sort((a, b) => a - b); const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const clamp = (x: number, a = 0, b = 100) => Math.min(b, Math.max(a, x));
const WEEK = ["周一","周二","周三","周四","周五","周六","周日"];            // index = PunchCell.weekday
const dowOf = (date: string) => (parseYmd(date).getDay() + 6) % 7;          // 0 = Monday
```

Durations in `value` use `dur(sec, true)` ("3h 20m", "45m"); durations inside `detail` use `dur(sec)`
("3小时 20分", "45分钟"). Percent values are integers. Hours are local 0–23.

### System-process filter (streak / riser / faller / top-share rules skip these; compare lowercase
`app.name` with any trailing `.exe` removed)

```ts
const SYSTEM_PROCESSES = new Set(["explorer","searchhost","searchapp","shellexperiencehost",
  "startmenuexperiencehost","applicationframehost","textinputhost","lockapp","dwm","taskmgr",
  "systemsettings","tai","rundll32","consent","sihost","ctfmon"]);
const isSystem = (a: App) => SYSTEM_PROCESSES.has(a.name.toLowerCase().replace(/\.exe$/, ""));
```

---------------------------------------------------------------------------------------------------------------

## 2. Data fetching — `components/overview/insightData.ts` (impure, owned by page-overview)

```ts
import { api, type AppUsage, type Bucket, type Category, type CategoryTotal, type SiteUsage, type WebSummary } from "../../lib/api";
import { insights, type AppCompare, type AppStreak, type DayRhythm, type DurationBucket, type FocusBlock,
         type NewApp, type PunchCell, type TopPage, type WebCoverage, type WebHour } from "../../lib/insights";
import { state } from "../../lib/store";
import type { InsightInput, AppInsightInput, RangeKind } from "./insightRules";

export type InsightScopeFilter = "all" | "app" | "web";
export function fetchInsightInput(kind: RangeKind,
  opts?: { anchor?: Date; scope?: InsightScopeFilter }): Promise<InsightInput>;
export function fetchAppInsightInput(appId: number, opts?: { anchor?: Date }): Promise<AppInsightInput>;
```

### 2.1 Date math (all strings `yyyy-MM-dd` via `ymd`)

| name | day | week |
|---|---|---|
| `range` | `{refDay, refDay}` | `{Mon, Sun}` of anchor week |
| `refDay` | anchor | `min(today, Sun)` |
| `prevRange` | `{refDay-1, refDay-1}` | `{Mon-7, Sun-7}` |
| `prevSameEnd` (end of comparable previous span) | `refDay-1` | `refDay-7` |
| compare cur / prev (`periodCompare`) | `[refDay-6, refDay]` / `[refDay-13, refDay-7]` | `[Mon, refDay]` / `[Mon-7, refDay-7]` |
| `compareLabel` | `"前 7 天"` | `"上周同期"` |
| `prevLabel` (for site riser, vs-prev) | `"昨天"` | `"上周同期"` |
| `periodLabel` (copy) | isCurrent ? `"今天"` : `"当天"` | isCurrent ? `"本周"` : `"这一周"` |

### 2.2 Calls — fired together with `Promise.allSettled` (a rejected call yields the empty default, so a
missing backend command never blanks the whole panel). Skip the calls of an excluded scope
(`scope: "app"` → skip web calls; `scope: "web"` → skip app calls **except** `hourly` and `daily28`, which
web rules need for app peak/total).

| field | call | default | kinds |
|---|---|---|---|
| `hourly` | `api.appSeries("hour", refDay, refDay)` → `.map(b => b.seconds)` (24) | `[]` | both |
| `prevHourly` | `api.appSeries("hour", D, D)` with D = day ? `refDay-1` : `refDay-7` → seconds (24) | `[]` | both |
| `punch` | `insights.punchcard(range.start, refDay)` (168) | `[]` | week only (day → `[]`, no call) |
| `daily28` | `api.appSeries("day", refDay-27, refDay)` (28 buckets, `time` = `yyyy-MM-dd 00:00:00`) | `[]` | both |
| `rhythm28` | `insights.dailyRhythm(refDay-27, refDay)` (28) | `[]` | both |
| `profile28` | `insights.hourProfile(refDay-28, refDay-1)` (24 avg seconds) | `[]` | both |
| `focusBlocks` | `insights.focusBlocks(range.start, refDay)` | `[]` | both |
| `compare` | `insights.periodCompare(cur.start, cur.end, prev.start, prev.end, 12)` | `[]` | both |
| `apps` | `api.appUsage(range.start, refDay, 10)` | `[]` | both |
| `categoryTotals` | `api.categoryTotals(range.start, refDay)` | `[]` | both |
| `newApps` | `insights.newApps(ymd(weekStart(refDay)), refDay)` | `[]` | both |
| `streaks` | `insights.topStreaks(8)` — only if isCurrent, else no call | `[]` | both |
| `webSummary` | `api.webSummary(range.start, refDay, prevRange.start, prevSameEnd)` | `null` | both |
| `sites` | `api.siteUsage(range.start, refDay, 30)` | `[]` | both |
| `prevSites` | `api.siteUsage(prevRange.start, prevSameEnd, 50)` | `[]` | both |
| `coverage` | `insights.webCoverage(range.start, refDay)` | `null` | both |
| `histogram` | `insights.webDurationHistogram(range.start, refDay)` (7 buckets) | `[]` | both |
| `topPages` | `insights.topPages(range.start, refDay, 200)` | `[]` | both |
| `webHours` | `insights.webHours(range.start, refDay)` (24) | `[]` | both |

Non-call fields: `categories = state.categories`, `webEnabled = state.config?.General.IsWebEnabled ?? true`,
plus the date fields of §2.1. If `webEnabled` is false skip all web calls **except** `coverage`
(the coverage rule warns that web tracking is off).

`fetchAppInsightInput(appId, {anchor})` (refDay = anchor or today, 28-day window `w = [refDay-27, refDay]`):

| field | call |
|---|---|
| `app` | `api.app(appId)` |
| `streak` | `insights.appStreak(appId)` |
| `profile` | `insights.hourProfile(w.start, refDay, appId)` |
| `daily14` | `api.appSeries("day", refDay-13, refDay, appId)` |
| `categoryTotals` | `api.categoryTotals(w.start, refDay)` |
| `categoryApps` | `insights.categoryApps(w.start, refDay, 50)` |
| `categories` | `state.categories` |

Refresh: pages re-fetch on `[kind, anchor]` change and on `state.tick`, but throttle tick-driven refetches to
at most once per 60 s (keep a `lastFetch` timestamp in the page). Keep the previous cards visible while
refetching (no skeleton flash after the first load).

---------------------------------------------------------------------------------------------------------------

## 3. Types — `components/overview/insightRules.ts` (pure)

```ts
import type { App, AppUsage, Bucket, Category, CategoryTotal, SiteUsage, WebSite, WebSummary } from "../../lib/api";
import type { AppCompare, AppStreak, CategoryAppLink, DayRhythm, DurationBucket, FocusBlock, NewApp,
              PunchCell, TopPage, WebCoverage, WebHour } from "../../lib/insights";

export type RangeKind = "day" | "week";
export type InsightTone = "positive" | "neutral" | "warning";
export type InsightScope = "app" | "web";
/** Names that already exist in components/Icon.vue (do not depend on new glyphs). */
export type InsightIcon = "zap" | "trend" | "clock" | "pause" | "moon" | "sun" | "grid" | "layers" | "folder"
  | "plus" | "calendar" | "app" | "globe" | "eye" | "list" | "link" | "monitor" | "chart" | "info" | "check";

export type InsightId =
  | "app.peakHour" | "app.vsPrev" | "app.vsTypical" | "app.longestFocus" | "app.noBreak" | "app.lateNight"
  | "app.firstStart" | "app.lastEnd" | "app.weekendBalance" | "app.categoryTop" | "app.uncategorized"
  | "app.newApps" | "app.streak" | "app.riser" | "app.faller" | "app.topShare"
  | "web.coverage" | "web.deepRead" | "web.skimming" | "web.countVsTime" | "web.share" | "web.siteRiser"
  | "web.peakHour"
  | "detail.streak" | "detail.typicalHours" | "detail.categoryShare" | "detail.trend";

export interface InsightCard {
  id: InsightId;
  tone: InsightTone;
  icon: InsightIcon;
  title: string;            // ≤ 6 汉字, e.g. "高峰时段"
  value?: string;           // short big figure: "14:00", "+32%", "3h 20m", "5 天"
  detail: string;           // one sentence, ≤ ~44 汉字, rendered with 2-line clamp
  route?: string;           // vue-router path WITHOUT '#', e.g. "/app/12", "/categories/app/3", "/settings"
  actionLabel?: string;     // optional link text shown bottom-right, e.g. "去分类"
  /** Optional entity avatar shown instead of the glyph icon (AppIcon / favicon). */
  media?: { kind: "app" | "site"; iconFile: string };
  /** Value colouring hint: up/down arrows tint (down uses coral only for warnings, else muted). */
  trend?: "up" | "down";
  score: number;            // 0..100 after clamp+round
  scope: InsightScope;
  group: string;            // diversity bucket, see §6
}

export interface DateSpan { start: string; end: string }

export interface InsightInput {
  kind: RangeKind;
  isCurrent: boolean;
  now: Date;
  refDay: string;
  range: DateSpan;
  prevRange: DateSpan;
  prevSameEnd: string;
  compareLabel: string;
  prevLabel: string;
  periodLabel: string;
  // apps
  hourly: number[];
  prevHourly: number[];
  punch: PunchCell[];
  daily28: Bucket[];
  rhythm28: DayRhythm[];
  profile28: number[];
  focusBlocks: FocusBlock[];
  compare: AppCompare[];
  apps: AppUsage[];
  categoryTotals: CategoryTotal[];
  categories: Category[];
  newApps: NewApp[];
  streaks: AppStreak[];
  // web
  webEnabled: boolean;
  webSummary: WebSummary | null;
  sites: SiteUsage[];
  prevSites: SiteUsage[];
  coverage: WebCoverage | null;
  histogram: DurationBucket[];
  topPages: TopPage[];
  webHours: WebHour[];
}

export interface AppInsightInput {
  refDay: string;
  app: App | null;
  streak: AppStreak | null;
  profile: number[];
  daily14: Bucket[];
  categoryTotals: CategoryTotal[];
  categoryApps: CategoryAppLink[];
  categories: Category[];
}

export type InsightPlacement = "overview" | "apps" | "web";

/** All candidate cards (unsorted rules applied, nulls dropped), sorted by score desc. */
export function buildInsights(input: InsightInput): InsightCard[];
/** Picks the cards for one placement from buildInsights() output (rules in §6). */
export function selectInsights(cards: InsightCard[], placement: InsightPlacement): InsightCard[];
/** Per-app cards for AppDetail, sorted, max 3. */
export function buildAppInsights(input: AppInsightInput): InsightCard[];
/** Empty input factory (used as allSettled defaults and for first render). */
export function emptyInsightInput(kind: RangeKind): InsightInput;
```

Implementation shape:

```ts
type Rule = (i: InsightInput, d: Derived) => InsightCard | null;
const APP_RULES: Rule[] = [peakHour, vsPrev, vsTypical, longestFocus, noBreak, lateNight, firstStart, lastEnd,
  weekendBalance, categoryTop, uncategorized, newApps, streak, riser, faller, topShare];
const WEB_RULES: Rule[] = [coverage, deepRead, skimming, countVsTime, webShare, siteRiser, webPeakHour];
export function buildInsights(i: InsightInput) {
  const d = derive(i);                          // computed once, see below
  const web = i.webEnabled ? WEB_RULES : [coverage];
  return [...APP_RULES, ...web].map((r, k) => ({ c: safe(r, i, d), k }))   // safe(): try/catch -> null
    .filter((x) => x.c).sort((a, b) => b.c!.score - a.c!.score || a.k - b.k).map((x) => x.c!);
}
```

`Derived` (computed once in `derive(i)`):

- `dayKey(b) = b.time.slice(0, 10)`.
- `appTotal` = sum of `daily28` seconds where `range.start <= dayKey <= refDay`.
- `hourTotals[24]`: day → `hourly`; week → for h: `sum(punch.filter(c => c.hour === h).seconds)`.
- `appPeakHour` = argmax(hourTotals) (−1 if all zero).
- `elapsedSec` (seconds elapsed in the current hour) = isCurrent ? `now.getMinutes()*60 + now.getSeconds()` : 3600.

---------------------------------------------------------------------------------------------------------------

## 4. Rule catalogue (23 period rules)

Format: **id** · title · icon · tone · scope · group · route. Then Trigger / Score / Copy. `{x}` = placeholder.
"day:" / "week:" give kind-specific behaviour; unspecified means same for both.

### App rules

**A1 `app.peakHour`** · 高峰时段 · `zap` · neutral · app · `rhythm` · no route
- Data: `hourTotals`. `h = appPeakHour`, `peak = hourTotals[h]`, `tot = sum(hourTotals)`, `s = share(peak, tot)`.
- Trigger: `tot >= 1800` and `peak >= (day ? 900 : 1800)`.
- Score: `30 + min(20, p100(s) / 2)`.
- value: `hh(h)`.
- day: `"{span(h,h+1)} 最投入，用了 {dur(peak)}，占{periodLabel}的 {p100(s)}%。"`
- week: `"{periodLabel} {span(h,h+1)} 最活跃，累计 {dur(peak)}（{p100(s)}%）。"`

**A2 `app.vsPrev`** · 同期对比 · `trend` · neutral · app · `total` · no route
- day: `cur = sum(hourly[0..H-1]) + hourly[H]`; `prev = sum(prevHourly[0..H-1]) + prevHourly[H] * frac`
  (when !isCurrent: plain sums of all 24).
- week: `cur = appTotal`; `prev = sum(daily28 with Mon-7 <= dayKey <= refDay-8) + partial`, where
  `partial = sum(prevHourly[0..H-1]) + prevHourly[H] * frac` (prevHourly is refDay-7). If
  `Mon-7 < refDay-27` cannot happen (refDay-Mon ≤ 6), so daily28 always covers it.
- Trigger: `prev >= 1800`, `cur >= 600`, `|pct(cur,prev)| >= 15`.
- Score: `35 + min(30, |p| / 2)`. `trend = p > 0 ? "up" : "down"`.
- value: `signedPct(p)`.
- day: `"比昨天同一时段{多|少}用了 {dur(|cur-prev|)}（{periodLabel} {dur(cur)}，昨天此时 {dur(prev)}）。"`
  (!isCurrent: replace `昨天此时` with `前一天`, `同一时段` with `全天`).
- week: `"比上周同期{多|少} {dur(|cur-prev|)}（{periodLabel} {dur(cur)}，上周同期 {dur(prev)}）。"`

**A3 `app.vsTypical`** · 比平时 · `chart` · neutral · app · `total` · no route
- day: `cur` as in A2; `typ = sum(profile28[0..H-1]) + profile28[H] * frac` (needs `profile28.length === 24`).
- week: requires `refDay > Mon` (≥ 1 complete day). `n = days(Mon..refDay-1)`.
  `cur = sum(daily28, Mon..refDay-1)`; `typ = avg over k=1..3 of sum(daily28, Mon-7k..refDay-1-7k)`.
- Trigger: `typ >= 1800`, `|pct(cur,typ)| >= 25`.
- Score: `30 + min(30, |p| / 2)`. trend up/down.
- value: `signedPct(p)`.
- day: `"比你平时这个时候{多|少}用了 {dur(|cur-typ|)}（近 4 周平均到此时 {dur(typ)}）。"`
- week: `"本周前 {n} 天比近 3 周同期平均{多|少} {p}%（{dur(cur)} / {dur(typ)}）。"` (p as absolute)

**A4 `app.longestFocus`** · 最长专注 · `clock` · positive · app · `focus` · `/app/{topApp.id}` if topApp
- Data: `focusBlocks`. Pick max `len = endHour - startHour`, tie → max seconds, tie → latest date.
- Trigger: `len >= 2`.
- Score: `35 + min(25, (len - 2) * 8 + 5)`.
- value: `"{len} 小时"`. media: `{kind:"app", iconFile: topApp.iconFile}` when topApp.
- day: `"{span(s,e)} 连续专注 {len} 小时{topApp ? '，主要在用 ' + appName(topApp) : ''}。"`
- week: `"{WEEK[dowOf(date)]} {span(s,e)} 连续专注 {len} 小时{…same suffix}。"`

**A5 `app.noBreak`** · 该休息了 · `pause` · warning · app · `focus` · no route
- "Saturated hour": `seconds >= 3000`. For the current hour (isCurrent and hour === H, day mode or today's row
  in week mode): saturated if `elapsedSec >= 600 && seconds >= 0.83 * elapsedSec`.
- day: rows = [`hourly`]. week: rows = one 24-array per weekday 0..dowOf(refDay) from `punch`.
- Find the longest run of consecutive saturated hours (`run`, start `s`, end `e = s + run`); `ongoing` = run ends at
  the current hour of today.
- Trigger: `run >= 3`.
- Score: `45 + min(25, (run - 3) * 8) + (ongoing ? 10 : 0)`.
- value: `"{run} 小时"`.
- ongoing: `"已经连续 {run} 小时几乎没停下，起来走走、喝口水吧。"`
- day (not ongoing): `"{span(s,e)} 每小时都用满 50 分钟以上，记得适时休息。"`
- week: `"{WEEK[row]} {span(s,e)} 连续 {run} 小时几乎没有停下。"`

**A6 `app.lateNight`** · 深夜使用 · `moon` · warning · app · `night` · no route
- Data: `rhythm28`. `late(d) = d.lateNightSeconds`. `lateDays28 = count(rhythm28, late >= 900)`.
- day: `x = late(rhythm of refDay)`. Trigger `x >= 900`.
  Score: `50 + min(30, x / 600 * 5)`. value `dur(x, true)`.
  Copy: `"{periodLabel}凌晨 0–5 点仍用了 {dur(x)}{lateDays28 >= 3 ? '，近 4 周已有 ' + lateDays28 + ' 天熬夜' : ''}，注意休息。"`
- week: days of rhythm28 in `[Mon, refDay]` with `late >= 900`: `n`, `sumLate`. Trigger `n >= 2`.
  Score: `50 + min(30, n * 6)`. value `"{n} 天"`.
  Copy: `"{periodLabel}有 {n} 天凌晨还在用电脑，共 {dur(sumLate)}。"`

**A7 `app.firstStart`** · 开工时间 · `sun` · neutral · app · `rhythm` · no route
- Baseline days B = rhythm28 entries with `date < (day ? refDay : Mon)`, `seconds >= 1800`, `firstHour !== null && firstHour >= 5`.
  Require `B.length >= 5`. `base = median(B.firstHour)`.
- day: `f = firstHour of refDay`; require `f !== null && f >= 5`. `diff = f - base`. Trigger `|diff| >= 2`.
- week: `f = mean(firstHour of days in [Mon, refDay] meeting the same filter)` (≥ 2 such days), rounded to 0.5.
  Trigger `|diff| >= 1.5`.
- Score: `25 + min(20, |diff| * 5)`. value `hh(Math.round(f))`.
- day: `"{periodLabel} {Math.round(f)} 点开始用电脑，比平时（{base} 点）{早|晚} {|diff|} 小时。"`
- week: `"{periodLabel}平均 {f} 点开工，比平时（{base} 点）{早|晚} {|diff|} 小时。"`

**A8 `app.lastEnd`** · 收工时间 · `clock` · neutral (warning if displayed end ≥ 23) · app · `rhythm` · no route
- Reference day(s): day → isCurrent ? `refDay-1` : `refDay`; week → days in `[Mon, refDay-1]` (complete days; need ≥ 2).
  Ignore days with `lastHour === null` or `lastHour < 5` (those are late-night-only).
- Baseline: rhythm28 days before the reference day(s), `seconds >= 1800`, `lastHour >= 5`; need ≥ 5. `base = median(lastHour)`.
- `l` = lastHour (day) or mean (week). `diff = l - base`. Trigger `|diff| >= 2` (day) / `>= 1.5` (week).
- Score: `25 + min(20, |diff| * 5) + (l >= 23 ? 10 : 0)`. value: `hh(Math.round(l) + 1)` (end of last active hour).
- day: `"{昨天|当天}最后活跃在 {span(l,l+1)}，比平时{晚|早} {|diff|} 小时收工。"`
- week: `"{periodLabel}平均 {Math.round(l)+1} 点收工，比平时{晚|早} {|diff|} 小时。"`

**A9 `app.weekendBalance`** · 工作日/周末 · `grid` · neutral · app · `balance` · no route
- Days = daily28 with `dayKey < refDay` (27 complete days). Split by `dowOf` (5,6 = weekend), averages include
  zero days. Require `weekendDays >= 4`, `wd + we >= 3600`, `wd > 0`.
- `r = we / wd`. Trigger `|r - 1| >= 0.3`.
- Score: `20 + min(20, |r - 1| * 30) + (kind === "week" ? 10 : 0)`.
- value: `signedPct(Math.round((r - 1) * 100))`.
- Copy: `"近 4 周周末日均 {dur(we)}，比工作日（{dur(wd)}）{多|少} {|Δ|}%。"`

**A10 `app.categoryTop`** · 主导分类 · `layers` · neutral · app · `category` · `/categories/app/{id}`
- `tot = sum(categoryTotals.seconds)`; candidates = `categoryId !== 0`, sorted desc. `top`, `second`.
  Name = `categories.find(id).name`.
- Trigger: `tot >= 3600`, `share(top, tot) >= 0.4`.
- Score: `25 + min(20, (s - 0.4) * 50)`. value: `"{p100(s)}%"`.
- Copy: `"「{name}」占了{periodLabel} {p100(s)}% 的时间（{dur(top)}）{second ? '，其次是「' + name2 + '」' + p2 + '%' : ''}。"`

**A11 `app.uncategorized`** · 未分类 · `folder` · neutral · app · `category` · `/categories`, actionLabel `去分类`
- `u = categoryTotals.find(categoryId === 0)?.seconds ?? 0`, `s = share(u, tot)`.
- Trigger: `u >= 3600`, `s >= 0.3`.
- Score: `20 + min(20, s * 20)`. value `"{p100(s)}%"`.
- Copy: `"{p100(s)}% 的时间（{dur(u)}）来自未分类应用，归类后统计会更准确。"`

**A12 `app.newApps`** · 新应用 · `plus` · neutral · app · `apps` · n === 1 ? `/app/{id}` : `/apps`
- `list = newApps.filter(a => a.seconds >= 300 && !isSystem(a.app))` sorted by seconds desc; `n = list.length`;
  `todayNew = list.filter(a => a.firstSeen === refDay)`.
- Trigger: `n >= 1`.
- Score: `25 + min(15, n * 3) + (kind === "day" && todayNew.length ? 10 : 0)`.
- value `"{n} 个"`. media: first app icon when `n === 1`.
- day & todayNew.length: `"{periodLabel}首次使用 {names(todayNew, 2)}{todayNew.length > 2 ? ' 等 ' + todayNew.length + ' 个应用' : ''}。"`
- else: `"本周新出现 {n} 个应用：{names(list, 3)}{n > 3 ? ' 等' : ''}。"`
  (`names(xs, k)` = first k `appName` joined with `、`.)

**A13 `app.streak`** · 连续使用 · `calendar` · positive · app · `apps` · `/app/{id}`
- Only when isCurrent (input.streaks is `[]` otherwise). Candidates = `streaks.filter(s => !isSystem(s.app) && s.currentStreak >= 3)`.
  Pick max currentStreak, tie → larger `app.totalTime`. `record = currentStreak === longestStreak && currentStreak >= 7`.
- Score: `25 + min(25, currentStreak * 1.5) + (record ? 10 : 0)`.
- value `"{n} 天"`. media app icon.
- Copy: `"已连续 {n} 天使用 {appName}{record ? '，刷新了个人纪录' : '，最长纪录 ' + longest + ' 天'}。"`

**A14 `app.riser`** · 增长最快 · `trend` · neutral · app · `change` · `/app/{id}`
- `c = compare.filter(x => !isSystem(x.app))`; riser = max `current - previous`.
- Trigger: `diff >= (kind === "day" ? 1800 : 1200)`, `current >= 1.5 * previous`.
- Score: `25 + min(25, diff / 600 * 2)`. trend "up". value `"+" + dur(diff, true)`. media app icon.
- Copy: previous > 0 → `"{appName} 比{compareLabel}多用了 {dur(diff)}（{dur(previous)} → {dur(current)}）。"`;
  previous === 0 → `"{appName} 是{compareLabel}没有用过的新面孔，已用 {dur(current)}。"`
  (day-mode `compareLabel` is `前 7 天`; prefix detail with `近 7 天，` in day mode.)

**A15 `app.faller`** · 明显减少 · `trend` · neutral · app · `change` · `/app/{id}`
- faller = min `current - previous` over the same filtered list.
- Trigger: `previous - current >= 1800`, `current <= 0.5 * previous`.
- Score: `22 + min(20, (previous - current) / 600 * 2)`. trend "down". value `"-" + dur(previous - current, true)`.
- Copy: `"{day ? '近 7 天，' : ''}{appName} 比{compareLabel}少用了 {dur(previous-current)}（{dur(previous)} → {dur(current)}）。"`

**A16 `app.topShare`** · 最常用 · `app` · neutral · app · `apps` · `/app/{id}`
- `top = apps.find(u => !isSystem(u.app))`; `s = share(top.seconds, appTotal)`.
- Trigger: `appTotal >= 3600`, `s >= 0.35`.
- Score: `20 + min(20, (s - 0.35) * 60)`. value `"{p100(s)}%"`. media app icon.
- Copy: `"{appName} 占了{periodLabel} {p100(s)}% 的使用时间（{dur(top.seconds)}）。"`

### Web rules (only when `webEnabled`, except W1 which also covers the disabled case)

**W1 `web.coverage`** · 网页覆盖 · `globe` · see below · web · `coverage`
- `b = coverage.browserSeconds`, `w = coverage.webSeconds`, `r = min(1, share(w, b))`. Requires `coverage` and `b >= 1800`.
- `!webEnabled` → warning, score 50, route `/settings`, actionLabel `去开启`, value `dur(b, true)`:
  `"网站统计已关闭，浏览器中的 {dur(b)} 没有细分到网站。"`
- `r < 0.3` → warning, score `55`, route `/settings`, actionLabel `查看设置`, value `"{p100(r)}%"`:
  `"浏览器用了 {dur(b)}，扩展只记录到 {dur(w)}，请检查浏览器扩展是否已安装并连接。"`
- `0.3 <= r < 0.7` → neutral, score `30`, value `"{p100(r)}%"`:
  `"扩展记录了 {p100(r)}% 的浏览器时间，{topBrowser.name} 用了 {dur(topBrowser.seconds)}，部分浏览器可能未装扩展。"`
  (`topBrowser` = `coverage.browsers` max seconds; omit that clause if empty.)
- `r >= 0.7` → positive, score `15`, value `"{p100(r)}%"`:
  `"网页数据覆盖了 {p100(r)}% 的浏览器时间，网站统计可信。"`

**W2 `web.deepRead`** · 深度阅读 · `eye` · positive · web · `webDepth` · `/site/{best.siteId}` if best
- From `histogram`: buckets with `minSec >= 600` → `n = Σcount`, `secs = Σseconds`.
- `best` = topPages with `visits > 0 && seconds / visits >= 600`, max `seconds / visits` (avg ≥ 10 min guarantees at
  least one single visit ≥ 10 min). media `{kind:"site", iconFile: best.siteIcon}`.
- Trigger: `n >= 1`.
- Score: `25 + min(25, n * 4)`. value `"{n} 次"`.
- best: `"有 {n} 次停留超过 10 分钟，最投入的是「{clip(best.title || best.domain)}」（平均 {dur(avg)}/次）。"`
- no best: `"有 {n} 次页面停留超过 10 分钟，共 {dur(secs)}。"`

**W3 `web.skimming`** · 快速浏览 · `list` · warning | positive · web · `webDepth` · `/web`
- `total = Σcount`; `skim = Σcount where maxSec !== null && maxSec <= 30` (buckets `<10s`, `10-30s`); `r = skim / total`.
- Trigger: `total >= 30` and (`r >= 0.6` → warning, or `r <= 0.25` → positive); otherwise null.
- Score: warning `35 + min(20, (r - 0.6) * 50)`; positive `20`. value `"{p100(r)}%"`.
- warning: `"{p100(r)}% 的页面停留不到 30 秒（{skim}/{total} 次），浏览比较碎片化。"`
- positive: `"只有 {p100(r)}% 的访问短于 30 秒，浏览很专注。"`

**W4 `web.countVsTime`** · 次数≠时长 · `link` · neutral · web · `webSites` · `/site/{A.siteId}`
- Aggregate `topPages` by `siteId` → `{siteId, domain, siteIcon, visits, seconds}`. `A` = max visits.
  `B = sites[0]` (max seconds). Name of A: `siteLabel(sites.find(s => s.site.id === A.siteId)?.site)` else `A.domain`.
- Trigger: `A.siteId !== B.site.id`, `A.visits >= 10`, `A.seconds < 0.5 * B.seconds`.
- Score: `30`. value `"{A.visits} 次"`. media site icon of A.
- Copy: `"打开最频繁的是 {nameA}（{A.visits} 次，平均 {dur(A.seconds / A.visits)}），停留最久的却是 {siteLabel(B.site)}（{dur(B.seconds)}）。"`

**W5 `web.share`** · 网页占比 · `monitor` · neutral · web · `webTotal` · `/web`
- `w = webSummary.totalSeconds`, `s = share(w, appTotal)` (clamp ≤ 1).
- Trigger: `appTotal >= 3600`, `w >= 600`.
- Score: `15 + min(20, s * 20)`. value `"{p100(s)}%"`.
- Copy: `"网页浏览占屏幕时间的 {p100(s)}%（{dur(w)}），访问了 {sites} 个网站、{pages} 个页面。"`

**W6 `web.siteRiser`** · 网站升温 · `trend` · neutral · web · `webSites` · `/site/{id}`
- For each `sites` row: `prev = prevSites.find(same id)?.seconds ?? 0`, `diff = seconds - prev`. Pick max diff.
- Trigger: `diff >= 1200`, `seconds >= 1.5 * prev`.
- Score: `25 + min(20, diff / 600 * 2)`. trend up. value `"+" + dur(diff, true)`. media site icon.
- Copy: prev > 0 → `"{siteLabel} 比{prevLabel}多了 {dur(diff)}（{dur(prev)} → {dur(seconds)}）。"`;
  prev === 0 → `"{siteLabel} 是{prevLabel}没有访问过的网站，已停留 {dur(seconds)}。"`

**W7 `web.peakHour`** · 浏览高峰 · `chart` · neutral · web · `webTotal` · no route
- `h` = argmax `webHours.seconds`; `tot = Σseconds`. Trigger: `tot >= 1800`.
- Score: `15 + min(15, share(webHours[h].seconds, tot) * 30)`. value `hh(h)`.
- Copy: `"网页浏览集中在 {span(h,h+1)}，{visits} 次访问、{dur(sec)}{appPeakHour >= 0 && |h - appPeakHour| >= 3 ? '，与电脑使用高峰（' + hh(appPeakHour) + '）错开' : ''}。"`

---------------------------------------------------------------------------------------------------------------

## 5. Per-app rules (AppDetail) — `buildAppInsights(input: AppInsightInput)`

Returns up to 3 cards sorted by score (tie: order below). Returns `[]` when `input.app` is null. Window = 近 28 天.

**D1 `detail.streak`** · 连续使用 · `calendar` · `group: "d-streak"`
- `s = streak`. If `s.currentStreak >= 2`: positive, score `40 + min(20, s.currentStreak)`, value `"{n} 天"`,
  `"已连续 {n} 天使用，最长纪录 {s.longestStreak} 天，累计 {s.activeDays} 天。"`
- else if `s.firstSeen`: neutral, score 20, value `"{s.activeDays} 天"`,
  `"共有 {s.activeDays} 天用过它，首次 {s.firstSeen}，最近 {s.lastSeen}。"` (dates as `M月D日` via parseYmd).

**D2 `detail.typicalHours`** · 常用时段 · `clock` · neutral · `group: "d-hours"`
- `profile` (24 avg seconds). `tot = sum`. Require `tot >= 60`.
  Best 3-hour window (non-circular, s in 0..21) maximising `profile[s] + profile[s+1] + profile[s+2]`; `peak` = argmax.
- Score 35. value `"{s}–{s+3} 点"`.
- Copy: `"通常在 {span(s,s+3)} 使用（占 {p100(win/tot)}%），高峰在 {peak} 点，日均 {dur(tot)}。"`

**D3 `detail.categoryShare`** · 分类占比 · `layers` · neutral · `group: "d-cat"`
- `cat = app.categoryId`. If `cat === 0`: score 25, route `/categories`, actionLabel `去分类`, no value,
  `"还没有归入任何分类，分类后可在分类视图中统计。"`
- else: `links = categoryApps.filter(l => l.categoryId === cat)` sorted desc; `mine = links.find(l => l.app.id === app.id)`;
  `rank = index + 1`; `catTot = categoryTotals.find(id === cat).seconds`. Require `mine && catTot > 0`.
  Score 30. value `"{p100(mine.seconds / catTot)}%"`. route `/categories/app/{cat}`.
  `"近 28 天占「{catName}」分类的 {pct}%，在 {links.length} 个同类应用中排第 {rank}。"`

**D4 `detail.trend`** · 近期趋势 · `trend` · neutral · `group: "d-trend"`
- `cur = Σ daily14[7..13]`, `prev = Σ daily14[0..6]`. Require `max(cur, prev) >= 600`.
  prev === 0 → `"近 7 天开始使用，共 {dur(cur)}。"` score 25, value `dur(cur, true)`.
  else `p = pct(cur, prev)`, require `|p| >= 20`; score `25 + min(15, |p| / 4)`; trend up/down; value `signedPct(p)`;
  `"近 7 天 {dur(cur)}，比之前 7 天{多|少} {|p|}%。"`

AppDetail shows the top 3 (normally D1 + D2 + D3/D4). If fewer than 2 cards, show what exists; 0 → hide the strip.

---------------------------------------------------------------------------------------------------------------

## 6. Selection per placement — `selectInsights(cards, placement)`

Input is `buildInsights()` output (score desc). Greedy pick in order, skipping a card when a constraint would break.

| placement | allowed ids | count | constraints |
|---|---|---|---|
| `overview` | all 23 | 6 | ≤ 1 per `group`; ≤ 2 `warning`; if any web card with score ≥ 25 exists, reserve 1 slot for the best web card (≥ 1 web), and ≤ 3 web total |
| `apps` | `app.newApps, app.streak, app.riser, app.faller, app.topShare, app.categoryTop, app.uncategorized, app.longestFocus` | 3 | ≤ 1 per group except `apps` (≤ 2) |
| `web` | all `web.*` | 3 | ≤ 1 per group |

Groups (for reference): `rhythm` {peakHour, firstStart, lastEnd}, `total` {vsPrev, vsTypical}, `focus`
{longestFocus, noBreak}, `night` {lateNight}, `balance` {weekendBalance}, `category` {categoryTop, uncategorized},
`apps` {newApps, streak, topShare}, `change` {riser, faller}, `coverage`, `webDepth` {deepRead, skimming},
`webSites` {countVsTime, siteRiser}, `webTotal` {share, peakHour}.

Overview algorithm (exact): (1) if a web card with score ≥ 25 exists, take the highest-scoring one first;
(2) iterate the rest by score applying the constraints until 6 are picked; (3) re-sort the picked cards by score
for display. Apps / Web pages call `fetchInsightInput(kind, { anchor, scope: "app" | "web" })`, then
`selectInsights(buildInsights(input), "apps" | "web")`, using the same `kind`/anchor as their PeriodNav when it is
day/week; for month/year periods the pages use `kind = "week"` anchored at the period's last day ≤ today.

---------------------------------------------------------------------------------------------------------------

## 7. Rendering components (page-overview owns; others import)

`components/overview/InsightCard.vue`
- props: `{ card: InsightCard; compact?: boolean }`. No emits; when `card.route` the whole card is a button that
  calls `router.push(card.route)` (cursor pointer, hover = border to primary at ~40% + subtle bg).
- Layout (uses 01-system tokens; card padding 10–12px, radius 8px, 1px hairline border):
  row 1: 22×22 rounded(6px) icon tile tinted by tone (positive = primary at 12% bg / primary fg; warning = coral 12% /
  coral; neutral = muted bg / muted fg) containing `<Icon :name="card.icon" :size="14"/>`, or `<AppIcon>`/favicon
  (16px) when `card.media`; then title 11.5px muted; `value` right-aligned 18px semibold tabular-nums (warning tone →
  coral; `trend:"up"` prefix ↑ in primary, `"down"` ↓ in muted — arrows are text glyphs, no new icons).
  row 2: `detail` 12px, line-height 1.45, `-webkit-line-clamp: 2`, full text in `title` attribute.
  footer (only with `actionLabel`): 11px primary text link bottom-right with `right` icon 12px.
- `compact`: hides detail clamp to 1 line and value to 15px (used in AppDetail side column).

`components/overview/InsightList.vue`
- props: `{ cards: InsightCard[]; loading?: boolean; columns?: number /* default 3 */; skeletonCount?: number /* default 6 */ }`.
- CSS grid `repeat(columns, minmax(0,1fr))`, gap 10px; collapses to 2 columns under 900px container width.
- `loading && !cards.length` → `skeletonCount` Skeleton blocks 72px tall. `!loading && !cards.length` →
  EmptyState small: title `"暂无洞察"`, description `"数据积累一段时间后，这里会自动出现有意思的发现。"`.
- Card header used by pages (in their own Card): title `{kind === 'day' ? '今日洞察' : '本周洞察'}` (past periods:
  `'当日洞察'` / `'当周洞察'`), description `"根据使用数据自动生成"`.

---------------------------------------------------------------------------------------------------------------

## 8. Implementation checklist

1. Pure module has no side effects, no `new Date()` (use `input.now`), no network; every rule wrapped in
   `safe()` (try/catch → null) so one bad rule never kills the list.
2. Guard lengths: `hourly.length === 24`, `profile28.length === 24`, `punch.length === 168`, `histogram.length >= 7`
   before indexing; otherwise the rule returns null.
3. Use `dur()` from `lib/time.ts` for every duration; never print raw seconds.
4. All `{多|少}` / `{早|晚}` choices come from the sign of the delta; never show `+0%` (thresholds prevent it).
5. Routes are paths without `#` (router uses hash history): `/app/{id}`, `/site/{id}`, `/categories`,
   `/categories/app/{id}`, `/apps`, `/web`, `/settings`.
6. `emptyInsightInput(kind)` returns all arrays empty, objects null, dates of today; `buildInsights(empty)` → `[]`.
7. Overview: `const input = await fetchInsightInput(mode, { anchor })`;
   `cards = selectInsights(buildInsights(input), "overview")` → `<InsightList :cards="cards" :loading="loading" />`.
8. AppDetail: `buildAppInsights(await fetchAppInsightInput(id))` → `<InsightList :cards :columns="3" :skeleton-count="3" />`.
