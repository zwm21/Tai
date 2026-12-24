// What the pages of 极简 share: the period and the kind in the address, reading and refreshing, the lists.
import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from "vue";
import { useRoute, useRouter, type Router } from "vue-router";
import { t as tx } from "../i18n";
import { api, dataGen, type AppUsage, type CatalogKind, type SiteUsage } from "../lib/api";
import { appListMenu, siteListMenu } from "../lib/actions";
import { appItem, catalogRange, siteItem, type CatalogItem } from "../lib/catalog";
import { catInfos, catNamed, catOfId, codeSite, codeTitle, itemLink, knownCats, loadCatCatalog, loadCatItems, statsItems } from "../lib/categories";
import { NEW_CATEGORY, createCategory } from "../lib/newCategory";
import { fail, state, toast } from "../lib/store";
import { sameSelQuery, selFromQuery, selKeys, selToQuery, today, type Period, type Sel } from "../lib/time";
import { sum } from "../components/overview/data";

export const PERIODS: Period[] = ["day", "week", "month", "year", "custom"];

/** The period of a page, kept in the address like on the pages of 完整, so that a link or a change of mode keeps it. */
export function useSel(key: "p" | "r", dflt: Period) {
  const route = useRoute();
  const router = useRouter();
  const mine = route.path;
  const read = () => selFromQuery(route.query, key, PERIODS, dflt);
  const init = read();
  const period = ref<Period>(init.period);
  const anchor = ref<Date>(init.anchor);
  const end = ref<Date | null>(init.end);
  const sel = computed<Sel>(() => ({ period: period.value, anchor: anchor.value, end: period.value === "custom" ? end.value : null }));
  const set = (s: Sel) => {
    period.value = s.period;
    anchor.value = s.anchor;
    end.value = s.end;
  };
  watch(sel, (s) => {
    if (route.path !== mine) return;
    const q = selToQuery(s, key, dflt, route.query);
    if (!sameSelQuery(q, route.query, key)) void router.replace({ query: q });
  });
  watch(
    () => selKeys(key).map((k) => route.query[k]).join(),
    () => {
      if (route.path !== mine) return;
      const q = selToQuery(sel.value, key, dflt, route.query);
      if (!sameSelQuery(q, route.query, key)) set(read());
    },
  );
  return { period, anchor, end, sel, set };
}

/** 应用 | 网站, in the address under the name that the page of 完整 uses for it. */
export function useKind(name: "tab" | "kind"): Ref<CatalogKind> {
  const route = useRoute();
  const router = useRouter();
  const mine = route.path;
  const read = (): CatalogKind => (String(route.query[name] ?? "").startsWith("site") ? "site" : "app");
  const kind = ref<CatalogKind>(read());
  watch(
    () => route.query[name],
    () => route.path === mine && (kind.value = read()),
  );
  return computed({
    get: () => kind.value,
    set: (k) => {
      kind.value = k;
      void router.replace({ query: { ...route.query, [name]: name === "tab" ? `${k}s` : k } });
    },
  });
}

/** Read what a page shows: at once when `on` changes, and quietly when records changed: at most once a minute while the
 *  period is still running (and once more after it has ended). */
export function useData<T>(on: () => unknown, read: () => Promise<T>, live: () => boolean = () => false) {
  const data = shallowRef<T | null>(null);
  const busy = ref(false);
  let seq = 0;
  let last = 0;
  let wasLive = false;
  async function load(quiet = false) {
    const my = ++seq;
    last = Date.now();
    const slow = quiet ? undefined : setTimeout(() => my === seq && (busy.value = true), 150);
    try {
      const isLive = live();
      const d = await read();
      if (my !== seq) return;
      data.value = d;
      wasLive = isLive;
    } catch (e) {
      if (my === seq && !quiet) fail(e);
    } finally {
      clearTimeout(slow);
      if (my === seq) busy.value = false;
    }
  }
  void load();
  watch(on, () => void load());
  watch(
    () => state.tick,
    () => (live() || wasLive) && Date.now() - last >= 60_000 && void load(true),
  );
  let gone: ReturnType<typeof setTimeout> | undefined;
  watch(dataGen, () => {
    clearTimeout(gone);
    gone = setTimeout(() => void load(true), 200);
  });
  watch(
    () => JSON.stringify([state.config?.General.HideIgnoredInStats, state.config?.Behavior.IgnoreProcessList, state.config?.Behavior.IgnoreURLList]),
    () => void load(true),
  );
  onScopeDispose(() => {
    clearTimeout(gone);
    seq = -1;
  });
  return { data, busy, reload: () => load(true) };
}

