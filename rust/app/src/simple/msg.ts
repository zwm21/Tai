// Messages, questions and menus the way 1.x shows them; Shell.vue draws them. What shared code asks for through lib/ui.ts
// and lib/store.ts comes out the same way.
import { ref, shallowRef } from "vue";
import type { IconName } from "./icons";

export type SayKind = "info" | "success" | "error";
export interface Said { id: number; text: string; kind: SayKind; icon: IconName }
export const said = shallowRef<Said | null>(null);
let ids = 0;
/** A message at the top edge over the darkened window, for three seconds. */
export function say(text: string, kind: SayKind = "info", icon?: IconName) {
  said.value = { id: ++ids, text, kind, icon: icon ?? (kind === "error" ? "Error" : "Accept") };
}
export const done = (text: string) => say(text, "success");
export const wrong = (text: string) => say(text, "error", "IncidentTriangle");

export interface Ask {
  title: string;
  message: string;
  /** With a box to type in; `message` is its placeholder. */
  input?: string;
  ok?: string;
  /** False keeps the dialog open; it says why by itself. */
  check?: (v: string) => boolean;
  resolve: (v: string | null) => void;
}
export const asked = ref<Ask | null>(null);
export const ask = (title: string, message: string) => new Promise<boolean>((r) => (asked.value = { title, message, resolve: (v) => r(v !== null) }));
export const askText = (title: string, message: string, input: string, check: (v: string) => boolean) =>
  new Promise<string | null>((resolve) => (asked.value = { title, message, input, check, resolve }));

export interface Item {
  label: string;
  run?: () => void;
  off?: boolean;
  on?: boolean;
  sub?: Item[];
}
export type Entry = Item | "-";
export const menuAt = shallowRef<{ x: number; y: number; items: Entry[] } | null>(null);
export function openMenu(e: MouseEvent, items: Entry[]) {
  // Opened with the keyboard: there is no pointer, so it goes below the control.
  const r = e.detail || e.clientX || e.clientY ? null : (e.currentTarget as HTMLElement | null)?.getBoundingClientRect();
  menuAt.value = { x: r ? r.left : e.clientX, y: r ? r.bottom : e.clientY, items };
}
