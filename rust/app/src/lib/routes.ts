// The addresses are the same in both modes (lib/mode.ts), so links and menus need not know which one is on; what they open
// is put in here when the mode changes. /stats and /data exist in 极简 only, /apps in 完整 only: each leads to the other.
import { watch } from "vue";
import type { RouteRecordRaw, Router } from "vue-router";
import { simple } from "./mode";

const fit = { fit: true };
const keep = (path: string) => (to: { query: Record<string, unknown> }) => ({ path, query: to.query as Record<string, string> });

const FULL: RouteRecordRaw[] = [
  { name: "home", path: "/", component: () => import("../pages/Overview.vue"), meta: fit },
  { name: "stats", path: "/stats", redirect: keep("/apps") },
  { name: "data", path: "/data", redirect: keep("/apps") },
  { name: "apps", path: "/apps", component: () => import("../pages/Apps.vue"), meta: fit },
  { name: "categories", path: "/categories", component: () => import("../pages/Categories.vue"), meta: fit },
  { name: "members", path: "/categories/:kind/:id", component: () => import("../pages/CategoryMembers.vue"), meta: fit },
  { name: "app", path: "/app/:id", component: () => import("../pages/AppDetail.vue") },
  { name: "site", path: "/site/:id", component: () => import("../pages/SiteDetail.vue") },
  { name: "settings", path: "/settings", component: () => import("../pages/Settings.vue") },
];
// `one`: src/simple/Shell.vue draws them; `fill`: the page has the height of the window and scrolls inside
const one = { one: true };
const fill = { one: true, fill: true };
const SIMPLE: RouteRecordRaw[] = [
  { name: "home", path: "/", component: () => import("../simple/pages/Home.vue"), meta: one },
  { name: "stats", path: "/stats", component: () => import("../simple/pages/Stats.vue"), meta: one },
  { name: "data", path: "/data", component: () => import("../simple/pages/Data.vue"), meta: fill },
  { name: "apps", path: "/apps", redirect: keep("/data") },
  { name: "categories", path: "/categories", component: () => import("../simple/pages/Categories.vue"), meta: fill },
  { name: "members", path: "/categories/:kind/:id", component: () => import("../simple/pages/Members.vue"), meta: fill },
  { name: "app", path: "/app/:id", component: () => import("../simple/pages/AppPage.vue"), meta: one },
  { name: "site", path: "/site/:id", component: () => import("../simple/pages/SitePage.vue"), meta: one },
  { name: "settings", path: "/settings", component: () => import("../simple/pages/Settings.vue"), meta: one },
];

/** General.StartPage (0–3, the four pages of 1.x) → address. */
export function startPath(page: number): string {
  const list = simple.value ? ["/", "/stats", "/data", "/categories"] : ["/", "/apps?tab=apps", "/apps?tab=sites", "/categories"];
  return list[page] ?? "/";
}

/** Before the first navigation, and again whenever the mode changes: the page on show then becomes the one of the new mode. */
export function followMode(router: Router) {
  const put = () => (simple.value ? SIMPLE : FULL).forEach((r) => router.addRoute(r));
  put();
  watch(simple, () => {
    put();
    const { name, path, query, hash } = router.currentRoute.value;
    if (FULL.some((r) => r.name === name)) void router.replace({ path, query, hash, force: true });
  });
}
