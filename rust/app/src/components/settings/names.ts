// Names that both the settings page and its overview card show.
import { t, type Key } from "../../i18n";
import type { Status } from "../../lib/api";
import { simple } from "../../lib/mode";

/** General.Theme: 0 light, 1 dark, 2 as in Windows. */
export const themeName = (v: number): string => t(v === 0 ? "theme.light" : v === 1 ? "theme.dark" : "theme.system");

/** General.StartPage, by its value (the addresses: lib/routes.ts). */
export const startPages = (): { label: Key; icon: string }[] => [
  { label: "nav.overview", icon: "home" },
  simple.value ? { label: "nav.stats", icon: "bar-chart" } : { label: "common.apps", icon: "app" },
  simple.value ? { label: "nav.data", icon: "list" } : { label: "common.sites", icon: "globe" },
  { label: "nav.categories", icon: "tag" },
];

export const statusName = (s: Status["state"]): string => t(`set.status.${s}`);
