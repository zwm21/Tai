# 12 · Dense, colourful, varied shadcn bento (authoritative; amends 11)

Owner, verbatim (2026-12-15), about the 11-shadcn-bento build (shots in `D:/abc/C++/tai_tools/bento_sc_r1/ov/`):

> 色彩不行，元素太大，密度不够
> 而且你没发现这个全是柱状图，太单调了吗，要来些其他图表
> 以及这个logo……使用这个会话里产出的logo，也就是那个打点logo

**What stays from 11:** plain shadcn cards (white, 1px zinc border, radius 10, no glow, no neon, no dark glass); a bento overview on one screen with no vertical scroll; the random palette with dice and Alt+R; shadcn dark mode. Still forbidden: rings, goals, 专注/focus, and 洞察 (insight) panels.

**What changes:** the three complaints, plus the logo.

## 1. Logo: done, do not touch

The logo is now TimeTrail's "打点纸带" (ticker tape) mark.
- Sources: `design/logo/mark.svg` and `mark-paused.svg`.
- Inlined by `components/LogoMark.vue`, with props `size` and `paused`.
- Raster versions: `public/favicon.svg`, `public/logo.png` and `src-tauri/icons/*`. icon.ico has 11 frames from 16 to 256.
- One master drawing at every size, with no simplified variants. Do not redraw or recolour it. It keeps its own orange/navy/red colours and does **not** follow the random palette.

## 2. Colour: stronger and multi-colour

