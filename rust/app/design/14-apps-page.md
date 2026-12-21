# 14 · 应用页（Apps）— 第四轮定稿：全部应用列表 + 4 张图

2026-12-18. **This document replaces every earlier version completely** (round 1 "密度太低", round 2 high-density bento,
round 3 three chart sets). Round 4 follows the owner's spec, verbatim:

> 这三套可以组合一下，图2的零碎程序有多少+图2的从哪天开始的+第三套的常一起用+第三套的一天里几点用，然后这里应该不全是图表，
> 应该是现在这样的，能看见全部应用列表的，以及点击可以进入此app的详情里查看完整情况……目前估计这4个图表就够了，再补上我说的列表吧
>
> 这个列表应该显示全部使用过的应用，且应该有丰富的筛选和排序操作，比如一个tab可以切换显示应用还是显示网站，默认按照最近使用在前排列，
> 等等都应该考虑到，这个列表页不单单是显示，如果有额外的宽度还可以再上面显示一些图表，加一些字段列等等

Round 4b (after reviewing round 4a `final.png`), verbatim:

> 首先列表应该在左侧，其次这个筛选太多功能太复杂了，需要简化一些，只保留高频功能

So: the list card moved to the **left**, the charts to the **right**, and the list chrome was cut from 4 rows + a summary
block to **one toolbar row + one quick-scope row** (§2.2). Everything removed is listed in §2.9 with the reason.

Rules it also follows: 13-header-insights §8 (banned: KPI tile rows, donut, rings, scores), §9.2 (plain Chinese), §9.3.1 (bare
icons, no plates), §9.3.3 (no thick left edges), §9.6 (no blank areas on low-data days), §9.8.x (achromatic icons = neutral
ink); memory `tai-ui-direction.md` (shadcn look, one screen, no page scroll, overview-like calm density — `ins4/lead/ov.png`).

**Mocks** (real data from the DB snapshot `tai_tools/apps_rd/db/data.db`, NOW = 2026-12-16 19:02), all in `tai_tools/apps_rd4/`:

| file | what |
|---|---|
| `final.png` | day 2026-12-14, light, 1440×900 |
| `final_dark.png` | same, dark |
| `final_week.png` | week of 12-14 (live week) |
| `final_low.png` | today 12-16 (little data) |
| `final_month.png` | Nov 2026 (past month: scope reads `11 月用过`) |
| `final_1080.png` | 1080×720 (two tabbed chart cards on the right) |
| `final_1920.png` | 1920×1080 (extra list columns) |
| `final_hover.png` | a row hovered: underline, hand cursor on the name, checkbox, category caret, chevron |
| `final_filter.png` | 分类 = 未分类 + scope 很久没用 → 符合 168 个; 3 rows selected → batch bar, half-checked header |
| `final_sort.png` | 排序 menu open |
| `final_cat.png` | 分类 dropdown open (dots + counts) |
| `final_sites.png` | 网站 tab + right-click menu |
| `final_cols.png` | ⋯ menu open with the 显示哪些列 submenu |

Generator: `apps_rd4/fw/fdata.py` (read-only SQL → `fw/fdata.json`), `apps_rd4/fw/fgen.py` (4a kept as `fgen_r4a.py`,
4b first pass as `fgen_r4b.py`), shots
`fw/shot.sh <day14|day16|week14|month11> <light|dark> <W> <H> <name> [apps|sites] [plain|filter|menu|hover|cols|sort|cat]`.

Round-4 history: two layouts were mocked (`l1*` = list left, charts 2×2 right; `l2*` = charts left, list right). The critic
scored them 90 vs 89 and L2's charts were kept (faithful to the round-3 originals the owner picked: d2 horizontal swarm, d2
lifelines with left dates, d3 arcs, d3 ridgeline). In 4b the owner asked for the list on the left, so the L2 grid is
**mirrored**: list left, the same four charts right with their internal layout unchanged.

---

## 0. 一句话

应用页 = **一张全部应用（或网站）的清单**，放在左边，默认最近用过的在最上面，能搜、能按分类筛、能排序、能批量改分类；点一行进这个应用的详情页。
右边 4 张小图回答清单回答不了的 4 个问题：**几点用、常和谁一起用、零碎程序有多少、从哪天开始用的**。
没有数字卡片排、没有面积图、没有圆环、没有右侧详情面板，列表上面也没有汇总块。

---

## 1. 布局 Layout

Top bar unchanged (44 px): brand · 记录中 · theme · title "应用 · 12月14日 周一" · nav · **日/周/月/年/自定义** · ‹ period › · window buttons.
Page padding 12, gap 8, card radius 8, 1 px border, no page scroll.

### 1.1 1440×900 (and every width 1200–1799)

```
grid-template-columns: <list> <ridge> <arcs>
grid-template-areas: "t r a" / "t s s" / "t l l"
```

| area | card | size at 1440×900 |
|---|---|---|
| t | 全部应用 list, **left**, full height | 634 × 832 (45 % of the usable width) |
| r | 一天里几点用 | 440 × 273 |
| a | 常一起用的 | 326 × 273 |
| s | 零碎程序有多少 (spans r+a) | 774 × 192 |
| l | 从哪天开始用的 (spans r+a) | 774 × 351 |

- Column widths: list = 45 % of (usable width − gap); right block = rest; ridgeline : arcs = 57.5 : 42.5.
- Row heights of the right block: 33.5 % / 23.5 % / rest.
- Why: the list is what the owner reads first, so it sits on the left (reading order); the arcs and the ridgeline need
  width, so they share the top row; the swarm is a log axis, so it is a short full-width band; the lifelines need rows,
  so they get the tallest band (9 + 2 rows). The list gets full height so ~23 rows are visible.
- None of the charts depends on its horizontal position: all labels keep ≥ 12 px from their card edge after mirroring.

### 1.2 ≥ 1800 (1920×1080)

Same areas (list left); list = 53 % (1001 × 1012), ridgeline 505 × 334, arcs 374 × 334, swarm 887 × 234, lifelines 887 × 428.
The list adds 占比 · 第一次用 · 用过几天 · 常用时段 columns (§2.4); ~29 rows visible. No summary line — the empty space
on the scope row stays empty.
The lifelines get 11 + 3 rows, the ridgeline 7 rows.

