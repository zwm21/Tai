# 10 · Overview = "Glow" style from three references (authoritative for the overview)

The owner asked for "要很炫酷的信息可视化". They were shown 6 Dribbble dashboards and chose the **3 + 6 + 2 combination**.

**Reference images** (open them with the Read tool and look at them before designing):

| File | Shot | What to take from it |
|---|---|---|
| `design/ref/ref3-sentiment.jpg` | "Control AI Policy Platform" | **The main template.** Overall composition, card treatment, typography, number row, gauge and sidebar. |
| `design/ref/ref6-brainwave.jpg` | "BrainMed+" | Glowing **waveform rows** on a shared 24h time axis (one labelled row per signal, value at the right end), glowing labelled bar blocks, a gradient time scrubber along the bottom, and small wave cards. |
| `design/ref/ref2-barcode.jpg` | "CyberDefend" | Dense **barcode strip**: hundreds of thin bars across the full width, mirrored above and below a baseline in two colours. Also a **colour-band timeline**, i.e. vertical stripes whose colour changes along time. |

What still applies from earlier specs:
- no rings, goals, focus or 专注, and no insight panels
- one screen, no vertical scroll, at 1440×900, 1280×800, 1920×1080 and 1080×720 (content height = viewport − 44px), in day and week view (`?r=week`), light and dark
- random palette (09 §2): colours come only from CSS vars (`--primary`, `--chart-1..8`, `--heat-*`, `--web`) and re-theme live on `tai:palette`
- real data (2.5 years, about 56% of time in 未分类)

The owner's latest complaints about the previous overviews: charts drawn ugly and rough, too complex to read, too little information, bad layout.

## 1. Visual language (copy ref3 closely)

### Canvas and cards
- **Dark canvas.** In dark mode: a near-black background with a very subtle radial tint of the primary colour from the top-left (about 6% opacity), and optionally a faint noise or vignette.
- **Light mode is still required.** It is a light version of the same design: off-white canvas, white cards with a soft shadow, and glows turned into soft colour fills. Dark is the hero look, and the screenshots judge dark first.
- **Cards** (ref3):
  - radius 14–16px
  - fill = slightly lighter than the canvas (`rgba(255,255,255,0.03–0.05)` on dark), with a 1px `rgba(255,255,255,0.06)` border
  - no heavy shadows
  - optional inner gradient from the top

### Typography (ref3)
- Large numbers are light weight (300–400), 30–44px, with **small unit suffixes** ("88 M" in ref3 becomes "11 h 18 m" here).
- Labels are 12–13px muted. Small coloured tags or chips mark states.

### Number row (ref3, top of the main chart card)
- 5 metric chips in a row. Each chip has a thin coloured left bar (2px, in the series colour), a label and a big number.
- **The chips double as the legend** of the main chart: hovering a chip highlights its series.

### Glow
- Series lines and bars get a soft glow: SVG `feGaussianBlur` of the same colour at 30–50% opacity, or a CSS `drop-shadow` filter.
- Bars use a **vertical gradient** from the series colour to a darker or transparent version (ref3 stacked bars).
- Do not glow everything. Glow only highlights and series edges.

### Tooltip (ref3)
- A dark glass card with a date range title and small value chips, each with a coloured dot.
- A vertical highlight column runs behind the hovered time slot.

## 2. Overview layout (adapt ref3's 3-column composition)

At 1440×900 the grid is a **left column (~22%) | centre (~52%) | right column (~26%)**. A header row sits above the columns.

### Header
- greeting, date and a one-line factual summary
- 日/周 segmented control, ‹ › stepper and the 今天 button (as before)

### Centre: the main chart card (ref3 centre)
- **Number row** of 5 chips: today's screen time, apps used, active hours, first → last, web time. Each chip shows Δ vs the comparison period in small text.
- **Main chart:** a stacked bar chart of the **last 30 days (day view) or last 12 weeks (week view)** by category, in the ref3 style:
  - many thin bars with gradient fill and glow on the top segment
  - right-aligned axis labels and faint gridlines
  - dark glass tooltip with a highlight column
  - the selected day highlighted
- **Barcode strip (ref2)** along the bottom of the same card, full width:
  - one thin bar per 10-minute slot of the selected day (144 bars) across 24h
  - bars mirrored above and below a baseline: top = app screen time in that slot, bottom = web time
  - colours: top `--primary`, bottom `--web`
  - hour labels below
- **Colour-band timeline (ref2)** directly under the barcode: a thin 10–14px strip where each slot is coloured by its dominant category. This is the day's category "DNA".

### Left column (ref3 left)
- **Gauge card** (ref3 "Sentiment Rate" plus the semicircle gauge):
  - a semicircle gauge of the **share of today vs the 4-week daily average**, OR a category share gauge
  - big number in the middle; 3 small stat chips below (e.g. 社交 27% / 浏览 15% / 工具 2%, each with a mini progress tick as in ref3)
- **Mini stat grid** (ref3 "Engagement"):
  - 4 small cells, each with an icon, a label, a number and a tiny Δ
  - candidate metrics: 深夜 0–5h, 新应用, 网页数, 最长连续使用天数
  - Do not repeat metrics that are already in the number row.

### Right column (ref3 right, plus ref6 waveforms)
- **Waveform card (ref6 "Activity and Productivity"):**
  - top 5 apps today as labelled rows (icon + name on the left, today's total at the right end)
  - each row is a **glowing waveform across 24h** made from the app's 10-minute or hourly seconds, smoothed and drawn as a glowing line
  - shared hour scale on top
  - rows in chart colours
- **Execution-rate style card (ref3 "Execution Rate"):**
  - a big percentage, e.g. **browser coverage**, or **today vs average %**
  - a "last period +x%" chip
  - a **segmented tick meter**: many thin vertical ticks, filled up to the value, as in ref3
- **List card (ref3 "Federal Entities"):** top sites today as rows with favicon, name and time, using ref3's row style (chevron, subtle row cards).

### Bottom scrubber (ref6), optional
- A thin gradient time scrubber (0–24h) under everything.
- Dragging it shows "what was active at that time" in a tooltip.
- Include it only if it fits without scroll.

### Other sizes
- **1080×720:** collapse to 2 columns. The left column cards move under the right column, or become smaller, and some details are hidden through container queries. Still no scroll.
- **1920×1080:** widen the centre chart and show more rows or bars. Do not stretch empty space.

## 3. Data notes (real data)
- 10-minute resolution is not stored. Hourly seconds per app exist (`HoursLogModels`), and per-visit web rows with timestamps exist.
  - For the barcode, use **hourly data split into 6 sub-bars with a deterministic smooth interpolation**, OR better, plain hourly bars (24 thick bars rather than 144) if interpolation would fake data.
  - **Do not fabricate.** Prefer 24 or 48 honest bars for apps. Web visits can be placed at minute precision from `LogTime` + duration.
  - Choose the densest **honest** resolution and say which in the tooltip.
- Waveforms: hourly series smoothed with a monotone cubic is honest. Do not add noise.
- Week view:
  - the main chart covers 12 weeks
  - barcode, colour band and waveforms show the **average day of the selected week**
  - numbers are week totals or daily averages

## 4. Quality bar
- Side-by-side with ref3 it should feel like the same designer made it. Spacing, type sizes, card fills and glow intensity are deliberate, not default ECharts.
- Every number is readable and every chart is understandable within 2 seconds. No exotic chart types.
- Tooltips on everything. Animations on load: bars rise, waveforms draw in, numbers count up subtly.
