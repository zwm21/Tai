# 07 · Correction: Apple *style*, not Apple Fitness *logic*; bento overview; redesign all charts

The owner wrote this on 2026-12-14 and it is authoritative. It overrides 06-fitness.md wherever the two conflict.

> 这里去掉洞察面板吧。我只是说那种设计风格，而不是说整个面板和逻辑都跟随运动健康来做。重新设计全部图表，不要出现什么专注之类的，我们没准备做专注。概览这里最好能一屏放下……苹果发布会那种便当盒风格……当然不一定全是方的。

In English:
- **No insights panel.** Remove the 洞察 card or list from the overview. Other pages must not have insight-card panels either. Short factual captions inside a tile are fine, e.g. "比昨天多 2h".
- **Keep only the Apple visual style.** That means the palette, typography, black dark mode, rounded tiles and polish. **Drop all Fitness logic:**
  - no Move/Exercise/Stand rings and no goals or goal percentages
  - no "活动圆环" or RingWeek
  - no Fitness-style "Trends" metric tiles
- **No 专注 (focus) anywhere.** Remove focus blocks, focus KPIs, focus strips, "最长专注", "专注时段" and the like from every page, insight rule, legend and settings copy. Tai does not do focus tracking. `insights.focusBlocks` must not be used by the UI.
- **The overview fits on ONE screen** in Apple-keynote **bento-box** style. The tiles do not all have to be square.
- **Redesign ALL charts** in Apple style (§3).

## 1. Palette (kept from 06 §1, semantics changed)

Keep the Apple colour tokens and neutrals from 06, including black dark mode, `#1C1C1E` tiles and Apple system colours.

Colours no longer carry "ring" meanings. They now mean:
- **pink `--move`** is the brand primary and marks **app / screen time** data
- **cyan `--stand`** marks **web / browsing** data
- **green `--exercise`** is only a palette colour, used for positive deltas and the "new" badge

Category colours follow the category palette or the DB colour, passed through the normaliser. Δ colours are neutral by default; only arrows carry tone.

## 2. Overview = bento (one screen)

### Viewport targets

The topbar is 44px. The overview must show everything **without vertical scrolling** at these sizes:

| Window | Content area | Status |
|---|---|---|
| 1440×900 | ~856 px tall | primary |
| 1280×800 | | |
| 1920×1080 | | uses the width; tiles get richer, never just stretched |
| 1080×720 | | app default window; may hide secondary details inside tiles, still no scroll |

Below 640px of content height, scrolling is allowed.

Implementation:
- `.bento { height: calc(100vh - var(--topbar-h) - header) ; display:grid; grid-template-columns: repeat(12, 1fr); grid-template-rows: repeat(N, minmax(0, 1fr)); gap: 10px }`
- Use CSS **container queries** in each tile so it adapts its content to its own size: big numeral only, then numeral plus chart, then numeral plus chart plus list.
- Charts resize with their tile through ResizeObserver.

### Bento language (Apple keynote)

- **Tiles:**
  - radius 18–22px; no borders
  - light mode: white on `#F2F2F7`
  - dark mode: `#1C1C1E` on `#000`
  - padding 14–16px
- **Content per tile:** one idea, a large headline numeral (28–56px, SF-like Segoe UI Variable Display, weight 650–700, optionally a subtle gradient fill in the brand colour) and one strong visual. Labels are small (11px) and muted.
- **Varied shapes:**
  - big hero tile, tall tiles, wide strips, small squares
  - **a circular or rounded tile** where it suits, e.g. a 24h clock dial
  - pill-shaped stat chips
  - not all the same rectangle
- **Restraint:** 1–2 hero tiles get a soft colour wash or gradient (pink for apps, cyan for web). The rest are neutral.
- **Motion:** on load, numerals count up and tiles fade and rise in a slight stagger. A tile lifts subtly on hover. Clicking a tile drills down: the apps page, the web page, an app detail, or an hour popover.

### Content (data that exists; pick and arrange — designers decide the exact layout)

**Header row (≤34px):**
- greeting and date
- 日 / 周 segmented control (month optional)
- ‹ › date stepper
- a one-sentence factual summary, e.g. "今天 6h 39m · 比昨天多 5h 58m · 主要在 社交"

**Tiles (choose 8–11):**
1. **Screen time hero:** the big total, Δ versus the previous period and versus the 4-week average, and Screen-Time-style hourly bars stacked by category. For the week view these become daily bars.
2. **24h clock dial (round tile):** a radial hour distribution, with the peak hour labelled and a now-hand.
3. **Top app spotlight:** a big icon, name, time, share of the day, and an hour sparkline.
4. **Top apps list:** 6–10 rows, depending on tile height, each with a 16px icon, name, meter and time.
5. **Categories:** an iOS-Storage-style segmented capsule bar with a legend (top 6 + 其他), or a donut.
6. **Web:** web time, sites and pages, top 5 favicons with times, and a coverage mini-gauge.
7. **Year/recent heat:** a calendar heat of the last N weeks; the width decides N.
8. **Stat pills:** app count, first → last active, late-night (0–5h) time, new apps this period.
9. **This vs last week:** small slope or diverging bars for the top movers among apps.
10. **Week strip:** 7 mini day columns of totals, with the selected day highlighted (day view only).

## 3. All charts → Apple chart style (Swift Charts / Screen Time / Health)

Every component in `components/charts/*` and `Chart.vue` defaults changes:

- **Bars:** rounded (top corners 3–4px, or full capsule when thin), with a 2–3px gap and stacked segments separated by 1px of the background colour, the way Screen Time does it.
- **Axes:**
  - hairline gridlines only on y, 3–4 ticks, value labels on the **right** side and muted 10.5px
  - x labels sparse: 0 / 6 / 12 / 18 for hours, 一…日 for weekdays
  - no axis lines
- **Average line:** a dashed horizontal line labelled "平均" at its right end, Screen-Time style.
- **Selection:**
  - hovering or clicking a bar or point draws a vertical rule and a rounded **callout bubble** above the plot with the value and date (not a floating ECharts tooltip box)
  - all other bars dim to 35%
- **Lines and areas:** smooth (monotone) 2px lines, an area gradient from 24% to 0% opacity, no symbols except on the selected point.
- **Donut and segment bars:** rounded segment ends, a 2px gap, the value in the centre in large type.
- **Heatmaps:** rounded squares (radius 3), 5-level quantile ramp in the brand colour.
- **Animation:** bars grow from the baseline (400ms ease-out); updates morph rather than re-mount.
- **Legends:** rounded colour dots, inline and compact; never a separate boxed legend.
- **Remove:**
  - ActivityRings and RingWeek (fitness logic)
  - MetricTrend (Fitness "Trends")
  - SessionStrip (focus) and any focus-specific code
- **Repurpose:** ClockRing becomes the overview's 24h clock dial. Restyle it as a refined Apple-watch-face-like dial with hour ticks, segment arcs per hour (or a radial bar per hour) coloured by intensity, and a now-hand.

## 4. Other pages

Keep each page's layout from 06 §5, because the owner's "千篇一律" complaint still stands:

| Page | Layout |
|---|---|
| apps | workbench + inspector |
| app detail | profile/magazine |
| web | stream + bubbles + history |
| site detail | report |
| categories | mosaic |
| settings | Apple Settings |

On every page:
- remove rings, goals, focus and insight panels
- use the restyled charts
- use Apple tile styling: radius 14–18, no borders in dark mode

App detail's hero must not show rings or "专注". Show plain facts instead: total, daily average, share and active days.

Settings: remove copy about "三个圆环 / 专注". The accent picker's first swatch is "默认（粉）" = unset.
