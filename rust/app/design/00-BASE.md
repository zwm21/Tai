# Tai redesign — fixed decisions (read first; every other design doc and implementer obeys this)

## Owner's brief (translated)
"The current UI is ugly. Redesign the whole product UI/UX, interactions and layout. Modern, shadcn-like,
HIGH INFORMATION DENSITY. Fresher palette. Refined/exquisite — elements must be SMALL. Use a TOP capsule
(pill) switcher menu, not a sidebar, freeing horizontal width so content is richer. Use the data we collect
(apps + browser-extension web data) as much as possible and surface INSIGHTS. Different chart types, not
monotonous; charts personalised to this product, with signature designs."
UI language: Simplified Chinese.

## Visual direction (hues fixed; design-system doc sets exact tokens)
- shadcn/ui feel: zinc neutrals, 1px hairline borders, near-flat cards (border + very soft shadow), radius 6px
  controls / 8px cards, dense spacing (card padding 12–14px, grid gap 10–12px).
- Base font 12.5px; labels 11–11.5px; control height 26px (small 22px); icons 14px; KPI numerals 20–22px tabular.
- Fonts: "Segoe UI Variable Text","Segoe UI","Microsoft YaHei UI",system-ui. Mono: "Cascadia Mono",Consolas.
- Primary (fresh): teal-green. Light `#0d9488`-ish, dark `#2dd4bf`-ish. Secondary highlight: coral `#ff6b57`
  (used sparingly: alerts, late-night, fallers). User ThemeColor (config.General.ThemeColor) overrides primary
  when it is not the legacy defaults `#2b20d9`/`#5b4bff` (treat those as "unset").
- Categorical chart palette (8, in order): teal, violet, amber, sky, rose, lime, orange, slate.
  Category colors stored in the DB win over palette for categories.
- Theme: config.General.Theme 0 light, 1 dark, 2 system. Implement via `html.dark` class.

## Shell / IA (fixed)
- Frameless window. ONE top bar, height 44px: [logo mark + "Tai"] … [centered capsule nav] … [tracking status
  pill (state dot + current process)] [settings gear icon button] [window controls min/max/close].
  Entire bar is `data-tauri-drag-region` except interactive elements. Close = hide to tray (existing).
- Capsule nav items: 概览 `#/`, 应用 `#/apps`, 网站 `#/web`, 分类 `#/categories`. Settings via gear → `#/settings`.
  Active pill slides between items (animated indicator).
- Detail routes: `#/app/:id`, `#/site/:id`, `#/categories/:kind/:id` (kind = app|web).
- No sidebar. Content: full width, max-width 1440px, horizontal padding 20px, 12-column CSS grid.
- Page sub-header row (36px): page title (15px semibold) + contextual controls (period nav, segmented, search).

## Data available (do not invent other data)
- Apps: hourly seconds per app (HoursLogModels), daily seconds per app (DailyLogModels), app meta
  (name, alias, description, exe path, category, icon, total time), categories (name, color, emoji icon,
  directory match).
- Web (browser extension): per page-visit rows (url, title, start time, duration, site), sites (domain, title,
  alias, category, favicon, total), web categories.
- Live tracker status: state idle|tracking|away|locked + current process.
- Existing API: app/src/lib/api.ts. NEW insight API contract (fixed): app/src/lib/insights.ts — read it.

