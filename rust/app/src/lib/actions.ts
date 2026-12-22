// Context-menu actions shared by lists and detail pages.
import type { Router } from "vue-router";
import { api, type App, type WebSite } from "./api";
import { state, toast, fail, saveConfig } from "./store";
import { confirm, copyText, openMenu, prompt, type MenuEntry } from "./ui";
import { NEW_CATEGORY } from "./newCategory";

// blank / whitespace-only alias or description (seen in real data: " ") must not win over the process name
export const displayName = (a: App) => a.alias?.trim() || a.description?.trim() || a.name;
/** IPv4 / bracketed IPv6 / `localhost` / `*.localhost`, with or without a port. Same as tai-core `url::is_address_host`. */
export function isAddressHost(domain: string | null | undefined): boolean {
  const d = (domain ?? "").trim().toLowerCase();
  if (d.startsWith("[")) return true;
  const host = d.replace(/:\d*$/, "");
  return host === "localhost" || host.endsWith(".localhost") || /^(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}$/.test(host);
}
/** Stored site titles that are not names: empty, or any title of an IP / localhost host — older builds derived
 *  "0 127" from 127.0.0.1:5173 (#220). Titles of real sites that start with a digit ("52pojie") are kept. Same rule as
 *  tai-core `site_display`. */
export function junkSiteTitle(t: string | null | undefined, domain: string | null | undefined): boolean {
  return !(t ?? "").trim() || isAddressHost(domain);
}
/** Site display name: alias, else the stored title unless it is junk (see `junkSiteTitle`), else the domain. */
export const siteName = (s: Pick<WebSite, "alias" | "title" | "domain">) =>
  s.alias?.trim() || (junkSiteTitle(s.title, s.domain) ? s.domain : s.title.trim());

export async function editAppAlias(a: App): Promise<boolean> {
  const v = await prompt("设置别名", a.alias, { placeholder: displayName(a), maxLength: 15, message: "留空则恢复默认名称" });
  if (v === null) return false;
  await api.setAppAlias(a.id, v).catch(fail);
  toast("已更新别名");
  return true;
}

export async function editSiteAlias(s: WebSite): Promise<boolean> {
  const v = await prompt("设置别名", s.alias, { placeholder: siteName({ ...s, alias: "" }), maxLength: 15, message: "留空则恢复默认名称" });
  if (v === null) return false;
  await api.setSiteAlias(s.id, v).catch(fail);
  toast("已更新别名");
  return true;
}

export async function toggleIgnoreApp(a: App, on: boolean) {
  await api.setListEntry("ignoreProcess", a.name, on).catch(fail);
  state.config = await api.config();
  toast(on ? `已忽略 ${a.name}` : `已取消忽略 ${a.name}`);
}

export async function toggleWhiteApp(a: App, on: boolean) {
  await api.setListEntry("whiteList", a.name, on).catch(fail);
  state.config = await api.config();
  toast(on ? "已加入白名单" : "已移出白名单");
}

export async function toggleIgnoreSite(s: WebSite, on: boolean) {
  await api.setListEntry("ignoreUrl", s.domain, on).catch(fail);
  state.config = await api.config();
  toast(on ? `已忽略 ${s.domain}` : `已取消忽略 ${s.domain}`);
}

export async function clearAppData(a: App, month?: string): Promise<boolean> {
  const scope = month ? `${month.replace("-", "年")}月的` : "全部";
  const ok = await confirm("清空统计", `确定清空「${displayName(a)}」${scope}统计数据吗？此操作无法撤销。`, { ok: "清空", danger: true });
  if (!ok) return false;
  await api.clearApp(a.id, month).catch(fail);
  toast("已清空");
  return true;
}

export async function clearSiteData(s: WebSite): Promise<boolean> {
  const ok = await confirm("清空统计", `确定清空「${siteName(s)}」的全部统计数据吗？此操作无法撤销。`, { ok: "清空", danger: true });
  if (!ok) return false;
  await api.clearSite(s.id).catch(fail);
  toast("已清空");
  return true;
}

function linkEntries(a: App): MenuEntry[] {
  const links = state.config?.Links ?? [];
  if (!links.length) return [];
  return [
    "-",
    ...links.map((l) => ({
      label: `关联到「${l.Name}」`,
      icon: "link",
      checked: l.ProcessList.includes(a.name),
      run: async () => {
        await api.addToLink(l.Name, a.name).catch(fail);
        state.config = await api.config();
        toast("已更新关联");
      },
    })),
  ];
}

