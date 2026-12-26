// The context menus of the lists and what they do, as in 1.x (Servicers/AppContextMenuServicer, WebSiteContextMenuServicer).
import type { Ref } from "vue";
import { t } from "../i18n";
import { api } from "../lib/api";
import { createCategory } from "../lib/newCategory";
import { fail, state } from "../lib/store";
import { again, catsOf, own, type Kind, type Row } from "./data";
import { askText, done, openMenu, say, wrong, type Item } from "./msg";

export type Lists = Ref<Row[] | null>[];
/** Shows what was changed in every list of the page. */
const put = (r: Row, lists: Lists) => {
  const n = again(r);
  for (const l of lists) if (l.value?.some((x) => x.id === r.id)) l.value = l.value.map((x) => (x.id === r.id ? { ...n, value: x.value } : x));
};
const what = (r: Row) => (r.app ? r.app.description || r.app.name : r.site!.domain);
const readConfig = async () => (state.config = await api.config());
const guard = (f: () => Promise<unknown>) => () => void f().catch(fail);

/** The dialog for the alias; true when it was changed. */
export async function editAlias(r: Row): Promise<boolean> {
  const it = (r.app ?? r.site)!;
  const v = await askText(t("simple.alias.title"), t("simple.alias.hint"), it.alias, (s) => {
    if (s.length <= 15) return true;
    wrong(t("simple.alias.long"));
    return false;
  });
  if (v === null) return false;
  await (r.app ? api.setAppAlias(it.id, v) : api.setSiteAlias(it.id, v));
  it.alias = v;
  done(t("simple.alias.saved"));
  return true;
}

/** The categories, then a new one for the app or website (`icon`: its icon file). */
export const categoryItems = (kind: Kind, current: number, icon: string, pick: (id: number) => void): Item[] => [
  ...catsOf(kind).map((c) => ({ label: c.name, on: c.id === current, run: () => pick(c.id) })),
  {
    label: t("menu.newCategory"),
    run: guard(async () => {
      const id = await createCategory(kind === "app" ? "app" : "web", icon);
      if (id !== null) pick(id);
    }),
  },
];

export async function launch(file: string) {
  if (!file || !(await api.fileExists(file))) return wrong(t("simple.app.noFile"));
  await api.openPath(file);
  say(t("simple.did"));
}
export async function openFolder(file: string) {
  if (!file || !(await api.fileExists(file))) return wrong(t("simple.app.noFile"));
  await api.revealInFolder(file);
}
/** On the list for ignored apps or websites, or off it. */
export async function setIgnored(r: Row, on: boolean) {
  if (r.app) await api.setListEntry("ignoreProcess", r.app.name, on);
  else await api.setListEntry("ignoreUrl", r.site!.domain, on);
  await readConfig();
}
export async function setWhite(name: string, on: boolean) {
  await api.setListEntry("whiteList", name, on);
  await readConfig();
}

export function rowMenu(e: MouseEvent, r: Row, ...lists: Lists) {
  const b = state.config!.Behavior;
  const setCategory = {
    label: t("simple.menu.category"),
    sub: categoryItems(r.app ? "app" : "site", (r.app ?? r.site)!.categoryId, (r.app ?? r.site)!.iconFile, (id) =>
      guard(async () => {
        const it = (r.app ?? r.site)!;
        await own(() => (r.app ? api.setAppCategory([it.id], id) : api.setSiteCategory([it.id], id)));
        it.categoryId = id;
        put(r, lists);
        if (r.app) done(t("simple.did"));
      })(),
    ),
  };
  const alias = { label: t("simple.menu.alias"), run: guard(async () => (await editAlias(r)) && put(r, lists)) };
  if (r.app) {
    const a = r.app;
    const [ignored, white, links] = [b.IgnoreProcessList.includes(a.name), b.ProcessWhiteList.includes(a.name), state.config!.Links];
    openMenu(e, [
      { label: t("menu.launch"), run: guard(() => launch(a.file)) },
      "-",
      setCategory,
      {
        label: t("simple.menu.link"),
        off: !links.length,
        sub: links.map((l) => ({
          label: l.Name,
          run: guard(async () => {
            await api.addToLink(l.Name, a.name);
            await readConfig();
            done(t("simple.linkDone"));
          }),
        })),
      },
      alias,
      "-",
      { label: t("menu.appFolder"), run: guard(() => openFolder(a.file)) },
      {
        label: t(ignored ? "simple.menu.unignoreApp" : "menu.ignoreApp"),
        run: guard(async () => {
          await setIgnored(r, !ignored);
          done(t(ignored ? "simple.app.unignored" : "simple.app.ignored", { name: what(r) }));
        }),
      },
      {
        label: t(white ? "simple.menu.whiteRemove" : "simple.menu.whiteAdd"),
        run: guard(async () => {
          await setWhite(a.name, !white);
          done(t(white ? "simple.white.removed" : "simple.white.added", { name: what(r) }));
        }),
      },
    ]);
    return;
  }
  const s = r.site!;
  const ignored = b.IgnoreURLList.includes(s.domain);
  openMenu(e, [
    { label: s.title || s.domain, off: true },
    { label: t("simple.menu.openSite"), run: guard(async () => (await api.openUrl(s.domain), say(t("simple.did")))) },
    "-",
    setCategory,
    alias,
    "-",
    {
      label: t(ignored ? "simple.menu.unignoreSite" : "simple.menu.ignoreSite"),
      run: guard(async () => {
        await setIgnored(r, !ignored);
        done(t(ignored ? "simple.site.unignored" : "simple.site.ignored", { name: what(r) }));
      }),
    },
  ]);
}
