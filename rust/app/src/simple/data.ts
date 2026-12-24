// What the pages of 极简 read, in the shapes that the charts and lists of 1.x take.
import { onScopeDispose, watch } from "vue";
import { t } from "../i18n";
import { api, dataGen, sortedGen, type App, type AppUsage, type CatalogKind, type CategoryBucket, type SiteUsage, type WebSite } from "../lib/api";
import { displayName, siteName } from "../lib/actions";
import { fail, state } from "../lib/store";
import { ymd, type Range } from "../lib/time";

export type Kind = CatalogKind;
export interface Row {
  id: number;
  name: string;
  /** The path of an app, the domain of a website: the tooltip, and searched as well. */
  tip: string;
  icon: string;
  value: number;
  app?: App;
  site?: WebSite;
}
export interface Series {
  name: string;
  icon?: string;
  /** Empty: the theme colour, without a square in the popup. */
  color: string;
  values: number[];
}
export interface Badge { name: string; color: string }

export const appRow = (app: App, value = 0): Row => ({ id: app.id, name: displayName(app), tip: app.file, icon: app.iconFile, value, app });
export const siteRow = (site: WebSite, value = 0): Row => ({ id: site.id, name: siteName(site), tip: site.domain, icon: site.iconFile, value, site });
export const rowsOf = (l: (AppUsage | SiteUsage)[]): Row[] => l.map((u) => ("app" in u ? appRow(u.app, u.seconds) : siteRow(u.site, u.seconds)));
/** The same row after its app or website was changed. */
export const again = (r: Row): Row => (r.app ? appRow(r.app, r.value) : siteRow(r.site!, r.value));

export const catsOf = (kind: Kind) => (kind === "app" ? state.categories : state.webCategories);
export const inIgnoreList = (r: Row) =>
  r.app ? !!state.config?.Behavior.IgnoreProcessList.includes(r.app.name) : !!state.config?.Behavior.IgnoreURLList.includes(r.site!.domain);
export function badgesOf(r: Row): Badge[] {
  const id = (r.app ?? r.site)!.categoryId;
  const c = catsOf(r.app ? "app" : "site").find((c) => c.id === id);
  const l: Badge[] = c ? [{ name: c.name, color: c.color }] : [];
  if (inIgnoreList(r)) l.push({ name: t("common.ignore"), color: "#f51837" });
  return l;
}

export const LOGO = "/logo.png";
/** Uncategorised time in the column charts: 1.x draws it nearly white. */
const NO_CATEGORY = "rgb(247 246 242 / 0.898)";
/** The columns of the categories. 1.x has the apps by descending, the websites by ascending id, and only what was used. */
export function catSeries(kind: Kind, l: CategoryBucket[]): Series[] {
  const cats = catsOf(kind);
  const by = new Map<number, number[]>();
  l.forEach((b, i) =>
    b.values.forEach(([id, secs]) => {
      if (secs <= 0) return;
      const known = cats.some((c) => c.id === id) ? id : 0;
      if (!by.has(known)) by.set(known, l.map(() => 0));
      by.get(known)![i] += secs;
    }),
  );
  return [...by]
    .sort((a, b) => (kind === "app" ? b[0] - a[0] : a[0] - b[0]))
    .map(([id, values]) => {
      const c = cats.find((c) => c.id === id);
      return c ? { name: c.name, icon: c.iconFile, color: c.color, values } : { name: t("cat.uncategorized"), icon: LOGO, color: NO_CATEGORY, values };
    });
}
/** Days → months of a year. */
export function byMonth(l: CategoryBucket[]): CategoryBucket[] {
  return Array.from({ length: 12 }, (_, m) => {
    const sum = new Map<number, number>();
    for (const b of l) if (Number(b.time.slice(5, 7)) === m + 1) for (const [id, s] of b.values) sum.set(id, (sum.get(id) ?? 0) + s);
    return { time: String(m + 1), values: [...sum] };
  });
}

export const usage = async (kind: Kind, r: Range, take?: number, skip?: number, ignored = false) => {
  const [a, b] = [ymd(r.start), ymd(r.end)];
  return rowsOf(await (kind === "app" ? api.appUsage(a, b, take, skip, ignored) : api.siteUsage(a, b, take, skip)));
};
export const usageInHour = async (kind: Kind, hour: string) => rowsOf(await (kind === "app" ? api.appUsageInHour(hour) : api.siteUsageInHour(hour)));

/** Runs `read` and keeps only the newest answer. */
export function latest() {
  let n = 0;
  onScopeDispose(() => (n = -1));
  return async <T>(read: () => Promise<T>, use: (v: T) => void) => {
    const my = ++n;
    try {
      const v = await read();
      if (my === n) use(v);
    } catch (e) {
      if (my === n) fail(e);
    }
  };
}

let busy = 0;
/** A change made by a page itself: it shows the result on its own, as in 1.x, and is not read again. */
export async function own<T>(change: () => Promise<T>): Promise<T> {
  busy++;
  try {
    return await change();
  } finally {
    busy--;
  }
}
/** The pages of 1.x do not refresh by themselves. What the dialogs of 2.x change (merging, importing, clearing) has to show;
 *  what is sorted by itself while recording does not. */
export function onOutside(reload: () => void) {
  watch(() => dataGen.value - sortedGen.value, () => busy || reload());
}

/** In a random order, like the cards of 更多 in 1.x. */
export function shuffled<T>(l: T[]): T[] {
  const r = [...l];
  for (let i = r.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [r[i], r[j]] = [r[j], r[i]];
  }
  return r;
}