export async function appMenu(ev: MouseEvent, a: App, router: Router, after?: () => void) {
  const ig = await api.appIgnoreState(a.name, a.file);
  const cfg = state.config;
  openMenu(ev, [
    { label: "查看详情", icon: "chart", run: () => router.push(`/app/${a.id}`) },
    { label: "启动应用", icon: "play", disabled: !a.file, run: () => api.openPath(a.file).catch(fail) },
    "-",
    { label: "设置别名", icon: "edit", run: async () => (await editAppAlias(a)) && after?.() },
    { label: "复制应用名称", icon: "copy", run: () => copyText(a.name).then(() => toast("已复制")) },
    { label: "复制应用路径", icon: "copy", disabled: !a.file, run: () => copyText(a.file).then(() => toast("已复制")) },
    { label: "打开应用所在目录", icon: "folder", disabled: !a.file, run: () => api.revealInFolder(a.file).catch(fail) },
    ...linkEntries(a),
    "-",
    ig.ignored && ig.byRegex
      ? { label: "已被正则规则忽略", icon: "eyeoff", disabled: true, run: () => {} }
      : { label: ig.ignored ? "取消忽略" : "忽略此应用", icon: ig.ignored ? "eye" : "eyeoff", run: () => toggleIgnoreApp(a, !ig.ignored) },
    ...(cfg?.Behavior.IsWhiteList
      ? [{ label: ig.whiteListed ? "移出白名单" : "加入白名单", icon: "shield", run: () => toggleWhiteApp(a, !ig.whiteListed) }]
      : []),
    { label: "清空统计", icon: "trash", danger: true, run: async () => (await clearAppData(a)) && after?.() },
  ]);
}

export async function siteMenu(ev: MouseEvent, s: WebSite, router: Router, after?: () => void) {
  const ig = await api.urlIgnoreState(s.domain);
  openMenu(ev, [
    { label: "查看详情", icon: "chart", run: () => router.push(`/site/${s.id}`) },
    { label: "打开网站", icon: "external", run: () => api.openUrl(s.domain).catch(fail) },
    "-",
    { label: "设置别名", icon: "edit", run: async () => (await editSiteAlias(s)) && after?.() },
    { label: "复制域名", icon: "copy", run: () => copyText(s.domain).then(() => toast("已复制")) },
    "-",
    ig.byRegex
      ? { label: "已被正则规则忽略", icon: "eyeoff", disabled: true, run: () => {} }
      : { label: ig.ignored ? "取消忽略" : "忽略此网站", icon: ig.ignored ? "eye" : "eyeoff", run: () => toggleIgnoreSite(s, !ig.ignored) },
    { label: "清空统计", icon: "trash", danger: true, run: async () => (await clearSiteData(s)) && after?.() },
  ]);
}

// ------------------------------------------------------------------ Apps page list (design 14 §2.6)

/** What a list row's context menu needs from the list. */
export interface ListMenuCtx {
  /** 打开详情 (same as clicking the row). */
  open: () => void;
  /** 改分类 › choices, 未分类 (id 0) included. 新建分类… is added after them and passes NEW_CATEGORY to setCategory. */
  categories: { id: number; name: string }[];
  /** Current category id (0 = 未分类) — gets the check mark. */
  current: number;
  setCategory: (categoryId: number) => void | Promise<void>;
  /** Called after an alias / ignore / clear change so the list can reload. */
  after?: () => void;
}

/** Second-step menu at the same spot: the category list (the global menu has no submenus), then 新建分类… (#160),
 *  which calls `pick(NEW_CATEGORY)`: the caller creates the category and assigns it. */
function categoryMenuAt(x: number, y: number, cats: { id: number; name: string }[], current: number | null, pick: (id: number) => void) {
  openMenu({ clientX: x, clientY: y } as MouseEvent, [
    ...cats.map((c) => ({ label: c.name, checked: c.id === current, run: () => pick(c.id) })),
    "-",
    { label: "新建分类…", icon: "plus", run: () => pick(NEW_CATEGORY) },
  ]);
}

