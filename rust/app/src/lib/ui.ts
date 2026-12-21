// Imperative context menu / dialog helpers.
import { ref } from "vue";

export interface MenuItem {
  label: string;
  icon?: string;
  danger?: boolean;
  disabled?: boolean;
  checked?: boolean;
  /** Display-only shortcut hint, e.g. "Ctrl C". */
  shortcut?: string;
  run: () => void;
}
export type MenuEntry = MenuItem | "-";

export const menu = ref<{ x: number; y: number; items: MenuEntry[] } | null>(null);

export function openMenu(ev: MouseEvent, items: MenuEntry[]) {
  menu.value = { x: ev.clientX, y: ev.clientY, items };
}
export function closeMenu() {
  menu.value = null;
}

interface DialogState {
  title: string;
  message?: string;
  ok?: string;
  danger?: boolean;
  input?: string;
  placeholder?: string;
  maxLength?: number;
  resolve: (v: boolean) => void;
}
export const dialog = ref<DialogState | null>(null);

export function resolveDialog(ok: boolean) {
  const d = dialog.value;
  dialog.value = null;
  d?.resolve(ok);
}

export function confirm(title: string, message?: string, opts: { ok?: string; danger?: boolean } = {}): Promise<boolean> {
  return new Promise((resolve) => (dialog.value = { title, message, ...opts, resolve }));
}

export function prompt(
  title: string,
  value: string,
  opts: { message?: string; placeholder?: string; maxLength?: number } = {},
): Promise<string | null> {
  return new Promise((resolve) => {
    const d: DialogState = {
      title,
      ...opts,
      input: value,
      resolve: (ok) => resolve(ok ? (d.input ?? "") : null),
    };
    // v-model writes through the reactive proxy into `d`, so `d.input` is current on resolve.
    dialog.value = d;
  });
}

export async function copyText(text: string) {
  await navigator.clipboard.writeText(text);
}
