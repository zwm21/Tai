# 04 — Pages: layouts, widgets, data, interactions

Read 00-BASE.md first; this doc never overrides it. Component names come from 00-BASE. Their exact props are set
in 01-system (ui/*) and 02-charts (charts/*). Where this doc says what a chart is given, it means the data
it gets. Map it onto the real prop names from 02. Insight card rules and copy belong to 03; this doc only says
where the cards go.

All data calls listed here exist in `lib/api.ts` (`api.*`) or `lib/insights.ts` (`insights.*`). Nothing else may be
used. Dates are `ymd()` strings from `lib/time.ts`. Durations are formatted with `dur()` (long form) or `dur(s, true)`
(short form, for chart axes, table cells and chips).

---------------------------------------------------------------------------------------------------------------

## 0. Shared rules for every page

### 0.1 Grid and breakpoints
- Page root: `<div class="page">`, max-width 1440, padding `12px 20px 24px`, then a 12-column grid
  `display:grid; grid-template-columns:repeat(12,minmax(0,1fr)); gap:12px`. Widgets set `grid-column: span N`.
- Breakpoints, using a container width taken from `.page` (use plain `@media (max-width: …)` on the window width):
  - **W** (wide) ≥ 1180px window, the main layout.
  - **R** (regular) 900–1179px. The default window is 1080×720, so **R must look finished**.
  - **N** (narrow) < 900px (window min is 860). Every widget becomes span 12 except KPI tiles (span 6) and small
    side panels (span 6).
- Spans in this doc are written `W/R`, e.g. `span 8/12` means 8 columns on W and 12 on R. When there is no slash,
  the span is the same on W and R.
- Card heights are fixed per row so a row lines up: `height` is set on the chart area, not on the card. Below,
  "chart h=180" means the chart canvas height in px. A card adds a header of 32px, plus 12px padding top and bottom.

### 0.2 Page sub-header (36px row, from 00-BASE)
`[title 15px semibold] [optional meta text 11.5px muted] …spacer… [contextual controls]`.
Detail pages start the row with an `IconButton` back arrow (`icon="left"`, `router.back()`; when `history.state.back`
is null, go to the parent list route instead).

### 0.3 Period state
- List pages (`#/apps`, `#/web`) keep `period` and `anchor` in the URL query: `?p=day|week|month|year&d=yyyy-MM-dd`.
  That way drill-down and back navigation work. Read the query on mount, and `router.replace` it on change. The
  defaults are `p=day` and `d=today`.
- `PeriodNav` (foundation) gets `v-model:period` / `v-model:anchor`. `kind` = `day→"hour"`, `week|month→"day"`,
  `year→"month"`. `r = rangeOf(period, anchor)`, `p = previousRange(period, anchor)`.
- "Days elapsed" for averages: `min(r.end, today) - r.start + 1` (at least 1).

### 0.4 Loading, refresh, errors
- First load, or a change of period / anchor / id: show a `Skeleton` sized exactly like the final widget (same
  height). Keep the previous data visible and dimmed (`opacity:.55; transition .15s`) when a reload takes longer
  than 150ms. Never collapse the layout.
- **Live refresh**: `watch(() => state.tick, reload)`, but only when `r.end >= today()` (a past range cannot
  change). Tick reloads are silent: no skeleton, no dimming, and the old data is swapped in place. Each page
  calls all its loads with one `Promise.all`. Guard against stale results with a load sequence number
  (`const seq = ++loadSeq; …; if (seq !== loadSeq) return;`).
- Errors: `fail(e)` toast. The widget keeps its last data, or shows `EmptyState` with the text「加载失败」and a
  「重试」button.
- Empty data: every chart card has its own empty state inside the chart area. Use a muted 12px line, centred,
  height unchanged. Default copy:「这段时间没有记录」. Charts never render an empty axis grid.

### 0.5 Common interactions
- **Drill-down**: clicking a day bar or day cell switches to `period=day, anchor=that day`. Clicking a month bar in
  year view switches to `period=month, anchor=1st of that month`. Clicking an hour bar in day view opens a
  `Popover` anchored to the bar, listing `api.appUsageInHour("yyyy-MM-dd HH:00:00")` (or `siteUsageInHour` on web
  pages): top 8 rows of icon, name and time, with the click handler going to detail. Title:「HH:00 – HH+1:00」.
- **Row click** goes to detail. **Row right-click** opens `appMenu(ev, app, router, reload)` /
  `siteMenu(ev, site, router, reload)` from lib/actions. Right-clicking an app or site in any list, chip, treemap
  tile or strip item does the same.
- **Hover cross-highlight**: where noted, the page holds `hoverId = ref<number|null>()`. Table rows and chart items
  both set it and both read it (row gets a `.hl` background, chart gets the highlight state). If a 02 chart has no
  highlight prop, skip that half. Do not hack the ECharts instance from the page.
- Category colours come from `categoryOf(id).color` / `webCategoryOf(id).color`. Uncategorised = `#a1a1aa`.
- Names come from `displayName(app)` / `siteName(site)`. Icons come from `Avatar` / `AppIcon` with `iconFile`.
- Numbers use `font-variant-numeric: tabular-nums`. Deltas use `change(cur, prev)`, rendered as `▲ 12%` / `▼ 5%`.
  Screen-time deltas are neutral rather than good or bad: the text is `--text-2`, and only the arrow is coloured
  (▲ primary, ▼ coral). `0` shows「持平」 and `null` shows「新」. DivergingBars uses teal for risers and coral for
  fallers.

### 0.6 Card header pattern (all cards)
Card `title` 12.5px semibold + `description` 11px muted (optional), with a right slot for a tiny `Segmented` (size
sm, 22px) or text button. Example:「分类时间线 · 按小时」.

---------------------------------------------------------------------------------------------------------------

## 1. `#/` 概览 (page-overview: pages/Overview.vue, components/overview/**)

Sub-header: title = greeting (`h<6 夜深了 / <11 早上好 / <13 中午好 / <18 下午好 / 晚上好`), meta =「今天是 M月D日 周X」.
Right side: `Segmented` sm `[今日 | 本周]` (`mode: "day" | "week"`), saved in `sessionStorage` key `tai.overview.mode`.

Ranges: `r = mode==='day' ? today..today : weekStart..weekStart+6`. Previous: yesterday, or last week.
Trend window for sparklines: day mode uses the last 14 days `t-13..t`. Week mode uses 8 weeks
`weekStart-49..weekStart+6`, aggregated to 8 weekly points.

### 1.1 Wireframe (W; R notes after)
```
| 1  2  3  4 | 5  6  7  8  9 10 11 12 |
+------------+---------------------------------------------------------------+
| HERO  (span 4/5)          | KPI  KPI | (span 8/7: 2x2 Stat grid + ClockRing)|
| 今日屏幕时间               +----------+----------+-----------------------+  |
| 6小时 42分  ▲12% 比昨天   | 应用数    | 专注时长  |   ClockRing 24h       |  |
| ~~~~~~~~ sparkline 14d     +----------+----------+   (h=168)             |  |
| top: [icon] VS Code 2h 3m | 活跃时段  | 深夜使用  |                       |  |
+------------+--------------+----------+----------+-----------------------+--+
| INSIGHT CARDS row (span 12) : 3–4 cards, horizontal, h=76                   |
+-----------------------------------------------------------------------------+
| FREQUENT APPS strip (span 12): [icon name time ▮▮▮] x N  (h=56)            |
+---------------------------------------------------+-------------------------+
| StackedTimeline by category (span 8/12, h=180)    | Web snapshot (span 4/6) |
|                                                   |                         |
+---------------------------------------------------+-------------------------+
| Top apps compact DataTable (span 8/12)            | Session strip (span 4/6)|
|                                                   | (focus blocks list)     |
+---------------------------------------------------+-------------------------+
```
R (1080): hero span 5, KPI+ring block span 7 (ring shrinks to 132px). StackedTimeline span 12. Web snapshot and
Session strip sit side by side at span 6 each, then the top apps table spans 12. N: everything span 12, KPI tiles
span 6.

### 1.2 Widgets
**Hero card** (`components/overview/HeroTotal.vue`). Card, no header, padding 14.
- Label 11.5 muted:「今日屏幕时间」/「本周屏幕时间」.
- Numeral 30px semibold tabular: `dur(summary.totalSeconds)`. Next to it, a delta chip:
  `change(total, prevTotal)` +「比昨天」/「比上周」.
- `Sparkline` (h=36, full width, area fill, primary colour). Data comes from the trend window `dailyRhythm` seconds
  (day mode = 14 points, week mode = 8 weekly sums). The last point is emphasised (dot).
- Bottom line 11.5px:「最常用」 + `Avatar` 16 + name + `dur(top.seconds, true)`, clickable to `#/app/:id`. Data is
  `summary.top`. When there is no top app:「还没有记录」.
- Data: `api.appSummary(r.s, r.e, p.s, p.e)`, `insights.dailyRhythm(trendStart, today)`.

**KPI tiles** (4 × `Stat`, 2×2 grid, each tile h=64) (`components/overview/KpiGrid.vue`).

| Stat | value | sub / delta | sparkline (trend window) |
|---|---|---|---|
| 应用数 | `summary.appCount` | delta vs `prevAppCount` | none |
| 专注时长 | sum of `focusBlocks(r).seconds` | `「N 段 · 最长 Xh」` | per-day focus sum from `focusBlocks(trendStart, today)` |
| 活跃时段 | `firstHour:00 – (lastHour+1):00` for today (day mode). Week mode: the average first and last hour over active days | `「活跃 N 小时」` (`activeHours`) | `activeHours` per day/week |
| 深夜使用 | `dur(lateNightSeconds)` summed over r | `「00:00–05:00」` | `lateNightSeconds`. Tone is coral when > 0, muted when 0 |

**ClockRing** (`charts/ClockRing`, size 168 W / 132 R), in the same card as the KPI grid, on the right side.
- Day mode: 24 hourly seconds from `api.appSeries("hour", t, t)`. The current hour gets a primary tick marker.
  Week mode: `insights.hourProfile(ws, we)` (average per hour), and the centre label says「日均」.
- Centre label: peak hour `「HH 时」` + small「最活跃」.
- Click a segment: day mode opens the hour Popover (§0.5). Week mode does nothing.

**Insight cards row** (`components/overview/InsightCards.vue` + `insightRules.ts`, both specified in 03). Span 12,
a flex row of up to 4 cards (each `flex:1 1 0; min-width:200px`, h=76, wraps on N). The input data bundle is
whatever 03 asks for. The page loads it in the same `Promise.all`. While loading, show 3 skeleton cards (h=76).
When no rule fires, hide the row entirely (no empty state). Insights shown here: all rules 03 marks as `overview`.

**Frequent apps strip** (`components/overview/FrequentStrip.vue`). Span 12, card with no header and padding 8, a
horizontal flex with no wrap, overflow hidden.
- Count N = `IndexPageFrequentUseNum + 1` (config, 1–8). Data: first N of `api.appUsage(r, N + M)` (one call
  shared with the table, where M = `IndexPageMoreNum + 1`).
- Item (flex 1, min 120, h=40, radius 6, hover bg `--muted`): `Avatar` 24, name 12px (ellipsis), `dur(s,true)` 11.5
  muted tabular, and a `Meter` (2px, at the bottom, share of total, category colour). Rank `#1` sits faint at
  top-right. Click goes to detail; right-click opens appMenu.
- Skeleton: N blocks of h=40. Empty:「还没有记录，去用会儿电脑吧」.

**StackedTimeline by category** (`charts/StackedTimeline`, chart h=180). Card title「分类时间线」, description
「按小时」/「按天」.
- Data: `api.categorySeries(mode==='day'?"hour":"day", r.s, r.e)` plus a category list
  `[...state.categories, {id:0,name:"未分类",color:"#a1a1aa"}]`.
- Right slot: a compact legend is drawn by the chart. Clicking a category in the legend toggles it (chart default).
- Click a bar: day mode opens the hour Popover. Week mode drills to `#/apps?p=day&d=that day`.

**Web snapshot mini panel** (`components/overview/WebSnapshot.vue`). Card title「网站」, right slot text button
「查看全部 →」 linking to `#/web?p={mode}`.
- If `!state.config.General.IsWebEnabled`: a compact notice (icon `globe` + 「网站统计未开启」 + small `Button`
  「去开启」 linking to `#/settings#web`). h stays the same as the normal panel (min-height 180).
- Otherwise: top line `dur(webSummary.totalSeconds)` 18px + `「N 个网站 · M 个网页」`. Then a `Donut` (size 72,
  centre = total in short form) built from `webCategoryTotals(r)`, with a mini legend of the top 4. Below that, the
  top 5 sites from `api.siteUsage(r, 5)` as 22px rows: favicon `Avatar` 14, name, `Meter` 40px, time. Row click goes
  to `#/site/:id`; right-click opens siteMenu.
- Empty (enabled but 0s):「还没有网页记录 · 请确认浏览器扩展已安装」.

**Top apps compact DataTable** (`ui/DataTable`, dense rows 28px). Card title「应用排行」, right slot text button
「全部应用 →」 linking to `#/apps?p={mode}`.
- Rows: `appUsage` rows N+1…N+M (they continue after the strip, so nothing repeats). The rank column shows the
  real rank (N+1…).
- Columns: `#` (24px, faint) · app (`Avatar` 16 + name + category `ColorDot`) · `Meter` (share of total, 120px, category
  colour) · time (right, tabular, `dur(s,true)`) · share % (44px, faint).
- Row click goes to detail; right-click opens appMenu. Hovering a row sets `hoverId`. This is not cross-linked
  on Overview (keep it simple).
- Skeleton: 8 rows. Empty: hide the card when there are no rows.

**Session strip** (`charts/SessionStrip`). Card title「专注时段」, description「连续 ≥20 分钟/小时」.
- Data: `insights.focusBlocks(r.s, r.e)`.
- Day mode: one 24h strip (h=22) with blocks coloured by the topApp's category, an hour axis at 0/6/12/18/24, and the
  current time as a vertical hairline. Below it, a list (max 4 rows, 24px) of `HH:00–HH:00 · dur · [icon] topApp`.
- Week mode: 7 strips (one per day, h=12, label `周一…周日` 11px on the left), with no list.
- Block click goes to `#/app/:topApp.id`. Empty:「今天还没有专注时段」(day) /「本周还没有专注时段」.

### 1.3 Data call list (one `Promise.all`)
`appSummary`, `appUsage(r, N+M)`, `dailyRhythm(trend)`, `focusBlocks(r)`, `focusBlocks(trend)` (the day-mode
`focusBlocks(r)` is a subset of trend, so derive it by filtering `date`), `appSeries("hour")` or `hourProfile`,
`categorySeries`, the web trio (`webSummary`, `webCategoryTotals`, `siteUsage(r,5)`, only when web is enabled), plus
whatever 03 adds. Reload on `[mode, state.tick, N, M, IsWebEnabled]`.

---------------------------------------------------------------------------------------------------------------

## 2. `#/apps` 应用 (page-apps: pages/Apps.vue, components/apps/**)

Sub-header: title「应用」, meta `periodLabel(period, anchor)`. Right side: `PeriodNav` (all 4 periods).

### 2.1 Wireframe (W)
```
+-----------------------------------------------------------------------------+
| KPI x6 (each span 2/4)  总时长 | 日均 | 应用数 | 最长单日 | 新应用 | 深夜         |
+-----------------------------------------------------------------------------+
| insight chips line (span 12, h=24)  ▲ Figma +2h · 新增 3 个应用 · 高峰 21 时    |
+---------------------------------------------------+-------------------------+
| StackedTimeline (span 8/12, h=200)                | UsageTreemap (span 4/6) |
|                                                   | (h=200)                 |
+-------------------------+-------------------------+-------------------------+
| Punchcard (span 6/6, h=176)  [day: ClockRing]     | DivergingBars (span 6/6)|
|                                                   | 较上期 涨/跌 (h=176)     |
+---------------------------------------------------+-------------------------+
| DayRhythm (span 12, h=150)   — week/month only                              |
+-----------------------------------------------------------------------------+
| Toolbar: [SearchInput 200] [category chips …………] [n 个应用 · 已忽略 k]         |
| DataTable of all apps (span 12)                                             |
+-----------------------------------------------------------------------------+
```
R (definitive): KPI tiles span 4 (two rows of 3), then InsightLine(12), Timeline(12), Treemap(6) + Punchcard(6),
DivergingBars(12, h=150), DayRhythm(12), table(12). N: all span 12.

### 2.2 Data (one `Promise.all`, key = `[period, anchor, tick]`)
| call | used by |
|---|---|
| `api.appSummary(r, p)` | KPI 总时长 / 应用数 deltas |
| `api.categorySeries(kind, r.s, r.e)` | StackedTimeline |
| `insights.punchcard(r.s, r.e)` (week/month/year) or `api.appSeries("hour", d, d)` (day) | Punchcard / ClockRing |
| `api.appUsage(r.s, r.e)` (all) | table, treemap, filters |
| `api.appUsage(p.s, p.e)` (all) | table trend delta (map id → prev seconds) |
| `insights.appTrends(r.s, r.e, 60)` | table sparklines (by app id; apps outside the top 60 show no sparkline) |
| `insights.periodCompare(r.s, r.e, p.s, p.e, 12)` | DivergingBars |
| `insights.dailyRhythm(r.s, r.e)` | DayRhythm, KPI 最长单日 / 深夜 |
| `insights.newApps(r.s, r.e)` | KPI 新应用, insight chip |
| `api.appsIgnored(apps.map(a => [a.name, a.file]))` | ignored badge (after appUsage resolves) |

Also re-run `appsIgnored` when `state.config.Behavior` changes (deep watch).

### 2.3 Widgets
**KPI row**: 6 × `Stat`, h=60, span 2 (W) / 4 (R).
- 总时长 `dur(total)` with delta vs prevTotal. Sparkline = the `dailyRhythm.seconds` series (day period: the
  hourly `categorySeries` sums).
- 日均 `total / daysElapsed`. Day period: label becomes「活跃时长」 = `activeHours` h.
- 应用数 `appCount` with delta.
- 最长单日 = the max of `dailyRhythm.seconds`, sub = `M月D日`. Clicking it drills to that day. Day period: label
  becomes「高峰时段」 = the max hour.
- 新应用 = `newApps.length`. Sub: the first 3 icons as an `Avatar` stack (14px). Clicking it scrolls to the table and
  sets the filter chip「新应用」.
- 深夜 = the sum of `lateNightSeconds`, coral when > 0.

**Insight chips line** (`components/apps/InsightLine.vue`, computed locally, max 3 chips, `Badge` style, 11px):
1. Biggest riser from `periodCompare` (current > previous, the largest gain ≥ 10 min):
   `「▲ {name} 多用 {dur(diff,true)}」`.
2. `newApps.length > 0`: `「新增 {n} 个应用」`.
3. Peak hour (from punchcard: sum by hour; day: from hourly): `「高峰 {h} 时」`.
4. Late night > 30 min: `「深夜使用 {dur}」` (coral badge).

Show the first 3 that apply. When none apply, hide the line (0 height). If 03 exports page-agnostic rules for
`apps`, use those instead.

**StackedTimeline**: card「分类时间线」, h=200. Bar click drills down (§0.5): day → hour Popover, week/month →
day, year → month. Legend click toggles a category. **Cross-highlight**: hovering a legend category sets
`hoverCat`, which dims table rows of other categories (`opacity .45`).

**UsageTreemap**: card「应用占比」, h=200. Data: the top 30 of `appUsage`, grouped by category (parent = category name
+ colour, child = app with its seconds). The rest is collapsed into one「其他」 node per category. Tile label: name +
short time when the tile is ≥ 60×28 px. Click goes to detail; right-click opens appMenu. It shares `hoverId` with
the table (two-way).

**Punchcard** (week/month/year): card「每周节律」, description「星期 × 小时」, h=176. Cell click opens a Popover
showing `「周X HH 时 · 共 dur」`. There is no per-cell drill, because data is aggregated over weekdays.
**Day period** replaces it with `ClockRing` (size 160, centred in the same card) titled「24 小时分布」. Segment
click opens the hour Popover.

**DivergingBars**: card「较上期变化」, description `「对比 {prevLabel}」` (`periodLabel(period, shift(period, anchor, -1))`),
h=176. Data: `periodCompare` (up to 12 rows: risers on the right in teal, fallers on the left in coral). Row label
= icon + name. Click goes to detail. Empty:「与上期相比没有明显变化」.

**DayRhythm** (period week or month only, hidden for day and year): card「作息」, description「每天首次 → 最后活跃」,
h=150 (week) / 170 (month). Data: `dailyRhythm`. A bar per day from firstHour to lastHour+1, with intensity =
seconds and a coral cap where lateNightSeconds > 0. Day click drills to that day.

**Apps DataTable** (`components/apps/AppTable.vue`, dense 30px rows, sticky header 28px, virtual scrolling is not
needed: render all rows, there are usually fewer than 400).

Toolbar row (h=30, above the table, inside the same card header):
- `SearchInput` (w=200, placeholder「搜索名称、别名或进程」). Matches `name`, `alias` and `description`
  (case-insensitive).
- Category filter chips: `全部` · each category that has apps in this range (ColorDot + name + count) · `未分类` ·
  `新应用` · `已忽略`. Single-select, toggle; clicking the active chip returns to 全部. Overflow scrolls horizontally
  (no wrap).
- Right: `「{shown} / {total} 个应用」` 11px muted.

Columns:
| col | width | content | sortable |
|---|---|---|---|
| # | 32 | rank by time in this period (stable, even after re-sort or filter), faint | — |
| 应用 | flex (min 220) | `Avatar` 18 + `displayName` (12.5) + muted secondary 11px: the process `name` when alias/description differs. A tiny pencil `IconButton` appears on row hover → `editAppAlias` | name |
| 分类 | 110 | `Badge` (ColorDot + category name) or faint「未分类」 | category |
| 时长 | 84 right | `dur(s, true)` tabular | **default desc** |
| 占比 | 110 | `Meter` (category colour, w=70) + `%` 11px | (same as time) |
| 趋势 | 84 | `Sparkline` 70×18 from `appTrends.series` (downsample to ≤ 31 points by summing equal chunks for year). Hidden on day period (no meaningful series); show the delta column instead | — |
| 变化 | 64 right | `change(cur, prev)` arrow + %; `null` shows「新」 badge | delta |
| 状态 | 56 | `Badge` warn「已忽略」 when ignored. Otherwise empty | — |

- Row click goes to `#/app/:id`. Right-click opens `appMenu(ev, app, router, reload)`. Hover sets `hoverId`.
- R / N: hide the 分类 column below 1000px and the 趋势 column below 900px.
- Skeleton: 10 rows. Empty (no apps in range):「这段时间没有应用记录」. Empty (filter):「没有匹配的应用」+ text
  button「清除筛选」.

---------------------------------------------------------------------------------------------------------------

## 3. `#/app/:id` 应用详情 (page-appdetail: pages/AppDetail.vue, components/appdetail/**)

Sub-header: back button + muted「应用」 / `displayName` breadcrumb. Right side: `PeriodNav` (week default; day / week /
month / year), with state in the query like §0.3 (`?p=week&d=`).

### 3.1 Wireframe (W)
```
+-----------------------------------------------------------------------------+
| HEADER card (span 12, h≈72)                                                 |
| [icon 40] Name ✎  [已忽略][白名单][关联: 开发]        [启动][目录][忽略][⋯]    |
|           proc.exe · C:\…\path (mono 11, ellipsis, click=copy)              |
|           [● 分类 Select ▾]  首次 2024-03-01 · 最近 今天                      |
+-----------------------------------------------------------------------------+
| KPI x5 (span 12/5 each ≈ 2.4 → use flex row of 5 Stat, h=60)                |
| 今日 | 本期 | 累计 | 活跃天数 | 当前连续                                       |
+---------------------------------------------------+-------------------------+
| Period bars (span 8/12, h=200) click=drill        | HourProfile (span 4/6)  |
|                                                   | (h=200)                 |
+---------------------------------------------------+-------------------------+
| YearCalendar (span 9/12, h=128) [‹ 2026 ›]        | Weekday MiniBars (3/6)  |
+---------------------------------------------------+-------------------------+
```
R: bars 12, then HourProfile(6) + Weekday(6), then YearCalendar(12).

### 3.2 Data
- Header: `api.app(id)`, `api.appIgnoreState(app.name, app.file)`, `insights.appStreak(id)`. Re-run when
  `state.config` changes (deep).
- Period: `api.appSeries(kind, r.s, r.e, id)`, `insights.hourProfile(r.s, r.e, id)`, today `api.appSeries("hour", t, t, id)`.
- Calendar: `insights.yearCalendar(year, id)` (`year` is its own ref, default this year, range 2020..this year).
- Weekday profile: computed from the yearCalendar buckets **up to today**. For each weekday, the average seconds
  over days of that weekday that have > 0 seconds. Also show the count of active days per weekday in the tooltip.
- Not found (`app === null`): full `EmptyState`「应用不存在或已被删除」 + button「返回应用列表」.

### 3.3 Widgets
**Header** (`components/appdetail/AppHeader.vue`), card padding 12, a 3-line block next to a 40px `Avatar`.
- Line 1: name 15px semibold + pencil `IconButton` sm → `editAppAlias`. Then badges: warn
  `「已忽略」/「被正则忽略」` (from `ig`), ok「白名单」 (only when `Behavior.IsWhiteList && ig.whiteListed`), one neutral
  `Badge` with icon `link` per Link group containing `app.name`: `「关联 · {Link.Name}」`. Clicking it goes to
  `#/settings#links`.
- Line 2: `app.name` · `app.file` in mono 11px muted, ellipsised (title attribute = the full path). Clicking the
  path copies it (toast「已复制」).
- Line 3: category `Select` (sm, 22px, options: 未分类 + `state.categories` with a ColorDot) →
  `api.setAppCategory([id], v)` → reload app + toast「已更新分类」. Then muted 11px:
  `「首次 {firstSeen} · 最近 {lastSeen 今天/昨天/date}」` from the streak.
- Right actions (Button sm, 26px): 「启动」 (`play`, disabled without a file → `api.openPath(file)`), 「目录」
  (`folder` → `revealInFolder`), toggle「忽略」/「取消忽略」 (hidden when byRegex) → `toggleIgnoreApp`, then
  `IconButton more` menu: 复制名称, 复制路径, 加入/移出白名单 (only when the whitelist is enabled), separator,
  `清空 {M} 月统计` (the month of the current anchor), 清空全部统计 (danger). After a clear → `all()`.
- Right-clicking the header opens the same `appMenu(ev, app, router, all)`.

**KPI row**: 5 × `Stat`, h=60, flex.
- 今日 `dur(todaySum)`, sparkline = today's 24 hourly values.
- 本期 `dur(periodSum)`, sub = `periodLabel`, sparkline = the period series.
- 累计 `dur(app.totalTime)`, sub「自 {firstSeen}」.
- 活跃天数 `streak.activeDays`, sub `「共 {days since firstSeen} 天」`.
- 当前连续 `「{currentStreak} 天」`, sub `「最长 {longestStreak} 天」`. Primary tone when ≥ 3.

**Period bars**: `Chart` with a bar option. Use the 02 bar builder if 02 exports one (otherwise `barOption` from
lib/charts.ts, which still exists). Colour = category colour, or primary. Card title「使用时长」, description =
period label + `「· 日均 {dur}」` (week/month/year). Day period = 24 hourly bars, where clicking one opens an hour
Popover filtered to this app (just show the app's seconds for that hour, no extra call). Week/month: day click drills
to day. Year: month click drills to month. Also draw a dashed average markLine.

**HourProfile**: card「时段习惯」, description「本期平均每小时」, h=200. Data: `hourProfile(r, id)`. Peak hour label
in the description: `「高峰 {h} 时」`.

**YearCalendar**: card「年度热力」, right slot `‹ {year} ›` (IconButtons sm, clamped 2020..this year). Description:
`「{year} 年共 {dur(sum)} · 活跃 {n} 天」`. h=128 (W; fits 53 weeks at cell 10 + gap 2). Cell click drills
`period=day, anchor=date` and scrolls to the top. On R it scrolls horizontally when it does not fit.

**Weekday MiniBars**: card「星期分布」, h=128 matching the calendar. 7 vertical bars labelled 一…日, value = average
active-day seconds, with today's weekday in primary and the rest muted. The value label is shown on hover only.

Live refresh: tick reloads the today KPI, period data (when the range includes today), streak, and the calendar
(only when `year === this year`).

---------------------------------------------------------------------------------------------------------------

## 4. `#/web` 网站 (page-web: pages/Web.vue, components/web/**)

Sub-header: title「网站」, meta = period label. Right side: `PeriodNav` (all 4 periods), with state in the query.

### 4.1 Disabled / empty
- `!IsWebEnabled`: a notice card at the top (span 12, h=56): icon `globe`, text「网站统计未开启 · 开启后通过浏览器
  扩展记录网页浏览时长（Chrome / Edge / Firefox）」, `Button` primary sm「开启」 →
  `saveConfig({...cfg, General:{...cfg.General, IsWebEnabled:true}})` from lib/store + toast「已开启网站统计」.
  Historic data below is still shown (the user may have old data). When there is no data either, render only the
  notice plus an `EmptyState` (h=240).
- Enabled but 0 seconds in range: `EmptyState`「这段时间没有网页记录」, with secondary text「请确认浏览器已安装 Tai
  扩展并保持启用」, replacing the chart grid. The KPI row still shows zeros.

### 4.2 Wireframe (W)
```
+-----------------------------------------------------------------------------+
| KPI x5 (flex, h=60): 浏览时长 | 网站 | 网页 | 访问次数 | 平均每次                 |
+---------------------------------------------------+-------------------------+
| Web StackedTimeline by web category (span 8/12)   | CoverageGauge (span 4/6)|
| h=190                                             | h=190                   |
+-------------------------+-------------------------+-------------------------+
| WebHours bar+line (span 6/6, h=170)               | Histogram (span 6/6)    |
+---------------------------------------------------+-------------------------+
| UsageTreemap of domains (span 5/12, h=220)        | Top pages (span 7/12)   |
+---------------------------------------------------+-------------------------+
| Toolbar + ranked sites DataTable (span 12)                                  |
+-----------------------------------------------------------------------------+
```
R: Timeline 12, then CoverageGauge (6) + WebHours (6), Histogram (6) + Treemap (6), Top pages (12), table.

### 4.3 Data (one `Promise.all`)
| call | used by |
|---|---|
| `api.webSummary(r, p)` | KPIs 时长 / 网站 / 网页 + deltas |
| `api.webCategorySeries(r.s, r.e)` | StackedTimeline. Hourly when s==e. For **year**, aggregate the daily buckets into 12 month buckets client-side (sum values per category id) |
| `insights.webHours(r.s, r.e)` | WebHours, KPI 访问次数 (sum visits) |
| `insights.webDurationHistogram(r.s, r.e)` | Histogram |
| `insights.webCoverage(r.s, r.e)` | CoverageGauge |
| `insights.topPages(r.s, r.e, 12)` | Top pages |
| `api.siteUsage(r.s, r.e)` (all) | table, treemap |
| `api.siteUsage(p.s, p.e)` (all) | table delta |
| `insights.siteTrends(r.s, r.e, 60)` | table sparklines |
| `api.webCategoryTotals(r.s, r.e)` | category filter chip counts / seconds |

**Visits column decision:** no list call returns per-site visit counts. The only possible sources are
`topPages(r, N)` (truncated) or one `pageVisits` call per site (N calls), and neither is acceptable for the list. So
**the sites table has no visits column.** Per-site visit counts appear on `#/site/:id` (from `pageVisits`). If 02/03
or backend-web later adds a per-site visits field, add a「访问」 column (56px, right) after 时长. Until then, do not
fake it.

### 4.4 Widgets
**KPI row** (5 `Stat`, h=60):
- 浏览时长 `dur(totalSeconds)` with delta vs prevTotalSeconds. Sparkline = the StackedTimeline bucket sums.
- 网站 `sites` with delta vs prevSites.
- 网页 `pages` with delta vs prevPages.
- 访问次数 = Σ `webHours.visits` (no delta), sparkline = the 24 visit values.
- 平均每次 = `dur(totalSeconds / visits)`, sub = the histogram's most common bucket label (`「多为 {label}」`).

**Web StackedTimeline**: card「分类时间线」, h=190. Categories = `[...state.webCategories, 未分类]`. Bar click drills
down (hour → `siteUsageInHour` Popover). Legend hover sets `hoverCat`, which dims table rows.

**CoverageGauge**: card「记录覆盖率」, description「扩展记录 / 浏览器前台时长」. Data: `webCoverage`. Below the gauge,
a browser list (max 3 rows, 22px): `Avatar` 14 (from `browsers[i].app?.iconFile`) + name + `dur`. When
`browserSeconds === 0`:「本期没有检测到浏览器使用」. When coverage < 60%, show a coral note「部分浏览器可能未安装扩展」.

**WebHours** (`components/web/WebHours.vue`, page-owned, built on the generic `Chart`). It reuses the chart theme
helpers from 02 if they are exported. Card「时段分布」, description「访问次数 vs 时长」, h=170. Bars = seconds
(primary, in minutes on the left axis). Line = visits (violet, smooth, right axis, small symbols). Tooltip:
`「HH:00 · 访问 n 次 · dur」`. Bar click: day period opens the `siteUsageInHour` Popover, other periods do
nothing.

**Histogram**: card「单次访问时长」, h=170. Data: the 7 buckets. Bars = count (primary), and the tooltip shows count +
total seconds. A toggle in the right slot (`Segmented` sm `[次数|时长]`) switches the bar metric.

**UsageTreemap (domains)**: card「网站占比」, h=220. Top 30 sites grouped by web category, like §2.3. Favicon
appears in the tile label when the tile is large. Click goes to `#/site/:id`; right-click opens siteMenu. It shares
`hoverId` with the table.

**Top pages** (`components/web/TopPages.vue`): card「热门网页」, list of 12 rows at 28px:
favicon `Avatar` 14 · title (ellipsis, 12px) with domain muted 11px after it · `Meter` 60 · `dur(s,true)` ·
`「{visits} 次」` faint. Row click → `api.openUrl(url)`. Right-click → menu 打开网页 / 复制网址 / 复制标题 / 查看网站
(→ `#/site/:siteId`). Hovering the title shows the full title + url in the native title attribute. Empty: hide the
card body and show「暂无」.

**Ranked sites DataTable** (`components/web/SiteTable.vue`). Toolbar: `SearchInput`「搜索域名、标题或别名」 + web
category chips (全部 / each / 未分类) + count.
| col | width | content |
|---|---|---|
| # | 32 | rank |
| 网站 | flex | favicon `Avatar` 16 + `siteName` + muted `domain` (when it differs) |
| 分类 | 110 | `Badge` web category |
| 时长 | 84 | `dur(s,true)` (default sort desc) |
| 占比 | 110 | `Meter` + % |
| 趋势 | 84 | `Sparkline` from `siteTrends` (hidden on day period) |
| 变化 | 64 | delta vs previous period (`siteUsage(p)`) |

Row click goes to `#/site/:id`; right-click opens siteMenu. Empty and skeleton follow §2.3.

---------------------------------------------------------------------------------------------------------------

## 5. `#/site/:id` 网站详情 (page-sitedetail: pages/SiteDetail.vue, components/sitedetail/**)

Sub-header: back + muted「网站」 / name. Right side: `PeriodNav` (week default), with state in the query.

### 5.1 Wireframe (W)
```
+-----------------------------------------------------------------------------+
| HEADER (h≈64): [favicon 32] Name ✎ [已忽略]          [打开][忽略][⋯]         |
|                domain (mono) · [● 分类 Select ▾] · 累计 12h 3m               |
+-----------------------------------------------------------------------------+
| KPI x5 (h=60): 本期时长 | 访问次数 | 页面数 | 平均每次 | 占网页时长                 |
+---------------------------------------------------+-------------------------+
| Period bars (span 8/12, h=190)                    | Hour distribution (4/6) |
|                                                   | day: 24 MiniBars        |
|                                                   | else: Punchcard 7x24    |
+---------------------------------------------------+-------------------------+
| Pages DataTable (span 12) [SearchInput][Segmented 按页面|按访问]               |
+-----------------------------------------------------------------------------+
```
R: bars 12, hour distribution 12 (Punchcard is wide anyway; h=150), table.

### 5.2 Data
- `api.site(id)`, `api.urlIgnoreState(site.domain)`.
- `api.webSeries(kind, r.s, r.e, id)` (bars).
- `api.pageVisits(r.s, r.e, id)` gives raw visits, newest first. It drives the KPIs, hour distribution and table:
  - 访问次数 = `visits.length`. 页面数 = the count of distinct `url`. 平均每次 = Σseconds / visits.
  - Hour distribution: for each visit, `h = Number(logTime.slice(11,13))` and weekday `(Date.getDay()+6)%7`.
    Accumulate seconds. Build `PunchCell[]` (168 zero-filled) for `Punchcard`, or 24 values for `MiniBars` on day
    period.
- `api.webSummary(r, p)` → `占网页时长 = periodSeconds / totalSeconds` (shown as % with a `Meter` in the tile).
- Not found: `EmptyState`「网站不存在或已被删除」 + button「返回网站列表」.

### 5.3 Widgets
**Header**: like §3.3, with 32px favicon. Line 1: name + pencil (`editSiteAlias`) + ignore badge. Line 2: `domain`
in mono (click copies it) · web category `Select` (`api.setSiteCategory([id], v)`, toast「已更新分类」) ·
`「累计 {dur(site.duration)}」`. Actions: 「打开」 (`external` → `api.openUrl(domain)`), 忽略 toggle (hidden when
byRegex → `toggleIgnoreSite`), `more` menu: 复制域名, separator, 清空统计 (danger → `clearSiteData`, then `all()`).
Right-clicking the header opens `siteMenu`.

**KPI row**: as listed. Sparkline on 本期时长 = the period series.

**Period bars**: like §3.3, with colour = web category colour. Drill-down as usual. Day period hour click: no popover
(just a tooltip).

**Hour distribution**: card「访问时段」. Week/month/year → `Punchcard` (h=150, cell tooltip `周X HH 时 · dur`). Day →
24 `MiniBars` (h=150, hour labels 0/6/12/18). Empty:「没有访问记录」.

**Pages DataTable** (`components/sitedetail/PageTable.vue`). Toolbar: `SearchInput`「搜索标题或网址」 (filters title
and url) + `Segmented` sm `[按页面 | 按访问]`.
- 按页面 (default): group by url. Columns: 标题 (title or「(无标题)」 faint, then muted url path 11px mono below or
  after it, ellipsis) · 访问 (count) · 时长 (Σ, default sort desc) · 占比 `Meter` · 最近 (`MM-DD HH:mm` from the max
  logTime).
- 按访问: raw rows. Columns: 时间 (`MM-DD HH:mm:ss`, default sort desc) · 标题 · 时长.
- Row actions on hover (right-aligned IconButtons sm): `external` 打开 (`api.openUrl(url)`), `copy` 复制网址. Row click =
  open. Right-click = menu 打开网页 / 复制网址 / 复制标题.
- Show at most 500 rows, followed by a footer `「仅显示前 500 条，共 N 条」`.
- Skeleton 10 rows. Empty:「这段时间没有访问记录」.

---------------------------------------------------------------------------------------------------------------

## 6. `#/categories` 分类 (page-categories: pages/Categories.vue, components/categories/**, components/CategoryEditor.vue)

Sub-header: title「分类」. Then `Segmented` `[应用 | 网站]` (`kind`, query `?k=app|web`). Spacer. Meta 11.5 muted
`「本周 · {periodLabel('week', today)}」`. `Button` primary sm `+ 新建分类`.

### 6.1 Wireframe (W)
```
+-----------------------------------------------------------------------------+
| Overview card (span 12, chart h=240)   title 本周分类构成   [旭日 | 流向]     |
|  ONE chart at a time, full card width: Sunburst (default) or FlowSankey     |
|  (W: chart area cols 1-8, a ranked category legend list in cols 9-12)       |
+-----------------------------------------------------------------------------+
| Category cards grid: repeat(auto-fill, minmax(208px, 1fr)), gap 10           |
| +------------------+ +------------------+ +------------------+ ...          |
| |[emoji] 开发   ⋯  | |[emoji] 娱乐   ⋯  | | ...                              |
| |12 个应用 · 目录   | |                  |                                    |
| |本周 8h 12m  34%  | |                  |                                    |
| |▬▬▬▬▬▬▬ meter     | |                  |                                    |
| |~~~ sparkline 14d | |                  |                                    |
| +------------------+ +------------------+                                   |
| [未分类 card, dashed border, last]                                           |
+-----------------------------------------------------------------------------+
```
Overview card legend list (W only, R hides it): rows of 22px with ColorDot + name + `dur(s,true)` + %, sorted
desc. Hovering a row highlights that category in the chart, if 02 supports it. For kind=web only 旭日 is
available (hide the segmented control). The Sunburst can be fed the hierarchy built from `siteUsage`.

### 6.2 Data (keyed by `[kind, tick, state.categories, state.webCategories]`)
`ws = weekStart(today)`, `we = today`, `t14 = today-13`.
- app: `api.allApps()` (member counts), `api.categoryTotals(ws, we)` (week seconds + share),
  `api.categorySeries("day", t14, today)` (14-day sparkline per category: pick `values` by category id),
  `insights.categoryApps(ws, we, 6)` (Sunburst / Sankey).
- web: `api.allSites()`, `api.webCategoryTotals(ws, we)`, `api.webCategorySeries(t14, today)`,
  `api.siteUsage(ws, we, 80)` (group by `site.categoryId`, top 6 per category → the same hierarchy shape for the
  Sunburst).

### 6.3 Widgets
**Overview chart**: card title「本周分类构成」. Sunburst: inner ring = categories (colour), outer ring = the top
apps/sites. Centre label = the week total. Inner click → `#/categories/{kind}/{id}`. Outer click → `#/app/:id` or
`#/site/:id`. FlowSankey: left = categories, right = apps, link width = seconds, with the same clicks. Empty:
「本周还没有记录」.

**Category card** (`components/categories/CategoryCard.vue`), h=118, padding 10, radius 8, a 3px left border in the
category colour.
- Row 1: emoji tile 24px (bg = colour at 15% alpha, `iconUrl(c.iconFile)` 16px img) + name 12.5 semibold (ellipsis)
  + `IconButton more` (sm, visible on hover) → menu 查看成员 / 编辑 / 删除.
- Row 2 (11px muted): `「{count} 个应用」/「{count} 个网站」` + `「· 目录匹配」` when `isDirectoryMatch`.
- Row 3: `「本周 {dur(sec,true)}」` (12px tabular) + share % right-aligned. Then a `Meter` (3px, category colour,
  value = sec / Σweek).
- Row 4: `Sparkline` (h=22, full width, category colour, 14 points).
- Click → `#/categories/{kind}/{id}`. Right-click → same menu.
- Sort cards by week seconds desc (stable by name). 未分类 is a card at the end with a dashed border, id 0 and no menu.
- Skeleton: 8 cards. Empty (no categories):「还没有分类」 + primary button「新建分类」.

**Create / edit dialog** (`components/CategoryEditor.vue`, rebuilt on `ui/Dialog`, width 400). Props stay
`{ kind, value }` with emit `close(saved)`.
- Fields (rows 36px): 名称 `Input` (max 20, autofocus, Enter saves) · 图标 = a button showing the current emoji
  that opens a `Popover` grid of `EMOJI_COUNT` emojis (11 per row, 28px cells) · 颜色 = 12 swatches (use the 8
  categorical palette hues from 01/02 + 4 extras: cyan, pink, indigo, neutral) + a native colour input as the last
  swatch · (app only) 目录匹配 `Switch`, which when on shows a directory list (mono 11px rows with a remove ×, plus
  `Button`「添加目录」 → dialog `open({directory:true})`).
- Footer: 删除 (danger ghost, edit only, left aligned → confirm → `deleteCategory` / `deleteWebCategory`) · 取消 ·
  保存 (primary). Saving calls `saveCategory` / `saveWebCategory`, then `loadCategories()` and a toast.
- Delete confirm copy:「确定删除「{name}」吗？其中的{应用/网站}将变为未分类。」.

---------------------------------------------------------------------------------------------------------------

## 7. `#/categories/:kind/:id` 分类成员 (page-categories: pages/CategoryMembers.vue)

Sub-header: back · emoji tile 24 · name (15 semibold) · ColorDot · meta `「{n} 个{应用/网站} · 本周 {dur}」`.
Spacer. `Button` sm「编辑」 (opens CategoryEditor; hidden for id 0) · `Button` primary sm `+ 添加{应用/网站}` (hidden
for id 0).

### 7.1 Layout
```
+-----------------------------------------------------------------------------+
| Toolbar: [SearchInput 220]  …  [bulk bar when selected: 已选 n · 移动到 [Select] · 移出]|
+-----------------------------------------------------------------------------+
| Members DataTable (span 12)                                                 |
+-----------------------------------------------------------------------------+
```
For app categories with `isDirectoryMatch`, add an info strip above the table (h=28, muted bg):
`「目录匹配：」` + directories in mono, comma-separated, ellipsised.

### 7.2 Data
`api.allApps()` / `api.allSites()` (filter by categoryId, like today), and `api.appUsage(ws, today)` /
`api.siteUsage(ws, today)` → map id → week seconds. Reload on tick.

### 7.3 Members DataTable
| col | width | content |
|---|---|---|
| ☐ | 28 | `Checkbox` (header = select all visible) |
| 名称 | flex | `Avatar` 18 + display name + muted sub (process name / domain) |
| 本周 | 84 | `dur(weekSec,true)` or faint「—」 |
| 累计 | 90 | `dur(totalTime / duration, true)` (default sort desc) |
| 操作 | 64 | hover IconButtons: `close`「移出」 (hidden for id 0) |

- Row click goes to detail. Right-click opens `appMenu` / `siteMenu` (plus they reload on change).
- Bulk bar: `Select`「移动到…」 (all categories of this kind except the current one, plus 未分类) →
  `setAppCategory(ids, to)` / `setSiteCategory` → toast `「已移动 {n} 项」`. 「移出」 → move to 0.
- Empty:「这个分类还没有成员」 + primary「添加{应用/网站}」 (not for id 0, which shows「所有{应用/网站}都已分类」).

### 7.4 Add-members dialog (`components/categories/AddMembersDialog.vue`, `ui/Dialog` width 520, body max-h 60vh)
- Top: `SearchInput` (autofocus) + `Checkbox`「只看未分类」 (default on).
- List: candidates = all items not in this category, matching search, sorted by total desc. Rows are 30px:
  `Checkbox` · `Avatar` 16 · name · muted sub · a `Badge` with the current category (when it has one) · total time
  right. Clicking a row toggles it. Shift-click selects a range.
- Footer: `「已选 {n} 项」` left · 取消 · `添加` primary (disabled at 0) → assign → toast `「已添加 {n} 项」` → close
  and reload.
- Empty:「没有可添加的{应用/网站}」.

---------------------------------------------------------------------------------------------------------------

## 8. `#/settings` 设置 (page-settings: pages/Settings.vue, components/StringList.vue, components/settings/**)

Sub-header: title「设置」, meta「更改会自动保存」 (when a save is in flight, show a spinner dot + 「保存中…」; on
success it flashes「已保存」 for 1.2s).

### 8.1 Layout
```
+------------+----------------------------------------------------------------+
| local nav  | sections, single scroll column, max-width 760                   |
| 140px      |                                                                 |
| ▸ 常规      | ┌ 常规 ───────────────────────────────────────────────────────┐ |
|   外观      | │ label                                     [control]        │ |
|   启动      | │ description 11px muted                                      │ |
|   概览      | ├─────────────────────────────────────────────────────────────┤ |
|   网站统计   | │ ...                                                         │ |
|   行为      | └─────────────────────────────────────────────────────────────┘ |
|   关联      | ┌ 外观 ...                                                     |
|   数据      |                                                                 |
|   关于      |                                                                 |
+------------+----------------------------------------------------------------+
```
- The left nav is sticky (`top: 44 + 36 + 12`), items are 28px and 12px, and the active item gets a primary left
  bar 2px + `--muted` bg. Clicking an item → `scrollIntoView({behavior:'smooth', block:'start'})` and sets the hash
  `#/settings#web` (the section ids are below). An IntersectionObserver updates the active item while scrolling. On
  mount, if `route.hash` is set, scroll to that section (other pages link to `#links` and `#web`).
- Each section = a `Card` with title (12.5 semibold) and an optional description. Rows inside are separated by
  hairlines. **Setting row**: min-height 36, padding `6px 0`, flex. Left: label 12.5 + description 11 muted
  (max-width 460). Right: the control (Switch / Select sm / Segmented sm / Button sm).
- Config editing pattern (keep the current one): local deep copy `cfg`, a deep watch, debounce 300ms →
  `saveConfig(cfg)` → refresh `api.info()`.
- N: the left nav becomes a horizontal scrollable chip row under the sub-header.

### 8.2 Sections (id → rows)
**常规 `general`**
- 默认页面 · 「启动后打开的页面」 · `Select` sm: 概览 / 应用 / 网站 / 分类 → `General.StartPage` 0..3. Note to
  foundation: main.ts maps StartPage to `["/", "/apps", "/web", "/categories"]`.
- 记住窗口大小 · 「下次打开时恢复上次的窗口尺寸」 · Switch `IsSaveWindowSize`.

**外观 `appearance`**
- 主题 · Segmented sm with icons `sun / moon / monitor`: 浅色 / 深色 / 跟随系统 → `General.Theme` 0/1/2.
- 主题色 · 「用于按钮、选中状态和主要图表」 · a swatch row (18px circles, 6px gap, 2px ring on the selected one):
  `默认` (teal, writes `#2b20d9`, the legacy default that 00-BASE treats as unset; it is selected when ThemeColor is
  `#2b20d9`/`#5b4bff`/empty), `#0ea5e9`, `#3b82f6`, `#6366f1`, `#8b5cf6`, `#ec4899`, `#f43f5e`, `#f97316`, `#f59e0b`,
  `#65a30d`, `#64748b`, and a custom colour swatch (native `<input type=color>` hidden inside the swatch). The
  selected value is compared case-insensitively.

**启动 `startup`**
- 开机自启动 · 「登录 Windows 后在后台启动」 · Switch `IsStartatboot`.
- 启动时显示主界面 · 「开机自启时始终只在托盘运行」 · Switch `IsStartupShowMainWindow`.

**概览 `overview`**
- 常用应用数量 · 「概览页顶部图标条显示的应用数」 · Select 1–8 → `IndexPageFrequentUseNum = n-1`.
- 排行显示数量 · 「概览页应用排行的行数」 · Select 1–30 → `IndexPageMoreNum = n-1`.

**网站统计 `web`**
- 启用网站浏览统计 · 「需要安装浏览器扩展（Chrome / Edge / Firefox）」 · Switch `IsWebEnabled`.
- 服务状态 (only when enabled): status dot + text. `info.webServerRunning` → green「运行中 · ws://127.0.0.1:8908」.
  Otherwise coral「未启动 · 端口 8908 可能被占用」 with a `Button` sm「刷新」 → `api.info()`.

**行为 `behavior`**
- 离开时停止计时 · 「5 分钟无键鼠操作且没有声音播放时视为离开；锁屏、睡眠时始终停止计时」 · Switch `IsSleepWatch`.
- 忽略应用 (row label, description「匹配进程名或完整路径，支持正则表达式，如 `^steam.*`、`C:\\Games\\.*`」), then a
  full-width `StringList` below (`IgnoreProcessList`, io).
- 忽略网址 (「匹配域名或网址，支持正则表达式」) + StringList `IgnoreURLList` (io).
- 白名单模式 · 「开启后只统计白名单中的应用」 · Switch `IsWhiteList`. When on, StringList `ProcessWhiteList` (io).
- StringList restyle (page-settings owns it): the input row is 26px with an `Input` + `Button` sm「添加」 + the io
  buttons as IconButtons (`upload` 导入 / `download` 导出). Entries are dense chips (22px, mono 11px, × to remove)
  in a flex-wrap area, max-h 160 with scroll, and a counter「{n} 项」. When the entry contains a regex
  metacharacter `^$.*+?()[]{}|\`, the chip gets a small「正则」 badge.

**关联 `links`**
- Description:「关联中的任一应用在前台计时时，同组其他正在运行的应用也会同步计时。例如：写代码时同时统计终端。」
- Link group editor (`components/settings/LinkGroups.vue`): each group is a bordered block (radius 6, padding 8).
  The header row has the name `Input` (sm, max 20) + a count badge + `IconButton trash` (confirm「删除关联」). The
  body is a `StringList` of process names (placeholder「进程名，如 Code」). A footer `Button` sm `+ 新建关联` creates
  `新的关联{n}`. Empty:「还没有关联」.

**数据 `data`**
- 导出数据 · 「导出为 CSV（每日、时段、网页三个文件），可用 Excel 打开」 · control: two `<input type=date>` styled as
  `Input` sm (min 2020-01-01, max today) + 「至」 + `Button` sm primary「导出」 (folder picker, then
  `api.exportData`, toast「已导出 N 个文件」, open the folder). Quick range chips under the row: 本月 / 上月 / 今年 /
  全部.
- 清空数据 · 「删除时间范围内的全部应用与网页统计，无法撤销」 · the same range control + `Button` sm danger「清空」 →
  confirm → `api.clearRange` → `state.tick++`.
- 数据目录 · mono path (ellipsis, title attribute) · `Button` sm「打开」 → `api.openPath(info.dataDir)`.

**关于 `about`**
- Logo 28 + 「Tai」 14 semibold + 「在 Windows 上统计软件使用时长和网站浏览时长」 + `「版本 {info.version} · Rust +
  Tauri」` faint.
- 项目主页 → `Button` sm「GitHub」 (`api.openUrl('https://github.com/woijfwefw/Tai')`). 问题反馈 →「Issues」.
- 退出 Tai · 「退出后将停止统计」 · `Button` sm danger「退出」 → `api.quit()`.

No skeleton is needed: render once `cfg` exists (it normally exists at boot). Before that, show 6 skeleton rows.

---------------------------------------------------------------------------------------------------------------

## 9. Insight placement summary
| page | insights |
|---|---|
| 概览 | the full InsightCards row (03 rules tagged overview). The KPI tiles show focus, rhythm and late night themselves |
| 应用 | the local InsightLine (riser, new apps, peak hour, late night) + DivergingBars + KPI 新应用 |
| 应用详情 | streak KPIs, peak hour in the HourProfile description, the weekday favourite (bar highlight) |
| 网站 | CoverageGauge note (<60%), most common visit bucket in the 平均每次 sub |
| 网站详情 | 占网页时长 share |
| 分类 | week share meters + 14-day sparklines |

## 10. Files each page agent creates (suggested, inside owned dirs)
- overview: `components/overview/{HeroTotal,KpiGrid,InsightCards,FrequentStrip,WebSnapshot,FocusPanel}.vue`, `insightRules.ts`.
- apps: `components/apps/{AppKpis,InsightLine,AppTable}.vue`.
- appdetail: `components/appdetail/{AppHeader,AppKpis,WeekdayBars}.vue`.
- web: `components/web/{WebKpis,WebHours,TopPages,SiteTable,WebDisabled}.vue`.
- sitedetail: `components/sitedetail/{SiteHeader,PageTable}.vue`.
- categories: `components/categories/{CategoryCard,CategoryOverview,AddMembersDialog}.vue`, plus `components/CategoryEditor.vue`.
- settings: `components/settings/{SettingRow,SettingSection,LinkGroups,DateRange,AccentPicker}.vue`, plus `components/StringList.vue`.
Small helpers (downsampling, hour Popover) are duplicated per page dir. No new shared lib files.