### 1.3 < 1200 (1080×720)

```
grid-template-columns: <list> <charts>;  grid-template-areas: "t r" / "t l"
```

- List = 50 % (524 × 652) on the **left**. The 4 charts become **2 tabbed cards** on the right: top card
  `一天里几点用 | 常一起用的`, bottom card `从哪天开始用的 | 零碎程序有多少`. The card title is the tab strip (active = 600
  weight + 2 px underline, inactive = muted). Default tabs: 一天里几点用 and 从哪天开始用的. The chosen tab is remembered in
  localStorage (`apps.narrowTabs`).
- List: search shrinks (124 px); 排序 shows a 12 px sort icon instead of the word 排序 (`⇣≡ 最近使用 ▾`) so it does not read
  like a filter; an active 分类 shows just the chosen name (`未分类 ×`); columns dropped by the rule in §2.4. ~17 rows.
- Top bar: the breadcrumb title (`应用 · 12月14日 周一`) is hidden — it collided with the nav capsule, and the nav already
  highlights 应用 while the period nav shows the date.

### 1.4 Card anatomy (the 4 chart cards)

Header 44 px (13 px / 600 title + one 11 px muted legend line + optional switch on the right) · body · footer 24 px with
one plain sentence (11.5 px muted, ellipsis). No card has its own scroll.

---

## 2. 全部应用 list (card `t`)

### 2.1 What it lists

- **Every app ever recorded** (all-time catalogue), not only the selected period. The period only drives the period
  columns (本期时长, 和上期比, 占比), the quick-scope counts and the row dimming.
- Real numbers (snapshot): 1160 apps in `AppModels` with logs (Codex 884 merged into 1040 — see §7.6); **601 shown**,
  559 hidden as 后台程序 (switch in the ⋯ menu). Sites: 8172 with logs, **7790 shown**, 382 本机地址 hidden.
- **The total is said once**: in the tab (`应用 601`). The scope tab reads plain `全部` (no number) and the footer does not
  repeat it. The lifeline footer ("601 个应用里…") is a sentence about the chart and may use it; the charts say their own
  window ("近 30 天用过的 62 个应用").

### 2.2 Chrome above the table (2 rows, 40 + 30 px, then the 28 px header)

**Row 1 — toolbar** (left → right):

1. **Tabs** `应用 601 | 网站 7790` — segmented, count muted.
2. **Search** — directly after the tabs (8 px gap), fixed width (176 px at 1200–1799, 360 px at ≥ 1800, 124 px < 1200) so
   nothing jumps when a filter is set. Placeholder `搜索` only, no shortcut hint (`Ctrl F` still focuses it). Matches name,
   process, alias, description / title, domain, alias; case- and width-insensitive; pinyin initials are a nice-to-have.
3. spacer (all free space sits here).
4. **分类 ▾** — the only real filter (`final_cat.png`). Menu: `全部分类 601` · ─ · each category with its colour dot and
   member count, by count, **未分类 last** (hollow ring). Single choice. When set the button becomes a muted filled chip
   `分类：未分类 ×` (no extra spaces; < 1200 just `未分类 ×`); × clears it. The chip grows to the left into the spacer.
5. **排序 最近使用 ▾** (`final_sort.png`). Options, current one checked:
   `最近使用`（default）· `这天用得最多`（label follows the period: 今天 / 本周 / 12/7 那周 / 这个月 / 11 月…）· `一共用得最多` ·
   `第一次用` · `名称`. Clicking a column header also sorts (§2.3).
6. **⋯** (26 px icon button, `final_cols.png`) — the low-frequency settings:
   - `显示哪些列 ›` — submenu opening to the left: checklist 应用名称 (固定; its checkbox at 40 % opacity, not clickable) ·
     分类 · 最近使用 · 本期时长 · 比上期 · 一共 · 近 30 天 · 占比 · 第一次用 · 用过几天 · 常用时段 · 进程名 / 域名, then
     `恢复默认`. Stored per tab (`apps.cols.apps`, `apps.cols.sites`). The width-driven drop list (§2.4) always applies on top.
   - `显示后台程序 559` (switch, off) — 网站 tab: `显示本机地址 382`.
   - `显示已忽略的` (switch, off) — ignored rows are mixed in, muted, with a small `已忽略` tag in the 分类 cell.

**Row 2 — quick scope** (text tabs, 12 px, active = foreground 600 + 2 px underline; counts 10.5 px subtle digits;
one click, single choice):

`全部 · 这天用过 20 · 很久没用 521`

- 用过 = time in the period > 0. Label follows the period and only says 今天 / 本周 / 这个月 when the period really is the
  current one: day → `今天用过` / `这天用过`; week → `本周用过` / `12/7 那周用过`; month → `这个月用过` / `11 月用过`;
  year → `今年用过` / `2025 年用过`; custom → `这段时间用过`.
- 很久没用 = last day more than 60 days before the period end.
- The counts follow the 分类 filter (e.g. 未分类 → `这天用过 10 · 很久没用 168`).
- Nothing else lives on this row (no summary, no toggles).

### 2.3 Sort

