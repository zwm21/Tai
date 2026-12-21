# 11 · Plain web shadcn + bento (authoritative; replaces 10-glow and the colour/chart parts of 06–09)

Owner, verbatim (2026-12-15), after the glow version:

> 这个完全不行，还是换为普通的web风格吧，类似shadcn的风格加便当盒

That reads as: drop the glow version entirely, go back to an ordinary web style, shadcn-like, in a bento layout.

## Reference images (open them with the Read tool and copy them closely)

| File | Shows |
|---|---|
| `design/ref/shadcn-dash.jpg` | The official shadcn dashboard-01: KPI cards with a Δ badge, footer text, a big interactive area chart card, and a data table. |
| `design/ref/shadcn-bar.jpg` | The shadcn bar charts: interactive bars with a KPI header toggle, simple, horizontal, multiple, stacked + legend, labelled, mixed, active and negative. |
| `design/ref/shadcn-area.jpg` | The shadcn area charts. |
| `design/ref/shadcn-pie.jpg` | Pie and donut charts with a centre label. |
| `design/ref/shadcn-radial.jpg` | Radial bar charts. |

**This is the whole visual language.** Plain white cards, 1px zinc borders, radius 10–12px and almost no shadow. Typography: a 14px semibold card title with a muted 12px description, and bold 24–30px numbers. Charts are calm and flat, with:
- no glow, no gradients on bars, no dark-glass panels, no neon
- rounded bar tops
- dashed horizontal gridlines
- muted 11–12px axis labels
- a card-style tooltip: label, then colour square, name and value per row
- a legend of small squares
- card footers in the shadcn pattern: "Trending up by 5.2% this month ↗" plus a muted line

## Still valid
- **No rings or goals, nothing about 专注/focus, no insight (洞察) panels.**
- **The overview fits one screen with no vertical scroll** at 1440×900, 1280×800, 1920×1080 and 1080×720, in day and week view, light and dark.
- **Random palette** (09 §2): chart colours come from CSS vars (`--chart-1..8`, `--primary`, `--web`, `--heat-*`) and re-theme live on `tai:palette`.
  - The default palette should look like shadcn's own: a blue primary with blue and blue-tint series, like `shadcn-bar.jpg`.
  - Chrome stays neutral zinc, and the primary button is near-black as in shadcn.
- **Dark mode** is shadcn dark: `#09090B` background, cards `#09090B` with a `#27272A` border.

## Bento for the overview (shadcn cards arranged as a bento)

The overview is a **bento grid of shadcn cards**:
- 12 columns, 3 rows, gap 12px
- cards of different spans: 1 large, some medium, some small
- all plain rectangles with the same radius
- each card is exactly the corresponding shadcn chart card: header (title + description, optional right toggle), chart and footer

Suggested composition at 1440×900. The builder may tune spans but must keep a bento rhythm (mixed sizes, aligned edges).

| Card | Span | Content |
|---|---|---|
| **A. 屏幕时间** | col 1–8, rows 1–2 | Copy "Bar Chart – Interactive". The header holds 2–3 KPI toggles on the right ("今天 11h 18m" / "网页 34m" / "应用 23"). Clicking one switches the series. The chart shows **hourly bars for the day**, or **daily bars for the last 7 or 30 days**, chosen by a small segmented control. Footer: "比昨天多 2h 31m ↗" plus "近 4 周日均 9h 4m". |
| **B. 分类** | col 9–12, row 1 | Copy "Pie Chart – Donut with Text". The centre shows the total, the legend lists the top 5 categories plus 其他 with %, and the footer names the largest category honestly ("未分类 55%"). |
| **C. 应用排行** | col 9–12, row 2 | Copy "Bar Chart – Custom Label" (horizontal bars with the label inside, value outside): top 6–8 apps with icons. |
| **D–G. 4 KPI cards** | row 3, col 1–6, 3 cols each | Copy the dashboard-01 KPI card: label, big number, Δ badge at top-right, a footer line plus a muted line. Use **useful** metrics: 首次→最后活跃, 深夜 0–5 点, 用过的应用, 网页时长. Optionally add a tiny sparkline at the bottom of each card. |
| **H. 近 7 天对比** | row 3, col 7–9 | Copy "Bar Chart – Multiple": this week vs last week per weekday. |
| **I. 网站** | row 3, col 10–12 | Copy "Bar Chart – Horizontal" or a simple list: top 5 sites with favicons and times. |

Optional at 1920: add a "Radial Chart" card (browser coverage %, or today vs average %) and an "Area Chart – Stacked" card (category trend over 30 days).

At 1080×720: hide footers' second lines, show fewer rows and smaller numbers. Still no scroll.

## Rest of the app

Use the same shadcn chart look everywhere:
1. **lib/charts.ts and Chart.vue** become the single source of the shadcn chart theme:
   - flat fills, radius 4 bar tops (6 for big bars)
   - dashed `--border` gridlines, no axis lines
   - 11–12px muted ticks
   - card tooltip, square legend
   - 300ms animations, no glow
2. **Every existing chart component** in `components/charts/*` adopts that look. Remove glow and gradient code.
3. **Pages keep their layouts** (apps workbench, app detail, web, site detail, categories, settings), but every card and chart is restyled to the shadcn references: card header + content + footer, Δ badges, tables in dashboard-01 table style. **Delete exotic or overdone visuals** where a plain shadcn chart says the same thing more clearly: radial clocks, stream graphs, bubble clouds, sunbursts, rank or bump charts, waveforms.
   - Allowed chart types: bar (vertical, horizontal, stacked, multiple, labelled), area (simple, stacked, gradient-free or very light), line, pie/donut, radial bar, radar (sparingly), heatmap calendar, simple tables.
