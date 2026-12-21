# 13a · Insight research and template catalogue for the overview insight block

This document supports `13-header-insights.md` §2 and does not override it. It merges four research reports from the 2026-12-15 workflow run:
- Three reports contain research.
- The fourth report declined the research step and did no work.

**Heatmap width.** The owner's actual request was "热力图太宽". It was handled separately: on the 12-column grid the heatmap went from 6 columns to 5, and on the 13-column grid from 7 to 6.

**Research limits.**
- Web search returned nothing in every session. All sources below were fetched directly.
- Reddit, PCMag, The Verge and the Play Store could not be fetched. User opinion therefore comes mainly from Hacker News comments, GitHub issues and the ActivityWatch / Quantified Self forums.

## 1. What time-tracking users value

**V1. "Where did my time actually go", and especially the surprise.** This is the main reason people install these tools. A real number replaces a guess, and the gap between the two is the interesting part. Users report surprises in both directions.
- "spent about 2.5 hours last week on HN which accounts for about 6% of my total time" — https://hn.algolia.com/api/v1/search?query=rescuetime&tags=comment&hitsPerPage=50&page=1
- "Where the hell did my time go!??" — https://news.ycombinator.com/item?id=28683597
- "my weekly screen time report had me using Apollo on average like 6 hours a day" — https://news.ycombinator.com/item?id=39739807
- "your memory isn't always the most reliable witness" — https://blog.rescuetime.com/case-of-the-missing-workday/
- People under- and over-estimate by category — WellScreen, CHI 2026, https://arxiv.org/abs/2509.21860

**V2. Comparison with your own baseline or the previous period, for a specific app or category.**
- An ActivityWatch issue asks for "weekly, monthly, quarterly, yearly … compare to previous period too" — https://github.com/ActivityWatch/activitywatch/issues/189
- The ActivityWatch category trend view was a "highly requested feature" — https://github.com/ActivityWatch/aw-webui/issues/289
- StayFree advertises per-app "comparisons with the previous period" — https://stayfreeapps.com/windows
- RescueTime: "compare time ranges, and reveal long-term trends" — https://www.rescuetime.com/features
- In Exist's 2025 survey, long-term analysis was the top 2026 priority — https://exist.io/blog/exist-survey-2025/

**V3. A short weekly digest of one or two headline numbers plus their direction.**
- "I look forward to the weekly reports that say 'Your screen time has been reduced by x minutes per day'" — https://news.ycombinator.com/item?id=19241206
- "total hours logged … the only two numbers I need" — https://news.ycombinator.com/item?id=5385665
- People asked ActivityWatch for a daily "Top-10" email — https://github.com/ActivityWatch/activitywatch/issues/233

**V4. Daily rhythm: when the day starts and ends, its length, late nights, and gaps that imply sleep or being away.**
- ManicTime's "Day duration statistics" show "when you came to work and when you left" — https://docs.manictime.com/win-client/statistics
- An ActivityWatch user measures sleep by hand from usage gaps and wants it automated — https://forum.activitywatch.net/t/night-sleep-time-estimator/5235
- Another user wants to see how long the computer sits idle — https://forum.activitywatch.net/t/unused-time-of-the-computer/790
- Wolfram was "struck by how shockingly regular" his rhythm was — https://writings.stephenwolfram.com/2012/03/the-personal-analytics-of-my-life/

**V5. Time-of-day patterns, including when a specific app or site happens.**
- "Your biggest time sink … mostly 22:00–01:00." RescueTime's yearly review asks "When were you the most distracted" — https://blog.rescuetime.com/year-in-review/
- https://blog.rescuetime.com/the-most-productive-part-of-the-day/
- Pi-hole user: "most popular hours of the day" for favourite sites — https://forum.quantifiedself.com/t/using-long-term-internet-usage-data-collected-by-network-connected-pi-hole-to-track-personal-behavior-s/9739