The default blue-on-blue palette in 11 read as "色彩不行" (the colour isn't working). The new default is **saturated, multi-hue and calm**: the shadcn default chart palette, not neon.

| var | default light | role |
|---|---|---|
| `--chart-1` | `#E76E50` coral | first series / 今天 |
| `--chart-2` | `#2A9D90` teal | second series / 网页 |
| `--chart-3` | `#274754` deep slate | third series |
| `--chart-4` | `#E8C468` amber | fourth |
| `--chart-5` | `#F4A462` orange | fifth |
| `--chart-6..8` | violet `#8B5CF6`, sky `#0EA5E9`, rose `#E11D48` | extra categories |
| `--primary` | `#E76E50`-family accent for highlights and active states | |
| `--web` | `#2A9D90` (teal) | everything "网页" |

Dark mode uses the shadcn dark chart set: `#2662D9`, `#2EB88A`, `#E88C30`, `#AF57DB`, `#E23670`, and so on. Chrome stays neutral zinc, and primary buttons stay near-black.

**Random rolls** keep the palette engine, but with chroma **0.14–0.22** (never pastel) and lightness 0.55–0.75. Hue spacing must stay clearly distinct, at 45° or more between neighbours.

**Use colour deliberately:**
- A single-series chart uses one strong colour, not a grey-blue tint.
- Categories always use their category colour (`catVar`).
- Every card must have colour in it somewhere: chart, badge, dot or progress bar. A card that is only grey text plus one pale chart is a defect.
- Heat ramps go from neutral to the full chart colour, never to a washed-out tint.

## 3. Size and density: smaller, more information

In 11, the overview held about 8 big cards with a huge bar chart. Target **12–14 cards** at 1440×900, and every card carries real numbers.

| token | 11 | **12** |
|---|---|---|
| body / table text | 13–14px | **12px** (11px muted) |
| card title | 14px | **13px semibold**; description 11px muted |
| hero number (largest on screen) | 30px | **22px** |
| KPI number | 24–30px | **18–20px** |
| axis ticks / legend | 11–12px | **10–11px** |
| card padding | 20–24px | **12px** (header 12px 14px, content 8px 14px 12px) |
| bento gap / page padding | 12 / 20px | **8px / 12px** |
| bar thickness, horizontal list rows | 24px+ | **14–16px** bars, **26px** rows |
| radius | 12 | **8** cards, 4 bars |

The hard rules:
- No element may hold empty space bigger than about 25% of its card.
- Lists fill their card with as many rows as fit.
- Footers are a single line.

## 4. Chart variety: one visual form, once

Owner, verbatim (2026-12-15), about the first 12 build (`D:/abc/C++/tai_tools/dense_r1/ov/d14_1440_light.png`):

> 左上角图表太大了，以及这里两个热力图什么情况？他妈的我都给你说了图表太重复

That build had a 7×24 heatmap **and** a year calendar (both grids of coloured squares), two stacked areas (屏幕时间 and 分类趋势), a donut **and** a radial ring, two progress-bar lists (apps and sites), and four identical sparkline tiles. The owner sees all of these as repetition.

**The rule: on one page, each visual form appears at most once.** These count as the **same** form:

| Form | Includes |
|---|---|
| square grid | 7×24 heatmap, year calendar, punchcard |
| ring | donut, pie, radial bar, gauge |
| area | area, stacked area, 100% stacked area |
| line | line, multi-line, dashed comparison line |
| meter list | any list or table whose rows carry a progress bar |
| bar | vertical, horizontal, grouped or stacked bars, histogram |
| sparkline tiles | repeating the same mini chart across tiles counts as repetition; KPI tiles are numbers + Δ badge only |

These are the distinct forms to choose from: area, line, ring, square grid, meter list, bar (at most one), radar, treemap, scatter, plain number tiles, and a plain ranked list with numbers only.

**Overview:** at least 8 different forms, each used once, and no form twice.

**Other pages:** at least 3 forms, each used once on that page. The only exception is a tiny inline sparkline or meter inside **table rows**: that is one form, used once.

## 5. Overview composition at 1440×900 (final; replaces both earlier 12 layouts)

Owner, verbatim (2026-12-15): "作息节律，分类趋势，显然重复了，去掉这两个，然后重新设计合理布局" (作息节律 and 分类趋势 clearly repeat other cards; remove both and design a sensible layout).

Repetition also counts in **meaning**, not only in form:
- The radar by weekday repeated what the heatmap already shows (weekday × hour).
- The category trend repeated the category donut and the category-stacked screen-time chart.

So each card answers **one question that no other card answers**:

| # | Card | Question | Form |
|---|---|---|---|
| A | **屏幕时间** (screen time) | When was I at the computer today? | **Area** over 24 hours, split into **应用** (apps) and **网页** (browser) as two series in `--chart-1` and `--web`. It is **not** split by category; the donut does that. There is no 7 天 / 30 天 toggle; G covers trends. Week view shows the 7 days of the week. Header: period total (≤20px), plus Δ vs the previous period. |
| B | **分类** (categories) | Where did the time go? | **Donut** with centre total, plus a legend: colour square, name, time, %. |
| C | **指标** (KPIs) | Key numbers | **2×2 number tiles**, no charts: 首次→最后活跃 (first→last active), 深夜 0–5 点 (late night 0–5am), 网页时长 · 覆盖 % (web time and coverage %), 用过的应用 (apps used). Each tile has a label, an 18px number, a Δ badge and one muted line. All four share the same frame. |
| D | **应用排行** (app ranking) | Which apps? | **Meter list**, two rows tall, filled with 12–14 rows: icon, name, coloured bar (category colour; 未分类 uses `--chart-n` by rank, never grey), time, Δ. |
| E | **时段热力** (hourly heat) | What is my weekly rhythm? | **7×24 square grid** for the last 7 days (week view: this week). Rows are labelled with date and weekday. Hover shows the HourPopover. |
| F | **网站** (sites) | Which sites? | **Treemap** of the top sites by time, labelled with name and time. Colours use `--web` shades. Hosts such as IPs show as `host:port`, never as junk. |
| G | **近 30 天** (last 30 days) | Am I using it more or less? | **Line**: daily totals for the last 30 days (solid), the previous 30 days (dashed, muted) and an average markLine. Footer: Δ of the averages. |
| H | **应用分布** (app spread) | Which apps are habits, and which are binges? | **Scatter** for the last 30 days: x = days used, y = average minutes per active day, size = total. The top 8 are labelled. |

That is 8 cards using 8 different forms, and no two cards answer the same question. **作息节律 (radar), 分类趋势 (category trend), the year calendar and the radial ring are gone.**

The grid is 12 columns × 3 equal rows, with an 8px gap:

```
A A A A A A │ B B B │ C C C
E E E E E E │ F F F │ D D D
G G G G G │ H H H H │ D D D
```

- **1280×800:** same layout, with fewer rows in D.
- **1920×1080:** same three rows, but widen A, E and G, and give D 16+ rows. Do not add more cards.
- **1080×720:** drop H; G spans c1–9.
- **No vertical scroll at any of these sizes**, in day and week view, light and dark.

### 5.1 Several dimensions per chart, quietly

Owner, verbatim (2026-12-15): "如果一个图表能直观显示多维度的消息当然是更好的，但是最好也别太挡眼睛" (a chart that shows several dimensions at a glance is better, but it shouldn't get in the way of the eye).

So each chart should carry 2–4 dimensions, **ranked by emphasis**:
- **One primary dimension** is drawn strong: the main colour, a solid mark, full opacity.
- **Secondary dimensions** use quiet channels: mark size, the category colour at reduced opacity, a dashed or muted reference line, a thin marker, or small muted text at the edge.
- **Everything else goes in the tooltip.**

What "not getting in the way" means here:
- **Labels:** label only the top N items (at most 8); the rest are dots or tiles with no text.
- **Visual noise:** no stacked labels, no overlapping text, no legends larger than the chart, and no gradients or heavy borders.
- **Gridlines:** few and dashed.
- **Reference lines and averages:** always muted, thin and dashed.
- **Layering:** at most one emphasised series plus one reference per chart.

Applied to each overview card:

| Card | Primary | Secondary (quiet) | Tooltip |
|---|---|---|---|
| A 屏幕时间 (screen time) | 应用 (apps) area per hour | 网页 (web) as a second, lighter area; **the previous day's or period's curve as a thin dashed muted line** | Per hour: apps, web, and the top 3 apps |
| B 分类 (categories) | Slice share | Legend: time and Δ vs the previous period as a small badge | Category time and top apps |
| C 指标 (KPIs) | Number | Δ badge and one muted line | n/a |
| D 应用排行 (app ranking) | Bar length (time) | Bar colour = category; small muted Δ; a 2px-tall bar marking the previous period's value on the same track | Time, share, previous period |
| E 时段热力 (hourly heat) | Cell colour = minutes | **Tiny muted day total at the row end**, and a 1px column-sum strip under the grid | Hour, minutes, top apps (HourPopover) |
| F 网站 (sites) | Tile area = time | Tile colour = web category (quiet tints); name and time labels only where the tile is big enough | Site, time, visits, category |
| G 近 30 天 (last 30 days) | Current 30-day line | Previous 30 days as a dashed muted line; average markLine; **weekend days slightly shaded** | Date, total, same day in the previous period |
| H 应用分布 (app spread) | Position: x = days used, y = average per active day | Size = total; colour = category at about 70% opacity; labels only for the top 8; two faint median lines splitting the chart into "habit / binge / occasional" quadrants, unlabelled or with tiny muted corner words | App, days used, average, total |

## 6. Rest of the app: each page its own layout, no repeated forms

Each page keeps its structure but adopts the §3 density and the §2 colours. Each page uses at least 3 forms, **each form at most once per page** (§4), and charts follow §5.1: several dimensions, quietly. A table with an inline meter or sparkline column counts as one form.

| Page | Forms (each once) |
|---|---|
| **应用 (Apps)** | Workbench **table** with meter and sparkline columns; header strip with a **stacked area** of the top apps, a **donut** by category, and number-only KPI tiles. |
| **应用详情 (App detail)** | **Area** daily trend; **one square grid**, either the 7×24 heatmap **or** the year calendar (not both); **radar** by weekday; **line** vs the previous period, only if it is not the same data as the area (otherwise merge them into one chart with a dashed previous-period series). |
| **网站 (Web)** | **Stacked area** of browser time by web category; **one ring**, either the donut of web categories **or** the coverage radial (not both); **site table** with meter and sparkline columns; history feed. |
| **网站详情 (Site detail)** | **Area** trend, with a dashed previous-period series instead of a separate line card; **one square grid**, either the hour heatmap or the calendar; **page table**; a **radar** or **bar** of weekday/path if useful. |
| **分类 (Categories)** | Cards per category: coloured header, share %, numbers only, with **no sparkline in every card**. Plus **one** 100% stacked area of category share over time, and **one ring**. The radar and radial are kept only if they are a different form from what is already on the page. **Members page:** a table with a meter column, plus at most one other chart. |
| **设置 (Settings)** | Keep it as it is; only apply density and the colour tokens. |

## 7. Acceptance

- At 1440×900 light, an outsider glancing at the overview should see **many small, colourful, different charts**: not a sea of bars, no huge numbers, no empty space.
- All numbers match the database. Spot-check them against a copy of the real snapshot with sqlite3.
- Re-rolling the palette with Alt+R re-themes every chart live, and every roll stays saturated.