/** 应用 row: 打开详情 · 改分类 › · 设置别名… · 打开所在文件夹 · 复制进程名 · ─ · 忽略这个应用 / 取消忽略 · 清空统计. */
export async function appListMenu(ev: MouseEvent, a: App, c: ListMenuCtx) {
  const { clientX: x, clientY: y } = ev;
  const ig = await api.appIgnoreState(a.name, a.file).catch(() => ({ ignored: false, byRegex: false, whiteListed: false }));
  openMenu(ev, [
    { label: "打开详情", icon: "chart", shortcut: "Enter", run: c.open },
    { label: "改分类", icon: "tag", shortcut: "›", run: () => categoryMenuAt(x, y, c.categories, c.current, (id) => void c.setCategory(id)) },
    { label: "设置别名…", icon: "edit", run: async () => (await editAppAlias(a)) && c.after?.() },
    { label: "打开所在文件夹", icon: "folder", disabled: !a.file, run: () => api.revealInFolder(a.file).catch(fail) },
    { label: "复制进程名", icon: "copy", run: () => copyText(a.name).then(() => toast("已复制")) },
    "-",
    ig.ignored && ig.byRegex
      ? { label: "已被正则规则忽略", icon: "eyeoff", disabled: true, run: () => {} }
      : {
          label: ig.ignored ? "取消忽略" : "忽略这个应用",
          icon: ig.ignored ? "eye" : "eyeoff",
          run: async () => {
            await toggleIgnoreApp(a, !ig.ignored);
            c.after?.();
          },
        },
    { label: "清空统计", icon: "trash", danger: true, run: async () => (await clearAppData(a)) && c.after?.() },
  ]);
}

/** 网站 row: 打开详情 · 改分类 › · 设置别名… · 在浏览器里打开 · 复制域名 · ─ · 忽略这个网站 / 取消忽略. */
export async function siteListMenu(ev: MouseEvent, s: WebSite, c: ListMenuCtx) {
  const { clientX: x, clientY: y } = ev;
  const ig = await api.urlIgnoreState(s.domain).catch(() => ({ ignored: false, byRegex: false, whiteListed: false }));
  openMenu(ev, [
    { label: "打开详情", icon: "chart", shortcut: "Enter", run: c.open },
    { label: "改分类", icon: "tag", shortcut: "›", run: () => categoryMenuAt(x, y, c.categories, c.current, (id) => void c.setCategory(id)) },
    { label: "设置别名…", icon: "edit", run: async () => (await editSiteAlias(s)) && c.after?.() },
    { label: "在浏览器里打开", icon: "external", run: () => api.openUrl(s.domain).catch(fail) },
    { label: "复制域名", icon: "copy", run: () => copyText(s.domain).then(() => toast("已复制")) },
    "-",
    ig.byRegex
      ? { label: "已被正则规则忽略", icon: "eyeoff", disabled: true, run: () => {} }
      : {
          label: ig.ignored ? "取消忽略" : "忽略这个网站",
          icon: ig.ignored ? "eye" : "eyeoff",
          run: async () => {
            await toggleIgnoreSite(s, !ig.ignored);
            c.after?.();
          },
        },
  ]);
}

/** Right-click on a selected row: the menu acts on the whole selection (改分类 › / 忽略 only). */
export function selectionMenu(
  ev: MouseEvent,
  n: number,
  categories: { id: number; name: string }[],
  setCategory: (id: number) => void,
  ignore: () => void,
) {
  const { clientX: x, clientY: y } = ev;
  openMenu(ev, [
    { label: `改分类（${n} 个）`, icon: "tag", shortcut: "›", run: () => categoryMenuAt(x, y, categories, null, setCategory) },
    { label: `忽略这 ${n} 个`, icon: "eyeoff", run: ignore },
  ]);
}

/** Batch 忽略 with a confirm dialog listing the names. `keys` = process names (apps) / domains (sites). True when done. */
export async function ignoreMany(kind: "app" | "site", names: string[], keys: string[]): Promise<boolean> {
  const word = kind === "app" ? "应用" : "网站";
  const shown = names.slice(0, 12).join("、") + (names.length > 12 ? ` 等 ${names.length} 个` : "");
  const ok = await confirm(`忽略这 ${names.length} 个${word}？`, `${shown}\n\n忽略后不再记录它们，列表里也不再显示（⋯ 里打开「显示已忽略的」可以再看到）。`, {
    ok: "忽略",
    danger: true,
  });
  if (!ok) return false;
  const list = kind === "app" ? "ignoreProcess" : "ignoreUrl";
  try {
    for (const k of [...new Set(keys.filter(Boolean))]) await api.setListEntry(list, k, true);
    state.config = await api.config();
    toast(`已忽略 ${names.length} 个${word}`);
    return true;
  } catch (e) {
    fail(e);
    return false;
  }
}

export { saveConfig };