**V6. Day-of-week patterns.**
- "Mondays are definitely slow days for me before I ramp up on Tuesdays" — https://exist.io/blog/four-years-tracking-with-Exist/
- RescueTime Patterns: "most productive days" — https://blog.rescuetime.com/case-of-the-missing-workday/

**V7. Streaks, records and cumulative progress.**
- A streak "seems to be a far better behavioral motivator" — https://news.ycombinator.com/item?id=35888644
- GitHub's grid "absolutely nails year-long visualization" — https://news.ycombinator.com/item?id=42568749
- Yearly Wrapped and records: https://wakatime.com/blog/70-wakatime-2025-wrapped and https://blog.rescuetime.com/year-in-review/

**V8. Distribution of a typical day versus outlier days.**
- RescueTime's scatterplot shows days "highly concentrated within the 7-8 hours mark" — https://blog.rescuetime.com/year-in-review/

**V9. Recalling what happened on a specific day or at a specific moment.**
- "I once was able to recreate a rough timesheet for the last three months in 10 minutes" — https://hn.algolia.com/api/v1/search?query=manictime&tags=comment&hitsPerPage=50

**V10. A realistic baseline and averages that skip empty days.**
- WakaTime: "Daily Average = Hours / Days", counting only days with activity — https://wakatime.com/faq
- Users quote their own averages, for example "an average of about 4.5" hours — https://hn.algolia.com/api/v1/search?query=rescuetime&tags=comment&hitsPerPage=50

## 2. What users dislike, and the design rule each one implies

| Dislike | Evidence | Rule for Tai |
|---|---|---|
| **A bare "up X%" with no context.** The same rise can be a long drive using maps or doom-scrolling until 3am. | https://news.ycombinator.com/item?id=35888644 | Every comparison names its **cause**, meaning the app, site or category that moved most, and gives an absolute duration. Never show a percentage alone. |
| **Report-card framing that causes guilt.** "I'm disgusted by my weakness when I see my weekly iOS screentime report." | https://news.ycombinator.com/item?id=44838700 and https://news.ycombinator.com/item?id=47665255 | Use neutral, descriptive verbs (多/少/早/晚/第一次/连续). No 好/坏, 浪费, 分心 or 效率. |
| **Raw data with no synthesis gets boring.** "giving people data visualization isn't inherently sticky … It gets boring." | RescueTime co-founder, https://hn.algolia.com/api/v1/search?query=rescuetime&tags=comment&hitsPerPage=50&page=1 | Show one finding per line, not a re-listing of numbers. The 13 §2 bad examples ("网页时长 0s", "深夜 1m −96%") are exactly this failure. |
| **The wrong granularity.** The summary is "too coarse", while a drill-down "with each few-second interval" is too fine. | same search, page 0 | Report at the app or category level, with hour precision for times. |
| **Delayed, passive reports.** They "give a bit of reality-check" but change nothing. Users prefer feedback that is always visible. | https://news.ycombinator.com/item?id=22854491 | Live day insights compare **so-far** against the baseline **at the same hour**. |
| **Productive vs unproductive scoring.** Users relabel "unproductive" as "personal time" and mock being nagged about HN time. | report 3 dislikes §1 | Excluded by the owner anyway: no focus, goals or productivity scores. |

**Excluded because Tai cannot compute them.** Tai stores app time per **clock hour**, so it has no switch events and no session lengths. That rules out:
- context-switch and fragmentation counts ("time confetti")
- pickups and opens
- "first app after pickup"
- minute-precision start and end times

All times below are hour precision. Wording must not pretend otherwise: use "10 点左右开始", not "10:07".

**Excluded by spec.**
- focus blocks (`insights.focusBlocks` is never called)
- productivity scores and goals
- the browser-vs-extension coverage ratio (13 §2 calls it "low")
- correlations between variables: Exist's favourite, but it needs non-time variables Tai does not track

## 3. Engine rules (shared by every template)

