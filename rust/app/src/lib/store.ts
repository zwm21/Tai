// Small global store: config, categories, tracker status, live refresh tick, toasts.
import { reactive, ref, watch } from "vue";
import { listen } from "@tauri-apps/api/event";
import { api, isTauri, type Category, type Config, type Status, type WebCategory } from "./api";

export const state = reactive({
  config: null as Config | null,
  categories: [] as Category[],
  webCategories: [] as WebCategory[],
  status: { state: "idle", process: null } as Status,
  /** Bumped whenever the tracker writes data; pages re-query on change. */
  tick: 0,
  dark: false,
});

export const toasts = ref<{ id: number; text: string; kind: "info" | "error" }[]>([]);
let toastId = 0;
export function toast(text: string, kind: "info" | "error" = "info") {
  const id = ++toastId;
  toasts.value.push({ id, text, kind });
  setTimeout(() => (toasts.value = toasts.value.filter((t) => t.id !== id)), kind === "error" ? 5000 : 2500);
}
/** Undo toast (design 16 §8.6): dark, with an 撤销 button, 8 s. `at` = fixed viewport box to sit in (the card the
 *  move came from: its left / width and the y of its bottom edge); absent = the global toast spot. One at a time. */
export interface UndoToast {
  id: number;
  text: string;
  undo: () => Promise<void>;
  at?: { left: number; bottom: number; width: number };
}
export const undoToast = ref<UndoToast | null>(null);
let undoTimer: ReturnType<typeof setTimeout> | undefined;
export function toastUndo(text: string, undo: () => Promise<void>, at?: UndoToast["at"]) {
  const id = ++toastId;
  undoToast.value = { id, text, undo, at };
  clearTimeout(undoTimer);
  undoTimer = setTimeout(() => {
    if (undoToast.value?.id === id) undoToast.value = null;
  }, 8000);
}
/** Run the undo of the current undo toast (the toast closes first, errors go to `fail`). */
export async function runUndo() {
  const t = undoToast.value;
  undoToast.value = null;
  if (!t) return;
  try {
    await t.undo();
  } catch (e) {
    fail(e);
  }
}
export function fail(e: unknown) {
  toast(typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e), "error");
}

export async function loadCategories() {
  [state.categories, state.webCategories] = await Promise.all([api.categories(), api.webCategories()]);
}

export function categoryOf(id: number): { name: string; color: string; iconFile: string } {
  const c = state.categories.find((c) => c.id === id);
  return c ?? { name: "未分类", color: "#a1a1aa", iconFile: "" };
}
export function webCategoryOf(id: number): { name: string; color: string; iconFile: string } {
  const c = state.webCategories.find((c) => c.id === id);
  return c ?? { name: "未分类", color: "#a1a1aa", iconFile: "" };
}

export async function saveConfig(c: Config) {
  await api.saveConfig(c);
  state.config = JSON.parse(JSON.stringify(c));
}

// ------------------------------------------------------------------ theme

const media = window.matchMedia("(prefers-color-scheme: dark)");

/** ThemeColor values (compared case-insensitively) that mean "unset" → the random palette engine (lib/palette.ts)
 *  decides the primary: the C# app's defaults #2B20D9 / #5B4BFF, the Fitness default pink #FA114F and the Morandi
 *  default sage #5E8C7F. */
export const LEGACY_ACCENTS = ["#2b20d9", "#5b4bff", "#fa114f", "#5e8c7f"];
/** Value Settings writes for the 「跟随配色」 (default) swatch. Keeps the C# app happy (valid color) while meaning "unset". */
export const DEFAULT_ACCENT_VALUE = "#2b20d9";
export function isCustomAccent(c: string | undefined | null): boolean {
  if (!c) return false;
  const v = c.trim().toLowerCase();
  return /^#[0-9a-f]{6}$/.test(v) && !LEGACY_ACCENTS.includes(v);
}

/** Default data colours (legacy name `RINGS`, no ring UI exists): the light-theme DEFAULTS from style.css before the
 *  random palette applies. The real colours change at runtime — prefer the CSS tokens (`--primary` / `--web` /
 *  `--success`, legacy `--move` / `--stand` / `--exercise`) or lib/charts token getters.
 *  `end` equals `color`: there are no gradients. */
export const RINGS = {
  move: { color: "#2563EB", end: "#2563EB", label: "应用" },
  exercise: { color: "#22C55E", end: "#22C55E", label: "正向" },
  stand: { color: "#0D9488", end: "#0D9488", label: "网站" },
} as const;
export type RingKey = keyof typeof RINGS;

let themeApplied = false;
let fadeTimer: ReturnType<typeof setTimeout> | undefined;
function applyTheme() {
  const g = state.config?.General;
  const mode = g?.Theme ?? 2;
  const dark = mode === 1 || (mode === 2 && media.matches);
  const root = document.documentElement;
  // cross-fade colours (not layout) when light/dark flips after startup — same class lib/palette.ts uses
  if (themeApplied && dark !== root.classList.contains("dark") && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    root.classList.add("tai-palette-fade");
    clearTimeout(fadeTimer);
    fadeTimer = setTimeout(() => root.classList.remove("tai-palette-fade"), 260);
  }
  themeApplied = true;
  state.dark = dark;
  root.classList.toggle("dark", state.dark);
  // 主题色 setting removed (owner, 2026-12-16): the primary always comes from the logo palette; a ThemeColor saved by
  // the C# app or older builds is kept in the config file but ignored here.
  root.classList.remove("custom-accent");
  root.style.removeProperty("--user-accent");
  root.style.removeProperty("--accent"); // old code set it inline; it would shadow the alias
}

media.addEventListener("change", applyTheme);
watch(() => state.config?.General.Theme, applyTheme);

// ------------------------------------------------------------------ boot

export async function boot() {
  applyTheme();
  if (!isTauri) return;
  state.config = await api.config();
  applyTheme();
  await loadCategories();
  state.status = await api.status();
  // Pushed on every tracker status change (incl. pause/resume from the tray); the poll below is a fallback.
  await listen<Status>("tai://status", (e) => {
    state.status = e.payload;
  });
  let pending = false;
  await listen("tai://updated", () => {
    // Coalesce bursts (one write per segment) into one refresh.
    if (pending) return;
    pending = true;
    setTimeout(() => {
      pending = false;
      state.tick++;
    }, 800);
  });
  setInterval(async () => {
    try {
      state.status = await api.status();
    } catch {
      /* ignore */
    }
  }, 3000);
}