export const isLive = (s: Sel) => catalogRange(s).live;
/** The records of a period, most time first. Ignored apps stay in: only 详细 shows them. */
export async function loadItems(kind: CatalogKind, s: Sel): Promise<CatalogItem[]> {
  return (await loadCatCatalog(kind, catalogRange(s))).filter((i) => i.id > 0).sort((a, b) => b.period - a.period);
}
export const used = (items: CatalogItem[]) => statsItems(items).filter((i) => i.period > 0);
/** Without installers, background programs and local addresses. */
export const shown = (items: CatalogItem[]) => used(items).filter((i) => !i.hidden);

const NONE = { firstDay: "", lastDay: "", lastUsed: "", days: 0, total: 0, period: 0, prev: 0, ignored: false };
/** What was used in one bar of a chart. */
export function usageItems(kind: CatalogKind, rows: (AppUsage | SiteUsage)[]): CatalogItem[] {
  const list = rows.map((u) =>
    "app" in u ? appItem({ ...NONE, app: u.app, period: u.seconds, background: !!u.background }) : siteItem({ ...NONE, site: u.site, period: u.seconds, local: !!u.local, topTitle: "" }),
  );
  return (kind === "site" ? catNamed(list) : list).filter((i) => i.id > 0 && i.period > 0).sort((a, b) => b.period - a.period);
}

/** The members of every category with their time so far, never used ones too. An app category can also hold websites and
 *  windows of apps, which have codes as ids (lib/categories.ts). */
export async function loadMembers(kind: CatalogKind): Promise<CatalogItem[]> {
  const day = catalogRange({ period: "day", anchor: today(), end: null });
  const [{ items }, all] = await Promise.all([
    loadCatItems(kind, day),
    kind === "app"
      ? api.allApps().then((l) => l.map((app) => appItem({ ...NONE, app, background: false })))
      : api.allSites().then((l) => catNamed(l.map((site) => siteItem({ ...NONE, site, local: false, topTitle: "" })))),
  ]);
  const has = new Set(items.map((i) => i.id));
  const known = knownCats(kind);
  return [...items, ...all.filter((i) => !has.has(i.id))]
    .filter((i) => i.id !== 0)
    .map((i) => ({ ...i, categoryId: catOfId(i.categoryId, known) }))
    .sort((a, b) => b.total - a.total);
}
/** Apps, websites and apps with windows among members. */
export function memberCounts(items: CatalogItem[]): [number, number, number] {
  const sites = sum(items.map((i) => Number(codeSite(i.id) !== null)));
  const windows = sum(items.map((i) => Number(codeTitle(i.id) !== null)));
  return [items.length - sites - windows, sites, windows];
}

export async function assign(kind: CatalogKind, ids: number[], cat: number) {
  try {
    const id = cat === NEW_CATEGORY ? await createCategory(kind === "app" ? "app" : "web") : cat;
    if (id === null) return;
    await api.setCategory(kind, ids, id);
    toast(tx("apps.moved", { cat: catInfos(kind).find((c) => c.id === id)?.name ?? tx("cat.uncategorized") }));
  } catch (e) {
    fail(e);
  }
}

/** From a detail page: to where it was opened, or to the list. */
export function goBack(router: Router, kind: CatalogKind, s: Sel) {
  if (window.history.state?.back) router.back();
  else void router.push({ path: "/data", query: { ...selToQuery(s, "p", "day"), tab: `${kind}s` } });
}

/** The page of a row. */
export const openItem = (router: Router, kind: CatalogKind, i: CatalogItem, s: Sel) => void router.push(itemLink(kind, i.id, selToQuery(s, "p", "week")));
/** Its menu; the windows of an app have none. */
export function itemMenu(ev: MouseEvent, i: CatalogItem, open: () => void, after: () => void) {
  const kind = i.site ? "site" : "app";
  const id = i.site?.id ?? i.id;
  const c = {
    open,
    categories: catInfos(kind),
    current: catOfId((i.site ?? i.app)?.categoryId ?? 0, knownCats(kind)),
    setCategory: (cat: number) => assign(kind, [id], cat),
    after,
  };
  if (i.app) appListMenu(ev, i.app, c).catch(fail);
  else if (i.site) siteListMenu(ev, i.site, c).catch(fail);
}