**Baselines.**
- Robust statistics over the **28 days before the period**.
- Only **non-empty days** count (WakaTime rule).
- `base = median`.
- `spread = max(1.4826·MAD, 15 min)`.
- `z = (x − base) / spread`.
- For the day view, prefer a **same-weekday baseline** when there are at least 4 same-weekday samples (V6). Otherwise use all days.
- Week view: the baseline is the previous 8 weeks, counting only weeks with at least 3 recorded days.

**Live day (today).**
- Compare `soFar` with each baseline day's hours summed up to the same clock hour. `hourCache` already holds the per-day hourly arrays.
- Never compare a partial day with whole days.

**Score.** `score = W × clamp(strength, 0, 1)`.
- `W` is the template weight, 0.5–1.0.
- `strength` is template-specific (below).
- Show a line only if `score ≥ 0.35`.

**Selection.**
- Sort by score and take the top 6.
- At most 2 lines about the same app or site, and at most 1 per template family. The families are: total, app-change, app-lifecycle, record, rhythm, web, pattern.
- If fewer than 4 pass, show what passed. Never pad with weak lines.
- If fewer than 7 recorded days exist in total, show a single line instead: "记录满 7 天后这里会出现对比洞察（已记录 **N** 天）".

**Novelty decay.**
- Store the shown `(id, subject)` pairs in localStorage with dates.
- A pair shown on each of the last 2 days gets `score × 0.6`.
- Streak and milestone lines decay only when their number did not change.

**No duplication with other cards.**
- Do not restate the screen-time card's header total or Δ, the ranking order, or the heatmap peak cell.
- A line may reuse those numbers only when it adds a cause or a baseline the card lacks.

**Line format.**
- A dot coloured from the subject's icon (13 §3), or from the category for category lines.
- One sentence of 30 characters or fewer, with the key number in **bold**.
- An optional tiny inline visual of 40×12px or smaller.
- Durations use `fmt` ("1h 12m"; "45m"; "3h").

**Visibility.**
- Every template has an implicit skip when a value it needs is null or 0.
- Web templates also skip when `web.summary.totalSeconds < 10 min` in the period, because the extension may be missing.

## 4. Template catalogue (22)

`D` = day view, `W` = week view.

**Data sources.**
- `daily` is the map in `BData`: 60 days, extendable to 90.
- `rhythm` = `insights.dailyRhythm`
- `cmp` = `insights.periodCompare`
- `trends` = `insights.appTrends`
- `streaks` = `insights.topStreaks`
- `new` = `insights.newApps`
- `prof` = `insights.hourProfile`
- `sTr` = `insights.siteTrends`
- `pages` = `insights.topPages`
- `cat` = `api.categoryTotals`
- `hourApps` = `api.appUsageInHour`

### Family: total

**T1 `total_vs_baseline` (D, W) · W = 1.0**
- Template:
  - D: 今天比你平时{同为周X的}日子多/少 **{Δ}**，主要多/少在 **{app}**
  - W: 本周比你近 8 周周均多/少 **{Δ}**，主要多/少在 **{app}**
- Data:
  - `daily`, plus `hourCache` for so-far
  - `cmp(period, baseline-window, top 5)`, with the baseline per-app value divided by the number of baseline days, to get the driver app
- Strength: `|z| / 2.5`.
- Skip:
  - `|Δ| < 20m` (D) or `< 1h` (W)
  - `|Δ| / base < 15%`
  - fewer than 5 baseline days
  - live day before 10:00, where the so-far total is too small
  - the driver app explains less than 30% of Δ: drop the "主要…" clause rather than skip
- Visual: a mini two-bar comparison (base vs now).

**T2 `weekend_vs_weekday` (W) · W = 0.55**
- Template: 周末日均 **{x}**，比工作日多/少 **{Δ}**
- Data: `daily` for the week.
- Strength: `|Δ| / 2h`.
- Skip:
  - the week has no elapsed weekend day, or fewer than 3 weekdays
  - `|Δ| < 45m`
