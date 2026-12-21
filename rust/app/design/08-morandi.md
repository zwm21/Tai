# 08 · Calm Morandi style (authoritative; overrides the colour/shape parts of 06 and 07)

The owner looked at the Apple-Fitness bento version and said "这个风格不行，太跳脱了". When asked what was wrong, they ticked all four problems:
- the colours are too saturated (颜色太艳)
- there are too many colours (颜色种类太多)
- the pure-black dark mode has too much contrast (黑底对比太强)
- the layout shapes are too busy (布局形状太花)

They chose a **low-saturation Morandi** palette.

Still valid from 07:
- no rings, goals, focus or insight panels
- the overview fits on one screen as a bento
- all charts restyled (minus the loud parts listed below)
- each page keeps its own distinct layout archetype (06 §5)
- density rules (06 §3)

## 1. Palette

### Light

| Role | Value |
|---|---|
| background | `#F4F3EF` (warm paper) |
| card | `#FFFFFF` |
| muted | `#EFEDE8` |
| border | `#E6E3DC` |
| border-soft | `#EEECE6` |
| input | `#DEDAD2` |
| foreground | `#2B2A28` |
| muted-fg | `#6F6B64` |
| subtle-fg | `#9A958C` |
| hover | `rgba(43,42,40,.045)` |
| **primary** (sage, used for app data) | `#5E8C7F` |
| primary-text | `#4A7266` |
| primary-soft | 12% mix |
| **secondary data colour** (mist blue, used for web data) | `#7A93AC` |
| web-text | `#5F7891` |
| positive | `#6F9A7A` |
| negative / destructive | `#B5675F` (muted brick) |
| warning | `#C29A5B` |
| grid | `#ECEAE4` |
| axis | `#9A958C` |

Categorical chart palette, 8 colours in this order. They are all low-chroma, around OKLCH C ≤ 0.07:

| # | Name | Value |
|---|---|---|
| 1 | sage | `#7E9C8F` |
| 2 | mist | `#8297AE` |
| 3 | sand | `#C8A97A` |
| 4 | dusty rose | `#BE8E8A` |
| 5 | lavender grey | `#9D93B0` |
| 6 | olive | `#A3A57E` |
| 7 | clay | `#B9876B` |
| 8 | stone | `#8E918F` |

Other / 其他 is `#D3CFC7`. Uncategorized is `#B9B4AB`.

Heat ramp, 5 levels, single hue (sage): `#EFEDE7 #DCE5E0 #B7CBC2 #8AAB9E #5E8C7F`.

### Dark (soft charcoal, **not** black)

| Role | Value |
|---|---|
| background | `#1B1B1A` |
| card | `#242422` |
| popover | `#2B2B29` |
| muted | `#2B2B29` |
| border | `#32322F` |
| border-soft | `#2C2C2A` |
| foreground | `#E6E3DD` (never pure white) |
| muted-fg | `#A39F97` |
| subtle-fg | `#78746D` |
| primary | `#8FB3A6` |
| primary-text | `#9DBEB2` |
| primary-foreground | `#1B1B1A` |
| web | `#97A9BE` |
| grid | `#2E2E2B` |

Categorical palette: `#8EAA9D #95A8BE #CDB58C #C79C98 #A9A0BC #AEB08C #C39880 #9C9F9D`. Other is `#45443F`.

Heat ramp: `#272725 #2F3934 #3E554B #5D7F72 #8FB3A6`.

### Colour discipline ("颜色种类太多")

- **A page has at most 2 data hues plus neutrals:** sage for apps and mist for web.
- **Category colours only where category is the subject.** Use them in the category share bar, category stacked bars and the categories page. Everywhere else, use primary or neutral.
- Ranked lists use a single meter colour (primary, or web for sites), not per-category colours.
- Category badges are a small dot plus a neutral text chip.
- **DB category colours are normalised to the Morandi range.** Keep the hue, clamp OKLCH chroma to ≤ 0.075 and lightness to 0.62–0.74 in light mode (0.66–0.78 in dark). Every category colour passes through this helper in lib/charts.ts.
- Δ and arrows are neutral grey. Use positive or negative colours only in tiny arrow glyphs, never for big numbers.
- **None of these anywhere:** gradients, glows, tinted or gradient-washed tiles, coloured shadows, gradient text.