- **Default = 最近使用, newest first** (last-used timestamp, minute precision).
- The 排序 menu has the 5 options of §2.2. Column headers are also clickable: first click = the column's natural order
  (times/durations desc, names asc), second click reverses; the active header is 600 weight with ↓/↑ (and the 排序 button
  then shows that column's name). Ties → last used desc → id.
- 名称 uses `localeCompare('zh-CN')`.

### 2.4 Columns

| key | header | width | content |
|---|---|---|---|
| cb | ☐ | 16 | checkbox; visible on hover; **as soon as one row is selected, every row shows an empty checkbox** and the header shows half-checked `−` (all filtered rows selected → ✓) |
| name | 应用 / 网站 | flex ≥ 120 | bare 16 px icon · name (500) · muted process `chatgpt.exe` / domain `x.com` (only when it differs from the name; **hidden entirely when it would get < 56 px** — a few letters say nothing; the full process name is in the name's tooltip) |
| cat | 分类 | 66 | 7 px dot (category colour; black/grey categories → neutral ink; 未分类 = hollow ring) + name; on hover a caret → inline dropdown to change it |
| last | 最近使用 | 64 | `56 分钟前` / `2 小时前` / `昨天` / `前天` / `3 天前` / `12/8` / `2025/12/17`. Last 2 days in normal ink, older muted |
| t | period header (`12/14`, `今天`, `本周`, `11 月`, `2026`) | 50 | period time, 600 weight; subtle `—` when 0 |
| cmp | 比前一天 / 比昨天这时 / 比上周这时 / 比 10 月 | 72 | plain words: `多 26m` (orange) · `3 倍` (orange, when ≥ 2× and previous ≥ 10m) · `新来的` (orange, first use inside the period) · `少 2h 23m` (muted) · `差不多` (subtle, within max(5m, 15 %)) · `前一天没用` / `上周没用` / `10 月没用` (**always muted grey**) · subtle `—` when both are 0 (same dash as the period column) |
| ever | 一共 | 46 | all-time total |
| tr | 近 30 天 (月/年: `11 月每天`) | 78 (14 px left padding + 64 bars) | 30 bars × 1.4 px, icon colour, baseline hairline; days with 0 are empty; `—` if nothing in the window |
| share | 占比 | 38 | ≥ 1800 only; `20%`, `<1%`, `—` |
| first | 第一次用 | 70 | ≥ 1800; `5/20`, `2024/5/24` (muted) |
| nd | 用过几天 | 56 | ≥ 1800; `908 天` |
| pr | 常用时段 | 98 (14 px left padding + 84) | ≥ 1800; 24 cells × 2.9 px, opacity = share of that hour over all time, icon colour |
| chev | | 14 | `›`, visible on hover |

Live-period comparison is cut at the current hour (今天 19 点前 vs 昨天 19 点前; 本周到今天 19 点 vs 上周同一时刻).

**Responsive (automatic)**: < 1800 → base set (cb, name, cat, last, t, cmp, ever, tr, chev). ≥ 1800 adds share, first, nd,
pr. When the name column would be < 120 px, drop in this order: **比上期 → 一共 → 分类** (一共 is read more often than 比上期).
At 1080×720 this leaves checkbox · 应用 · 分类 · 最近使用 · 本期 · 一共 · 近 30 天 · chevron (`final_1080.png`).

### 2.5 Summary — dropped

The round-4a summary block (`601 个应用 · 一共 8739h` + the **最后一次用在** stacked bar; at ≥ 1800 also the 7 small
columns and the 一共用了多久 bar) is **removed** at every width. It repeated the total and duplicated what the quick scope
and the 从哪天开始用的 chart already say. A one-line `应用一共用了 8739h · 这天一共 11h` tried at 1920 was also dropped
(overview information, not list information).

### 2.6 Rows

- 30 px, radius 6, tabular numbers, 12 px. Rows not used in the period: name 400 weight muted, period cell `—`.
  The list body fades out over its last 26 px so the last half row is not hard-cut.
- **Hover** (`final_hover.png`): grey fill, `cursor:pointer`, name underlined (foreground at 60 %, 1 px, 3 px offset),
  checkbox shows, category caret shows, chevron shows. No tooltip bubble (the footer hint is enough).
- **Click** a row → `/app/:id` (`AppDetail.vue`) or `/site/:id` (`SiteDetail.vue`), passing the current period in the query
  (`?p=day&d=2026-12-14`). Enter on the focused row does the same; ↑/↓ move focus; Space toggles the checkbox.
- **Ctrl/Shift-click** or the checkbox → selection. With ≥ 1 selected the footer becomes the **batch bar**
  (`final_filter.png`): `[−] 已选 3 个 · 改分类 ▾ · 忽略 · 取消 …… 符合 168 个` (the leading box is half-checked, not ✓,
  so it does not read as "all selected"; the right side only appears when a filter is on). 改分类 opens the category list
  (`set_app_category(appIds, categoryId)` / `set_site_category`); 忽略 adds all to the ignore list (confirm dialog listing
  the names). Esc clears the selection.
- **Right-click** → menu (reuse `appMenu()` in `lib/actions.ts`, reordered):
  - 应用: 打开详情 (Enter) · 改分类 › · 设置别名… · 打开所在文件夹 · 复制进程名 · ─ · 忽略这个应用 (or 取消忽略) · 清空统计 (danger).
  - 网站: 打开详情 · 改分类 › · 设置别名… · 在浏览器里打开 · 复制域名 · ─ · 忽略这个网站.
  - If the right-clicked row is part of a selection, the menu acts on the selection (改分类 / 忽略 only).
- **Footer** (30 px): `另有 559 个后台程序没显示` … right `点一行看详情 · 右键更多` (subtle). Sites: `另有 382 个本机地址没显示`.
  (No `共 601 个应用` — the tab already says it. When 显示后台程序 is on the left clause disappears.)
- **Virtual scroll** (fixed 30 px rows, overscan 8) inside the card; sticky header; thin scrollbar thumb.
  7790 sites must scroll at 60 fps — render only visible rows; sparkline/strip SVGs are built lazily per visible row.

### 2.7 State in URL and localStorage

URL query (shareable, survives reload; period params `p,d,s,e` unchanged):
`tab=apps|sites · q= · scope=all|used|stale · cat=3 (0 = 未分类) · sort=last|t|ever|first|name|<column> · dir=asc|desc`.
Defaults are omitted from the URL. localStorage keeps the last used `tab`, `sort/dir`, the ⋯ switches (`bg`, `ignored`),
the column choice and the 1080 chart tabs; `q`, `scope`, `cat` live only in the URL so a fresh visit starts unfiltered.

### 2.8 Empty states

- No match: one line in the list body `没有符合的应用` + link `看全部` (resets q, scope, cat).
- 网站 tab with no browser extension data: `还没有网站记录 · 装上浏览器插件后这里会列出每个网站` + button 去设置.
- The period has no data (e.g. a future day): the list still shows everything (it is all-time); 本期 column all `—`;
  the 这天用过 scope shows 0.

### 2.9 Removed in round 4b and why

The owner: **"这个筛选太多功能太复杂了，需要简化一些，只保留高频功能"**. Kept = what is used every visit (switch
apps/sites, search, one category filter, sort, the two scopes "used in this period" / "long unused"). Everything else is gone
or moved into ⋯:

| removed (4a) | why / where it went |
|---|---|
| six state pills `全部 · 这天用过 · 这天没用 · 新出现 · 很久没用 · 已忽略` | cut to the 3-item text scope row. 这天没用 ≈ 全部 − 用过 (no question anyone asks); 新出现 is answered by 从哪天开始用的; 已忽略 → ⋯ `显示已忽略的` |
| dashed filter pills 一共用了 / 第一次用 / 有别名 | low-frequency; sort by 一共 / 第一次用 covers the need; the swarm chart shows the 一共 bands |
| 分类 as a dashed multi-select pill | now the single 分类 ▾ dropdown in the toolbar, single choice |
| exposed 后台程序 / 本机地址 switch | ⋯ menu |
| active-filter chip row + 清除筛选 | only 分类 can be "on" and it carries its own × |
| summary block (count + 最后一次用在 bar; 1920 bars) | §2.5 |
| `列` button | ⋯ → 显示哪些列 |
| `窗口窄时自动收起列` switch | always on, not a setting |
| `Ctrl F` kbd hint in the search box | noise; the shortcut still works |
| first-time hover tooltip | clutter; underline + hand + chevron + footer hint suffice |
| 排序 options 使用天数 / 和上期比 / 分类 | still reachable by clicking those column headers |

---

## 3. 一天里几点用 (card `r`, ridgeline — from round-3 d3)

**Question**: 一天里我几点用这些应用？
**Form**: one ridge per top app (smoothed 24-hour profile), names in a left gutter, values in a right gutter.

- Rows: top apps by time in the window, 4–7 depending on height (6 at 1440, 7 at 1920/1080). Ridge height ≤ 36 px,
  rows overlap a little; fill = icon colour at 34 % (dark 42 %), stroke 1.4 px.
- Left gutter 92 px: 14 px icon + name (`Chrome`, `T3 Code`). Never overlaps the curves.
- Peak: 2.6 px dot + `17 点` (9.5 px, halo in the card colour). Peak labels are drawn after all ridges so a later
  ridge's fill never covers them.
- Right gutter: two columns with headers `平均/天` and the period (`这天` / `今天` / `本周/天`):
  Chrome `2h 32m · 1h 39m`, Claude `1h 57m · 2h 13m`, Codex `1h 55m · 1h 11m`, T3 Code `49m · 2h`, Telegram `35m · 28m`,
  Weixin `30m · 1h 50m` (12-14). `没用` when the period has nothing. Month/year: one column only.
- X axis 0 3 6 … 24 点 (every 6 h when the plot is < 300 px); 0–6 shaded and labelled `夜里`.
- Footer: grouping by part of day: `Chrome、Codex多在下午用；Claude多在晚上用；Weixin多在上午用`.
- Switch `30 天 | 90 天` (hidden for 月/年 where the window is the period).
- Round-4 fix: the dashed "this period" curve of L2 crossed into neighbouring rows; it is replaced by the right-hand
  number column (L1 had shown that tick marks were noise).

| period | window | what changes |
|---|---|---|
| 日 / 周 / 自定义 ≤ 31 天 | 30 (or 90) recorded days ending at the period end (today excluded while live) | right column = this day / this week per day |
| 月 / 年 / 自定义 > 31 天 | the period itself | legend `11 月平均每小时用几分钟`, one value column |

Low data (today 12-16): the window is still 30 days → full card; the 今天 column shows `31m`, `10m`… (`final_low.png`).
Interactions: hover a ridge → tooltip `Chrome · 17 点平均 24m（近 30 天）`; click icon/name → `/app/:id`.
Sites tab: same, with favicons (`哔哩哔哩 44m/天`, peak `20 点`); local addresses excluded.

---

## 4. 常一起用的 (card `a`, arcs — from round-3 d3)

**Question**: 哪些应用常常同时开着？
**Form**: 8 nodes on a baseline (icon 16 px + hours that app was active below), arcs between pairs.

- Pair value = number of clock hours in the window where **both** had ≥ 5 min (sites ≥ 3 min).
- Arc width 1.6–8 px on a √ scale (secondary encoding); only the **top 3** arcs carry a label (`135h`, `123h`, `91h`,
  10.5 px, halo), skipped when it would collide. Arc heights are scaled so the tallest apex sits ~16 px under the card
  header (no empty band above sparse arc sets, e.g. the sites tab). Pairs < 15 % of the strongest are not drawn (max 10 arcs).
- Colour: 日/周 — arcs whose pair was also together in the period are coloured with the left node's icon colour, others
  ink at 20 %; legend `彩色 = 这天也一起开着`. 月/年 — top 3 coloured.
- Footer 12-14: `这天最多：Claude + T3 Code，5 小时`; week: `本周最多：Claude + T3 Code，13 小时`; month:
  `Chrome 和 Codex 一起开了 153 小时`; nothing in the period: `这天还没有一起开着的；平时最多：Chrome + Codex`.
- **Weak data fallback**: when the strongest pair < 12 h or fewer than 3 pairs qualify, no arcs; the card lists the top 5
  pairs as rows `icon 哔哩哔哩 + icon Github … 18h` with one note `网站之间很少同时开着，所以这里只列出来，不画弧线`.
  (The sites tab at 12-14 has 18h / 3h / 3h → arcs; Nov sites 11h → list.)
- Window: 日/周 = 30 days (sites 60 days); 月/年 = the period.
- Interactions: hover an arc → `Claude + T3 Code · 一起开了 123 小时（近 30 天）· 这天 5 小时`; hover a node highlights its
  arcs; click a node → `/app/:id`.

---

## 5. 零碎程序有多少 (card `s`, icon swarm — from round-3 d2)

**Question**: 有多少应用只是零零碎碎开了一下？
**Form**: one bare 14 px icon per app placed on a **log time axis** (1m … 50h), beeswarm-stacked, three zones.

- Zones with header `零碎 · 不到 10m 37 个 共 43m` · `一般 · 10m–5h 16 个 共 11h` · `大头 · 5h 以上 9 个 共 259h` (12-14).
  The small zone has a soft grey panel; the others are separated by dashed lines.
- Icons used in the period are solid; others 40 % (dark 50 %). Legend `实色 = 这天用过（20 个）` (日/周 only).
- Footer: `9 个应用占了 96% 的时间；37 个加起来才 43m，多半是后台或装完就没再开`.
- Action `收起这 37 个` (header right): folds the small zone into one line `37 个 加起来 43m · 已收起 · 点这里展开`;
  remembered in localStorage. **Auto-folds when the small zone has > 70 items** (the sites tab: `71 个 加起来 3h 59m`,
  button reads `展开这 71 个`). Sites under 1 minute are not drawn: `158 个不到 1 分钟的没算`.
- Window: 日/周 = 30 days; 月/年/自定义 > 31 天 = the period (Nov: `11 月用过的 55 个应用`, 34 / 14 / 7).
- Background apps follow the list's ⋯ 显示后台程序 switch (same rule, §7.5) — when the switch is on, they are drawn too.
- Interactions: hover an icon → `PowerToys · 近 30 天 32m · 这天没用`; click → `/app/:id`. (Round 4a let a zone header
  set the list's 一共用了 filter; that filter was removed in 4b, so zone headers are not clickable.)

---

## 6. 从哪天开始用的 (card `l`, lifelines — from round-3 d2)

**Question**: 这些应用是从哪天开始用的，中间停过吗？
**Form**: one row per app: `2024/5 起` + icon at the first day, an 8 px bar from first to last use.

- Bar colour depth = hours in that month (√ scale, min 26 % opacity), icon colour (ink for black/white icons).
- Gaps ≥ 45 days = dotted line; label `停了 117 天` inside the gap when it is > 52 px, else a small `停 47 天` above it
  when there is room (labels de-collided).
- Right block: name · `用过几天` · `一共` (headers above: `应用` / `用过几天 · 一共`). `908 天 3273h`.
- Rows: period's top apps by time in the period; topped up with 30-day regulars when fewer (low-data days are never blank),
  then a **hairline separator** and 2–3 **很久没用** rows (faded, `2025/8 后没再用`): Cursor `2026/3 后没再用`, SCPSL.
  1440: 7 + 2 rows; 1920: 11 + 3; 1080: 7 + 2.
- Dashed end line at the period end, label `12/14` / `现在` (live) / `11/30`; 月/年 shade the period.
- X axis from the first recorded month (2024/5), year ticks + half-year dotted.
- Footer: `601 个应用里 521 个已经两个月没打开 · T3 Code 是 11/22 才开始用的` (newest first-use among the rows).
- Interactions: hover a month → `Chrome · 2026 年 11 月 77h`; click a row → `/app/:id`.

| period | rows | end line |
|---|---|---|
| 日 | this day's top (Claude, T3 Code, Weixin, Chrome, Codex, QQ, 企业微信) | `12/14` |
| 今天 | today's top, topped up | `现在` |
| 周 | the week's top | `现在` |
| 月 | the month's top (Chrome, Codex, Claude, Telegram, QQ, Weixin, Electron) | `11/30` + shaded November |

---

## 7. Data sources and backend

All dates are local; "live" means the period contains today, cut at the current hour. Existing helpers are reused:
`merged_hours()` (hour cap 3600 s), `app_cols()/row_app()`, the site hour sum used by `site_usage_in_hour`.

### 7.1 New command `app_catalog` (the list) — tai-core `Db::app_catalog`

```rust
#[tauri::command]
pub fn app_catalog(st, start: String, end: String, prev_start: String, prev_end: String, prev_cut_hour: Option<u32>)
    -> R<Vec<CatalogRow>>
pub struct CatalogRow {
    app: App,                 // id, name, alias, description, file, category_id, icon_file
    first_day: String,        // yyyy-MM-dd
    last_day: String,
    last_used: String,        // yyyy-MM-dd HH:mm (last hour row + its seconds)
    days: i64,                // distinct days with time > 0
    total: i64,               // all-time seconds
    period: i64,              // seconds in [start, end]
    prev: i64,                // seconds in [prev_start, prev_end] (last prev day cut at prev_cut_hour when live)
    background: bool,         // §7.5
    ignored: bool,            // IgnoreProcessList / regex (reuse apps_ignored) — for ⋯ 显示已忽略的
}
```

SQL (one pass per table, joined in Rust):

```sql
-- all-time per app
SELECT AppModelID, MIN(Date), MAX(Date), COUNT(DISTINCT substr(Date,1,10)), SUM(Time)
  FROM DailyLogModels WHERE AppModelID <> 0 AND Time > 0 GROUP BY AppModelID;
-- period and previous period (two range sums; the cut day comes from HoursLogModels < cut hour)
SELECT AppModelID, SUM(Time) FROM DailyLogModels WHERE Date >= ?1 AND Date <= ?2 AND AppModelID <> 0 GROUP BY AppModelID;
-- last used: last hour row per app and its seconds
SELECT AppModelID, MAX(DataTime) FROM HoursLogModels WHERE AppModelID <> 0 GROUP BY AppModelID;
SELECT h.AppModelID, MIN(SUM(h.Time),3600) FROM HoursLogModels h JOIN (…max…) m
  ON h.AppModelID = m.AppModelID AND h.DataTime = m.t GROUP BY h.AppModelID;
```

Measured on the snapshot in Python: < 0.3 s for 1160 apps. Cache per (start, end) in the page; invalidate on the
tracker's minute tick only for the live period.

`site_catalog` — same shape with `WebSite` and `local: bool` (domain `localhost`, `127.*`, `192.168.*`, `10.*`,
`chrome-*`, `edge-*`, `about`, `file`, empty), from `WebSiteModels` + `WebBrowseLogModels` (hour rows summed, capped at
3600 s per hour, like `site_usage_in_hour`).

### 7.2 Row visuals — `catalog_sparks(kind, ids, end)`

Called only for visible rows (virtual scroll), batched 40 ids:
`{ id, d30: [f32; 30] /* minutes per day ending at end */, hours: [f32; 24] /* all-time hour profile, minutes */ }`.
`d30` from `DailyLogModels`/site daily sums; `hours` from `HoursLogModels` grouped by `substr(DataTime,12,2)`
(the existing `insight_hour_profile(start, end, app_id)` gives one app; the new command batches it).

### 7.3 Charts — reuse where possible

| card | command | notes |
|---|---|---|
| 一天里几点用 | `insight_hour_profile(start, end, app_id)` per top app (exists) + `app_usage(start,end,take=7)` for the top list; the period column from `app_usage(period)` | 90-day switch = second call; sites need `insight_web_hour_profile` (new, mirrors it on `WebBrowseLogModels`) |
| 常一起用的 | **new** `insight_co_use(kind, start, end, min_secs, top=8)` → `{ nodes:[{id, hours}], pairs:[{a, b, hours, hours_in(ps,pe)}] }`; one scan of `merged_hours` (or site hours), set intersection per pair in Rust | min_secs 300 apps / 180 sites |
| 零碎程序有多少 | `app_usage(windowStart, end)` (exists, all rows) + period `app_usage` for solid/faded | sites: `site_usage` |
| 从哪天开始用的 | **new** `insight_lifelines(kind, ids, end)` → per id `{ first, last, days, total, months:[secs], gaps:[{from,to,days}] }` (gap ≥ 45 days); ids = period top + `insight_top_streaks`-style "stopped" list: **new** `stopped_apps(end, min_total=30m, take=3)` | monthly sums: `GROUP BY substr(Date,1,7)` |

(Round 4a used `insight_new_apps` for a 新出现 chip; the chip is gone, nothing on this page needs it now.)

### 7.4 Windows per period (all charts)

| period | 几点用 | 常一起用 | 零碎 | 从哪天开始 |
|---|---|---|---|---|
| 日 / 周 / 自定义 ≤ 31 天 | 30/90 days to end | 30 days (sites 60) | 30 days | rows = period top |
| 月 / 年 / 自定义 > 31 天 | the period | the period | the period | rows = period top |

### 7.5 One background rule for the list and the charts

`background = (name or description contains one of: 安装 setup install update updater 卸载 .tmp uninst unins installer
redist Host Broker Surrogate Service 服务 rundll32 regsvr32 dllhost WerFault 问题报告 crashpad WebView AppEx helper msiexec)
AND total < 50 h` (steamwebhelper / WeChatAppEx always background). 559 of 1160 on the snapshot. Ship it in tai-core
(`filter.rs`) so the list, the swarm, the arcs and the ridgeline all agree; a later version may store a per-app flag the
user can flip from the context menu (`当作后台程序 / 不是后台程序`).

### 7.6 Duplicates

The two Codex builds (ids 884 → 1040) are separate `AppModels` rows. The mock merges them; the product should **not**
silently merge — it shows both unless the user has linked them (existing `add_to_link`). Left open (§11).

---

## 8. What to remove from the current Apps page

From `pages/Apps.vue` and `components/apps/**`:

- KPI strip: `ShKpi.vue` (4 number tiles + Δ badges) — banned (13 §8).
- Stacked area of the top 5 apps (`AreaChart` usage) and the category **donut** (`DonutChart`, `DonutDatum`).
- Right **Inspector** (`AppInspector.vue`: 详情 / 活跃 / 变化 tabs, 13-week calendar, 24-hour line, horizontal bars) —
  the detail lives in `/app/:id`.
- `AppGrid.vue` (round-2 matrix), `ColumnBars.vue`, `DeltaBadge.vue` (replaced by the plain-word 比上期 cell), `ShCard.vue`
  (use the shared card shell).
- The already-deleted round-1/2 files in the working tree (`appdetail/AppHeader|AppKpis|WeekdayBars`,
  `apps/AppKpis|AppTable|FloatPopover|HourApps|InsightLine`, `categories/*Card|Insights|Overview`, `charts/ClockRing|
  CoverageGauge|DayRhythm|DivergingBars|Donut|FlowSankey|HourProfile|Punchcard`) stay deleted.

Keep: `rows.ts` (rewrite: `buildRows`, `matchQuery`, `sortRows` for the catalogue), `appColors.ts`, `useWindowWidth.ts`,
`lib/actions.ts appMenu`, `PeriodNav`, `SearchInput`, `Tabs`, `Select`, `Icon`.

---

## 9. Component map

```
pages/Apps.vue                      grid + period state + URL/localStorage state; owns tab (apps|sites)
├─ components/apps/RidgeCard.vue    一天里几点用      props: kind, period, window(30|90)
├─ components/apps/CoUseCard.vue    常一起用的        arcs or pair-list fallback
├─ components/apps/SwarmCard.vue    零碎程序有多少    fold state; emits band → list filter
├─ components/apps/LifelineCard.vue 从哪天开始用的
├─ components/apps/TabbedCard.vue   < 1200: wraps two of the above with a title tab strip
└─ components/apps/CatalogList.vue  the list card (grid area t, LEFT column)
   ├─ CatalogToolbar.vue            row 1: tabs · search · 分类 ▾ · 排序 ▾ · ⋯   (Select / DropdownMenu)
   ├─ ScopeTabs.vue                 row 2: 全部 · 这天用过 N · 很久没用 N
   ├─ MoreMenu.vue                  ⋯: 显示哪些列 › (column checklist) · 显示后台程序 · 显示已忽略的
   ├─ CatalogRow.vue                one 30 px row; cells: CatCell (inline dropdown), CmpCell, Spark30, HourStrip
   └─ BatchBar.vue                  footer when selection ≠ ∅
lib/catalog.ts                      api wrappers app_catalog / site_catalog / catalog_sparks; scope + cat + sort + URL codec
```

Round 4a's `FilterChips.vue`, `CatalogSummary.vue` and the separate `ColumnChooser` button are not built (§2.9).
Kept from L1: 近 30 天 bars and category dots at 1440; the column-drop rule for narrow widths; one shared total.

---

## 10. Round-4 critic findings → fix

| finding | fix in the final |
|---|---|
| L2 ridgeline dashed "today" curve crossed rows, peak labels collided | dashed curve removed; right gutter `平均/天 · 这天` columns |
| numbers disagree (581 / 384 / 62 / 580) | one background rule (§7.5), one total 601; charts state their window |
| 1440 list lacked 近 30 天 and category colour, `是 3 倍` | added 64 px bar sparkline + category dots; wording `3 倍` |
| state filter hidden in a dropdown | one-click state chips row with counts (superseded in 4b by the 3-item quick scope, §2.2) |
| sites swarm unreadable (105 letter icons) | auto-fold > 70; sites < 1 min not drawn |
| arc labels on arcs (35h/34h) | top 3 only, halo, collision skip; weak-data → pair list |
| lifelines: no separator, cramped `停了 N 天` | hairline separator; short gaps get a small de-collided label above or none |
| 1080 unverified | `final_1080.png`: two tabbed cards + 16 list rows, nothing truncated mid-word |
| click-to-detail affordance weak | hover underline + pointer + chevron + footer hint `点一行看详情 · 右键更多` |
| faded swarm icons too faint in dark | 0.5 opacity in dark |

### 10.1 Round 4b (owner: 列表在左侧 · 筛选太复杂) critic findings → fix

| finding | fix |
|---|---|
| list on the right | grid mirrored: list left, charts right (all widths) |
| 4 rows of chrome + summary | toolbar + quick scope only (§2.2), removals in §2.9 |
| 601 said three times (tab, 全部, footer) | only in the tab; scope says `全部`; footer `另有 559 个后台程序没显示`; batch bar `符合 168 个` |
| 1920 summary line on the scope row | removed, the space stays empty |
| 1920 search pushed far right, gap after the tabs | search follows the tabs; free space sits before 分类 |
| search shrank when 分类 was set; `分类： 未分类` extra space | fixed search width; chip grows left; `分类：未分类 ×` |
| 1080 `最近使用 ▾` looked like a filter | 12 px sort icon before it |
| month view said `这个月用过` for a past month | period-aware labels (`11 月用过`, `12/7 那周用过`, `这天用过`) |
| fixed column checkbox looked clickable | 40 % opacity, not clickable |
| 排序 / 分类 menus never shown | `final_sort.png`, `final_cat.png` (shot modes `sort`, `cat`) |
| selection: header box empty, unchecked rows hid their box, batch bar ✓ | header `−`, all rows show boxes in selection mode, batch bar `−` |
| hover underline invisible, cursor off the name | foreground 60 % underline; cursor on the name |
| 一共 / 近 30 天 and 用过几天 / 常用时段 touching | 14 px left padding on 近 30 天 and 常用时段 |
| truncated process names (`ex…`, `winclea…`) | process name hidden when < 56 px |
| `—` vs blank in 12/14 / 比前一天 | both show a subtle `—` |
| `上周没用` orange on one row, grey on others | every `…没用` is grey; orange only for 多 / 倍 / 新来的 |
| 1080 kept only 12/14 + 近 30 天 | name min 150 → 120 px, drop order 比上期 → 一共 → 分类; 一共 is back at 1080 |
| 1080 breadcrumb cut by the nav capsule | breadcrumb hidden < 1200 |
| ridgeline peak labels under the next ridge | labels drawn last, with halo |
| sites arcs left the top of the card empty | arcs scaled to the card height |

---

## 11. Known gaps / 待主人决定

- 1080: ~17 list rows visible; 比前一天 is dropped by width (re-enable via ⋯ → 显示哪些列 only helps on wider windows);
  the second chart of each tabbed card is one click away.
- 网站 tab scope reads `全部 · 这天用过 7 · 很久没用 7294` — 很久没用 is almost everything for sites (one-off page hosts).
  The owner may prefer a different split for sites (e.g. `常去的`) — undecided.
- 显示已忽略的 is specified but not mocked in its on state (`IgnoreProcessList` is empty on the snapshot).
- Sites lifeline rows at 12-14 are mostly 2-week-old sites (Caporia 11/18 起) — correct but less interesting than apps.
- The 网站 tab total (7790) is large because every page title host counts; a "合并同一域名" option may be wanted.
- Should the two Codex builds (and similar duplicates) be merged automatically? Mock merges; spec says no (§7.6).

## 12. 实现备注（实现与上文有意不同的地方）

- **零碎区自动收起**（§5）：门槛从“> 70 个”改成“> 70 个 **或** 图标排起来超过零碎区宽度的 3 行（个数 × 15.5 px > 区宽 × 3）”。
  网站标签页 12-14 正好 70 个，按原门槛不收起，三行挤在一起看不清；现在会自动收起。用户点过“收起/展开”后仍以用户选择为准。
- **一天里几点用 · 网站**（§7.3）：没有新增 `insight_web_hour_profile`，应用和网站都用一次批量的
  `insight_hour_profiles(kind, ids, start, end)`。`Db::web_hour_profile` 留在 tai-core（有测试），不再注册成命令。
- **后台程序 / 本机地址规则**（§7.5）：`app_usage` / `site_usage` 的每一行现在带 `background` / `local` 标记，由 tai-core
  `filter.rs` 计算；前端不再复制这套规则。
- **顶栏日期**（§1）：`PeriodNav size="sm"` 用短写法：当年的日期不写年份（`12月14日 周一`），周显示 `本周 · 12/14–12/20`，
  过去的周显示 `12/7–12/13`（上周也写日期）。其它页面顶栏的 PeriodNav 也跟着变短。
- **单屏页面不预留滚动条位置**：路由 `meta.fit`（概览、应用）让外壳 `.content` 不再 `scrollbar-gutter: stable`，左右边距对称（12 px）。
- **一天里几点用 · “今天”列**：今天用了不到 1 分钟写 `<1m`，只有完全没用才写 `没用`，和列表一致。
- **从哪天开始用的 · 停顿标签**：每行最多标 2 个最长的停顿；`停了 N 天` 只在空隙里放得下（文字宽 + 12 px）时写在线中间，
  否则在线上方写小号 `停 N 天`；同一行的标签以及 `… 后没再用` 互不重叠，放不下就不写。
- **列表**：换 应用/网站 标签会清掉 分类 筛选（两边分类编号不同）；URL 里不存在的分类 id 会被忽略。切换时段时旧数据淡化到 45 %、
  范围计数先隐藏，120 ms 防抖后再查询；另一个标签的数量只查一次（不随时段重查）。从详情页返回时恢复列表滚动位置。
  右键菜单打开期间，被右键的那一行保持悬停样式。

## 13. 第 5 轮：明细 tab、今日默认、按小时分组

主人（2026-12-19）："tab上面应用和网站就融合到一起吧，想个新名字作为tab名 … 左侧这个列表默认应显示这天用过 … 今天用过改为今日 …
无论是应用还是网站，这里都显示应该按照如图2这种风格显示，也就是有分割线和时间 … 网站最好就直接显示出标题"。

### 13.1 导航
- 顶栏胶囊：`概览 · 明细 · 分类 · 设置`。明细（图标 `list`）指向 `/apps`，在 `/apps`、`/web`、`/app/:id`、`/site/:id` 都高亮。
- 旧的 网站 页（pages/Web.vue 及只被它用到的 components/web/* 组件）删除；`/web?…` 重定向到 `/apps?…&tab=sites`，
  时段参数 `p d s e` 原样保留。概览、分类、分类成员、网站详情里原来指向 `/web` 的链接都改为 `/apps?tab=sites`。
- 顶栏标题：`明细 · <时段>`。

### 13.2 快速范围行
- 顺序：`[今日 N] · 全部 · 很久没用 N`，**默认 = 第一个**（URL 里默认值不写 `scope`；旧链接 `?scope=all` 仍然有效）。
- 第一个的文字：今天 → `今日`，其他日 → 日期 `12/14`；周 `本周` / `12/7 那周`；月 `本月` / `11 月`；年 `今年` / `2025 年`；
  自定义 `这段时间`。后面跟数量。（第 6 轮：单日不再叫"这天用过"，和周 / 月的叫法统一成时段名。）

### 13.3 按小时分组（默认视图）
- 条件：范围 = 第一个（默认）且 排序 = 最近使用（新→旧）。这时隐藏表头，顶部一条细的上下文行：在最顶上写时段名（`12/14`、
  `今天`、`本周`）和合计，滚动后写视口顶端所在的日期 / 小时。合计只数显示出来的行，格式两边一样：`20 个应用 · 11h 16m`、
  `17 个网页 · 25m`（每个钟点封顶 60 分钟）。
- 每个钟点一条分割线：`15:00 – 16:00 ──────── 3 个应用 · 52m`（网站 `4 个网页 · 37s`）；多天时段每天前再加日期行
  `12月14日 周一 …… N 个应用 · 时长`。最新的小时在最上。
- 应用行（28 px）：图标 · 名称 · 灰色进程名 · 分类（点开改分类）· 这一小时的时长。同一个应用在多个小时都用过就出现多次
  （"几点用了什么"）。点行 → `/app/:id`（带时段）；右键 = 原应用菜单；勾选按应用 id。
- 网站行：**网页标题**（没有标题用路径）· 灰色域名/别名 · 时长。点行 → `/site/:siteId`；右键：打开网页 · 复制网址 ·
  复制标题 · ─ · 查看网站 · 改分类 › · 忽略这个网站。勾选按网站 id。
- 搜索、分类筛选、⋯ 里的后台程序 / 本机地址开关都作用在这些行上。虚拟滚动；网站按 400 条一页往下加载（有搜索/分类时 2000）。

### 13.4 其他视图
- 范围 = 全部 / 很久没用，或排序不是最近使用：仍是原表格。排序 = 最近使用时，按最后使用时间插入同样样式的分割线：
  `今天 · 昨天 · 前天 · 本周早些时候 · 上周 · 12 月 · 11 月 … · 2025 年`，每段带数量。
- 网站行的主文字 = 别名，否则该网站**最常看的网页标题**（去掉开头的 `(3)` 未读数），域名作灰色副文字。

### 13.5 接口
- `SiteCatalogRow.topTitle: string`（tai-core `catalog.rs`）：全部时间里秒数最多的前 3 个网页中第一个有标题的。
  同一次 `(SiteId, LogTime, Duration, UrlId)` 覆盖索引扫描算出，真实库 8172 个网站约 300 ms（原约 180 ms）；列表按时段缓存。
- `api.appHourCells(start, end) → AppHourCell[]`（命令 `app_hour_cells`）：`{hour: "yyyy-MM-dd HH:00", id, seconds}`，
  HoursLogModels 合并后每小时封顶 3600、≥ 1 s，新小时在前、同小时内秒数多的在前。真实库：一天 < 1 ms，一月约 8 ms，一年约 80 ms。
  应用信息、分类、后台标记取自已加载的 `appCatalog`。
- 网站的网页行沿用 `insights.webHistory(start, end, limit, offset)`（命令 `insight_web_history`）：一月 5032 条，单页约 12 ms。
- 前端：`components/apps/feed.ts`（分组 / 分割线 / 条目高度）、`components/apps/FeedRow.vue`（分组行）、
  `lib/catalog.ts`（`DEFAULT_SCOPE`、`scopeLabel`、`lastUsedBucket`、`shortTitle`）。

### 13.6 第 6 轮修正（视觉 / 功能复审，2026-12-19）
- **今日不留白**：单日，以及进行中的周 / 月，列表在时段之后继续往前接 6 天（像浏览器历史），前几天用淡色日标题
  `12月18日 周五 ─ 14 个应用 · 6h 17m`（上方一条虚线）。今天一条都没有时，第一行写 `今天还没有记录 · 下面是 12/18`。
  上下文行的合计只算时段本身。
- **网页行合并**：同一小时里 "网站 + 标题" 相同的合成一行，时长相加，悬停列出各个网址（最多 6 个）。标题就是域名 / 路径时不再
  重复灰色域名。小时 / 天标题的时长按小时封顶 3600 秒。
- **返回不丢位置**：离开时在 sessionStorage `apps.scroll:<fullPath>` 记 `{y, pages, opened}`；回来时网页一次载入离开时的
  条数，等数据到齐再设 scrollTop，并给点过的那一行加上描边（`openedKey`），切换范围 / 搜索 / 分类时清掉。
- **链接带页签**：概览、分类、分类成员里指向应用的链接显式带 `tab=apps`（没有 `tab` 时才回落到 localStorage 里上次的页签）。
- **详情页的 "明细" 面包屑**：只有上一页是 `/apps…` 时才后退，否则推到 `/apps?…&tab=apps|sites`（从别的网站 / 概览进来不会退回去）。
- 字母头像颜色：`lib/iconColor` 新增 `letterHue / letterColor`，`itemColor(file, cat, rank, name)` 在没有图标或图标坏了时返回
  与 AppIcon 字母头像相同的 `oklch(0.6 0.14 h)`；右侧四张图、详情页的同用 / 在浏览器里看了什么都传名字。
- 详情页见 `15-detail-pages.md`。