- Visual: none.

**T3 `day_spread` (W) · W = 0.5**
- Template:
  - 这周每天都在 **{lo}–{hi}** 之间，很规律, or
  - 这周 **{weekday}** 一天就占了全周的 **{p}%**
- Data: `daily` for the week.
- Strength: either `1 − CV/0.15` (regular) or `(maxShare − 0.3) / 0.2` (spiky).
- Skip:
  - fewer than 4 recorded days
  - neither the regular nor the spiky condition holds (0.15 < CV and maxShare < 0.3)
- Visual: 7 dots sized by the daily total.

### Family: app-change

**T4 `app_mover` (D, W) · W = 0.9**
- Template: **{app}** 比{昨天/上周}多/少了 **{Δ}**（{prev} → {cur}）
- Data: `cmp(period, previous period, top 3)`, with the live day scaled to the same hour as `prevApps`.
- Strength: `|Δ| / (D: 1.5h, W: 6h)`.
- Skip:
  - `|Δ| < 30m` (D) or `< 2h` (W)
  - same app as T1's driver: merge instead
  - `prev = 0`: that case belongs to T5 or T6
- Visual: a slope tick (two dots and a line).

**T5 `category_shift` (D, W) · W = 0.7**
- Template: **{category}** 今天 **{x}**，是平时的 **{r} 倍** / 只有平时的 **{r}**
- Data: `cat(period)` vs the 28-day median per category from `api.categorySeries('day', …)`.
- Strength: `|log2 r| / 1.5`, multiplied by `min(1, x / 1h)`.
- Skip:
  - 未分类 (uncategorised)
  - the category is under 30m in both the period and the baseline
  - `0.67 < r < 1.5`
- Visual: none. Dot = category colour.

### Family: app-lifecycle

**T6 `new_app` (D, W) · W = 0.8**
- Template: 第一次用 **{app}**，{今天/本周}已经 **{x}**
- Data: `new(period)`.
- Strength: `x / 1h`.
- Skip:
  - `x < 10m`
  - installers and updaters: process names matching `setup|install|update|uninst`
- Visual: none.

**T7 `comeback_app` (D, W) · W = 0.75**
- Template: 隔了 **{gap} 天**又打开了 **{app}**，用了 {x}
- Data: `trends(90 days ending refDay, top 30)`; find apps used in the period whose last non-zero day before it is at least 14 days earlier.
- Strength: `min(1, gap/60) × min(1, x/30m)`.
- Skip:
  - `gap < 14`
  - `x < 15m`
  - the app was first seen inside the gap window, which makes it T6
- Visual: none.
- Note: this misses apps outside the top 30. Acceptable for v1; a precise version needs a small Rust query (last day before a date).

**T8 `dropped_app` (W; D only on Mondays) · W = 0.6**
- Template: **{app}** 已经 **{n} 天**没打开了，之前日均 {avg}
- Data: `trends(35 days, top 20)`.
- Strength: `min(1, n/14) × min(1, avg/1h)`.
- Skip:
  - `n < 7`
  - the baseline average is under 20m/day
  - the app was used on fewer than 5 of the prior 28 days
- Visual: a 28-day sparkline that drops to zero.

**T9 `streak` (D, W) · W = 0.65, or 0.85 when the streak equals the record**
- Template: 连续 **{n} 天**用了 **{app}**{，追平/刷新最长纪录 / ，最长纪录 {L} 天}
- Data: `streaks(top 10)`.
- Strength: `min(1, n/30)`, plus 0.3 if `n ≥ longestStreak`.
- Skip:
  - `n < 5`
  - **ubiquitous apps**, which would be trivial: activeDays / days-since-firstSeen ≥ 0.9 and firstSeen older than 60 days (Explorer, WeChat, the browser)
  - the app's average is under 10m/day over the streak