## Files & ownership (implementers must not edit outside their set)
- foundation: app/src/style.css, App.vue, main.ts, components/ui/**, components/TopBar.vue, components/PeriodNav.vue,
  components/Overlay.vue, components/AppIcon.vue, components/Icon.vue, lib/ui.ts (styling only, keep API),
  lib/store.ts (theme only, keep API). Deletes pages/Stats.vue, pages/Data.vue, components/Sidebar.vue,
  components/TitleBar.vue, components/Kpi.vue, components/UsageList.vue, components/MonthHeat.vue once nothing imports them
  (page agents replace their imports).
- charts: components/Chart.vue, lib/charts.ts, components/charts/** (signature chart components).
- backend-app: crates/tai-core/src/insights.rs, app/src-tauri/src/insight_app.rs, the `// @insight-app` block in
  app/src-tauri/src/lib.rs generate_handler!.
- backend-web: crates/tai-core/src/web_insights.rs, app/src-tauri/src/insight_web.rs, the `// @insight-web` block.
- seed: crates/tai-core/examples/seed.rs.
- page-overview: pages/Overview.vue, components/overview/**.
- page-apps: pages/Apps.vue, components/apps/**.
- page-appdetail: pages/AppDetail.vue, components/appdetail/**.
- page-web: pages/Web.vue, components/web/**.
- page-sitedetail: pages/SiteDetail.vue, components/sitedetail/**.
- page-categories: pages/Categories.vue, pages/CategoryMembers.vue, components/CategoryEditor.vue, components/categories/**.
- page-settings: pages/Settings.vue, components/StringList.vue, components/settings/**.
- Shared logic files lib/api.ts, lib/time.ts, lib/actions.ts, lib/insights.ts: READ-ONLY for everyone.

## Design docs (written in parallel, each self-contained but consistent with this file)
- design/01-system.md — tokens (light+dark CSS vars), typography, spacing, and EXACT component APIs for
  components/ui/* (props/slots/emits) so page agents can code against them before they exist.
- design/02-charts.md — chart theme + signature chart catalogue with EXACT component APIs for components/charts/*.
- design/03-insights.md — auto insight cards: rules, data source (insights.ts/api.ts calls), Chinese copy templates,
  and the pure TS function signatures in components/overview/insightRules.ts (owned by page-overview).
- design/04-pages.md — per-page wireframes (12-col), which components/charts/insights go where, interactions.

## Machine constraints (IMPORTANT)
- Commit memory on this PC is nearly exhausted. Rust: build with `cargo ... -j 1`; if rustc crashes
  (os error 1455, 0xc0000409, "only metadata stub found", "invalid metadata files"), wait 30–60s and retry,
  up to 5 times; if a dependency artifact is corrupt run `cargo clean -p <that crate>` then retry.
- Frontend checks: `cd app && npx vue-tsc --noEmit` then `npx vite build`. Run them sparingly (memory).
- Git Bash shell: pass `#/route` args to node with `MSYS_NO_PATHCONV=1`. Never `rm -rf` with globs/variables.
- Do NOT commit. Work only under D:\abc\C++\Tai\rust.

## Component names (fixed; 01-system / 02-charts define their exact APIs)
- components/ui/: Button, IconButton, Card (slots: header-left title/description, header-right action, default, footer),
  Badge, Segmented, Tabs, Select, Input, SearchInput, Switch, Checkbox, Tooltip, Kbd, Stat (KPI w/ delta + sparkline slot),
  DataTable (dense, sortable, row click/contextmenu, cell slots), Meter (thin bar), Avatar (wraps AppIcon), EmptyState,
  Skeleton, Divider, ColorDot, Dialog, Popover. Barrel: components/ui/index.ts. Icons: components/Icon.vue (extend set).
- components/charts/: Chart.vue lives at components/Chart.vue (generic ECharts wrapper). Signature components:
  Sparkline, ClockRing (24h polar activity ring), Punchcard (weekday×hour), YearCalendar (GitHub-style heat),
  StackedTimeline (category stacked bars by hour/day), DayRhythm (first→last active hour range bars per day),
  DivergingBars (risers/fallers vs previous period), FlowSankey (category→app), UsageTreemap (apps or domains),
  Sunburst (category→app), Histogram (visit-duration buckets), HourProfile (radar or polar line of avg hour profile),
  CoverageGauge (browser vs web-recorded), Donut (with center label), MiniBars (tiny inline bars),
  SessionStrip (today's focus blocks on a 24h strip). Barrel: components/charts/index.ts.

## Parallel build protocol
- Heavy commands MUST go through the lock: `bash D:/abc/C++/tai_tools/lock.sh bash -c 'cd D:/abc/C++/Tai/rust/app && npx vue-tsc --noEmit 2>&1 | tail -60'`.
- Ready markers (empty files) in app/.ready/: `foundation`, `charts`, `backend-app`, `backend-web`, `seed`.
  Each owner touches its marker when its work compiles. Page agents write code first, then wait for
  foundation+charts(+backend-*) markers before type-checking: `until [ -f D:/abc/C++/Tai/rust/app/.ready/foundation ] && [ -f D:/abc/C++/Tai/rust/app/.ready/charts ]; do sleep 20; done` (run it as a background Bash and wait for the notification, or poll).
- When type-checking, filter output to your own files: `... | grep -E "src/pages/Apps.vue|src/components/apps/"`. Others' errors are not yours.