### Logo

Redo it in the Morandi palette, for example a sage ring or mark with a cream or off-white T on a charcoal or sage tile. Keep the shape idea if it reads well. Use no neon.

## 2. Shapes ("布局形状太花")

- All tiles are plain rectangles with the **same radius (12px)**: no circles, no capsules, no floating dial.
- Light mode: a 1px `--border` hairline and no shadow. Dark mode: card on background with a 1px border.
- **The bento uses a regular rhythm.** All edges align on a 12-column, 3–4 row grid with a 10px gap, and there are only 2–3 tile sizes. Asymmetry is fine but quiet, e.g. one hero tile spanning 2 rows. Do not use pill or chip tiles; stat tiles are normal small rectangles.
- **Typography:**
  - Hero numerals at most 40px, weight 600, foreground colour (not brand coloured).
  - Secondary numerals 18–22px.
  - Labels 11px, muted.
  - Titles 12.5px, weight 600.
  - No coloured numerals, except a small primary accent on at most one element per tile.
- The 24h clock dial becomes a **plain hourly bar chart or a quiet radial chart inside a normal rectangular tile**. Prefer a 24-bar strip with peak marking.
- Motion is subtle: a 150–250ms fade. No count-up bounce and no hover lift; hover changes the background tint only.
- Icons: app icons as they are; UI icons are 14px stroke icons in muted colour.

## 3. Charts (07 §3 still applies, toned down)

- Bars:
  - rounded top corners (3px)
  - single primary colour by default
  - stacked category bars use the muted categorical palette with 1px background separators
  - the selected bar is primary; others go to 45% opacity
- Y labels on the right, hairline grid, dashed "平均" line in subtle-fg, a callout bubble on hover (neutral popover with no colour fill).
- Lines are 1.5px with no area fill or a 10% fill.
- Heatmaps use the single-hue sage ramp.
- Donuts and segment bars use the muted palette with 2px gaps.
- Treemaps and mosaics use the muted palette at about 85% lightness tints, with dark text.

## 4. Overview bento (variant "c" won the judge panel; restyle it)

The judges preferred variant c, the two-zone editorial layout. It lives in `app/src/pages/overview-c/`. Make it the real Overview, then apply the changes below.

- **Hero tile.** Replace the pink-washed tile with a plain white or card tile:
  - a 36–40px total in the foreground colour
  - a neutral Δ line
  - hourly bars in a single colour, or stacked by category in muted colours
  - a week mini-strip that is not neon
- **Category tile.** A share bar in muted colours with a dot legend.
- **Spotlight tile.** No orange or pink glow.
- **Clock dial.** Replace it with a rectangular "时段" tile: 24 bars with the peak hour labelled, plus first/last active times.
- **Web tile.** Mist-blue accents only, with no cyan wash.
- **Stat pills.** Turn them into 4 small rectangular stat tiles in neutral colours.
- **Heat tile.** Use the sage ramp.
- **Movers.** Use neutral bars with primary for gainers and stone grey for decliners.
- **Judges' fixes:**
  - Week view: no solid blocks in the sparklines or histograms.
  - The tile with "社交 28%" must not hide that 未分类 is 56%. Show the largest category honestly.
  - At 1920px tiles get richer instead of stretching: add columns to lists and more weeks to the heat.
  - Make sure "14 时" reads as the peak hour, not the current time.
- **Remove obsolete components:** FocusStrip, InsightRows, InsightCard, InsightList, insightRules, insightData, TrendTiles, KpiCell and anything else no longer used. Also delete the overview-a, overview-b and overview-c folders and the `/_ov` routes.