- Visual: a strip of 14 dots (filled = active day).

### Family: record

**T10 `record_day` (D, W) · W = 0.85**
- Template:
  - D: 今天是近 **{N} 天**里用电脑最久/最短的一天：**{x}**
  - W: 本周是近 {N} 周最长的一周：**{x}**
- Data: `daily`, extended to 90 days.
- Strength: 1.0 for the maximum, 0.7 for second place.
- Skip:
  - N < 21 recorded days
  - live day before 18:00 for the "最长" case; the "最短" case only applies to finished days
  - the difference from the runner-up is under 10m
- Visual: a mini sparkline with the current point highlighted.

**T11 `app_record_day` (D) · W = 0.75**
- Template: **{app}** 今天 **{x}**，是它单日最高纪录
- Data: `trends(90 days, top 15)`, series max excluding today.
- Strength: `min(1, (x − prevMax) / 1h + 0.4)`.
- Skip:
  - the app's first day was under 21 days ago
  - `x < 1h`
  - `x − prevMax < 10m`
- Visual: none.

**T12 `milestone` (D, W) · W = 0.8**
- Template: **{app}** 累计突破 **{M} 小时**（今年 {y}h）
- Data: `App.totalTime` and the period seconds. The line fires when `totalTime − period < M ≤ totalTime` for M in {100, 250, 500, 1000, 2000, 3000, 5000}. Optionally `yearCalendar(year, appId)` for the "今年" part.
- Strength: `0.5 + 0.1 × index(M)`.
- Skip:
  - M < 100
  - the threshold was crossed outside the period
- Visual: none.

### Family: rhythm

**T13 `start_end_shift` (D, W) · W = 0.7**
- Template:
  - D: 今天 **{h} 点**才开始，比平时晚 **{Δ} 小时**, or 一直用到 **凌晨 {h} 点**，比平时晚 {Δ} 小时
  - W: 这周平均 **{h} 点**开始，比上周早/晚 {Δ} 小时
- Data: `rhythm(28 days + period)`; median firstHour and lastHour. Treat hours 0–5 as 24–29 for lastHour.
- Strength: `|Δ| / 4h`. Pick the larger of start and end and show one line.
- Skip:
  - `|Δ| < 2h`, because hour precision makes 1h noise
  - live day: the end case is not allowed before the day ends; the start case is allowed once firstHour exists
- Visual: a 24-tick strip with the usual span muted and today's span coloured.

**T14 `late_night` (D, W) · W = 0.75**
- Template:
  - D: 凌晨还用了 **{x}**，大部分在 **{app}**
  - W: 本周有 **{n} 天**用到凌晨，最晚 **{h} 点**，主要是 **{app}**
- Data: `rhythm.lateNightSeconds`; `hourApps` for those hours, summed for the driver app.
- Strength:
  - D: `x / 1h`
  - W: `n / 4`, multiplied by `min(1, Σx/2h)`
- Skip:
  - D: `x < 20m`
  - W: `n < 2`
  - late nights are the norm (at least 60% of baseline days) and this period is within ±30m of the median
- Visual: none.

**T15 `rest_gap` (D) · W = 0.55**
- Template: 昨晚 {h1} 点到今天 {h2} 点，离开电脑约 **{g} 小时**, or 中午离开了 **{g} 小时**（{a}–{b} 点）
- Data:
  - `rhythm`: yesterday's lastHour and today's firstHour
  - today's `hours` for the longest inner run of zero hours
- Strength: the overnight gap's deviation from the baseline median gap divided by 3h, or the inner gap divided by 4h.
- Skip:
  - overnight: within ±1.5h of the median
  - inner gap: under 2h
  - a live day where the gap is still open (it reaches the current hour)
- Wording: say "离开电脑", never "睡眠".
- Visual: none.

### Family: pattern

**T16 `peak_hour` (D) · W = 0.5**
- Template: 今天最集中的是 **{h} 点**那一小时（{x}，几乎都在 **{app}**）
- Data: `hours`, then `hourApps(peak)`.
- Strength: `(x/60m) × appShare`.
- Skip:
  - `x < 45m`
  - appShare < 60%
  - the peak hour is within ±1h of the usual peak from `prof(28 days)`, which the heatmap already shows
- Visual: none.

**T17 `app_time_habit` (W; D if the app is today's #1) · W = 0.6**
- Template: **{app}** 有 **{p}%** 的时间在 **{a}–{b} 点**
- Data: `prof(28 days, appId)` for the top 5 apps in the period; find the densest window of 3 or fewer contiguous hours.
- Strength: `(p − 50%) / 40%`.
- Skip:
  - p < 55%
  - the app has under 3h over the 28 days
  - the window is plain office hours (9–18) for a top app that is always on
- Visual: a 24-tick strip with the window highlighted.

**T18 `weekday_pattern` (W) · W = 0.5**
- Template: 你通常 **周{X}** 用得最多（日均 {x}），**周{Y}** 最少
- Data: `daily` over 8 weeks, median per weekday.
- Strength: `(max/min − 1.3) / 0.7`.
- Skip:
  - fewer than 3 samples for any weekday
  - max/min < 1.3
  - already shown this week (once per week)
- Note: this is a long-run fact, distinct from the heatmap, which shows only the current 7 days.
- Visual: 7 tiny bars.

### Family: web

**T19 `site_shift` (D, W) · W = 0.7**
- Template: **{site}** {今天/本周} **{x}**，比平时多/少 **{Δ}**
- Data: `sTr(period + 28 days, top 10)`, with the median over non-empty days.
- Strength: `|z| / 2.5` (same z as T1).
- Skip:
  - the web summary is under 10m
  - `|Δ| < 20m` (D) or `< 1h` (W)
  - the site is under 7 days old (T20 covers it)
- Visual: a 7-day sparkline.

**T20 `new_site` (D, W) · W = 0.6**
- Template: 第一次来 **{site}**，停留了 **{x}**
- Data: `sTr(90 days, top 30)`, site with an all-zero history before the period. The precise version would need a Rust `insight_new_sites` query mirroring `new_apps`.
- Strength: `x / 45m`.
- Skip: `x < 15m`.
- Visual: none.

**T21 `longest_page` (D) · W = 0.5**
- Template: 今天读得最久的一页：《{title≤16 chars}》**{x}**
- Data: `pages(day, 1)`.
- Strength: `x / 1h`.
- Skip:
  - `x < 20m`
  - empty or URL-like title
  - site in the ignore list
  - the page belongs to an app-like site that is always open (mail, chat). Approximation: the page was also the top page on at least 5 of the last 7 days.
- Visual: the site favicon replaces the dot.
- Supports V9 (recall).

### Family: total (recall)

**T22 `first_last_app` (D) · W = 0.45**
- Template: 今天从 **{appA}** 开始（{h1} 点），以 **{appB}** 结束（{h2} 点）
- Data: `rhythm` (firstHour, lastHour); `hourApps` for those two hours, taking each hour's top app.
- Strength: 0.8 if appA differs from the usual first app over the last 7 days (cached), else 0.3.
- Skip:
  - live day: show only the "开始" half
  - the top app of the hour has under 10m
  - appA is a system or shell process (explorer, Tai itself)
- Visual: none.

## 5. Expected behaviour on typical data

- **A normal weekday at 15:00 with ~25 days of history.** Usually T1 (if off-baseline), T4, T9 and T13 or T14, plus one of T6, T7, T12. That is 3–5 lines.
- **A quiet, typical day.** Possibly only 1–2 lines, such as a streak and a milestone. That is intended: no padding with trivial facts.
- **Week view.** T1-W, T2, T3, T8, T14-W, T17 and T18 dominate.
- **A fresh install (under 7 days).** The single "记录满 7 天…" line.
