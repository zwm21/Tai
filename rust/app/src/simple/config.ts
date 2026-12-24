// The settings as the page of 极简 edits them: a copy that is saved shortly after a change, as in pages/Settings.vue.
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import type { Config } from "../lib/api";
import { fail, saveConfig, state } from "../lib/store";

const clone = (c: Config): Config => JSON.parse(JSON.stringify(c));

export function useConfig() {
  const cfg = ref<Config>(clone(state.config!));
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: Config | null = null;
  let saving = false;
  /** The copy is replaced from outside: nothing to save. */
  let taking = false;
  async function flush() {
    await nextTick(); // the watcher below has seen the last change then
    clearTimeout(timer);
    const c = pending;
    pending = null;
    if (!c) return;
    saving = true;
    try {
      await saveConfig(c);
    } catch (e) {
      fail(e);
    } finally {
      saving = false;
    }
  }
  watch(
    cfg,
    (c) => {
      if (taking) return;
      const [now, was] = [c.General, state.config!.General];
      pending = clone(c);
      clearTimeout(timer);
      timer = setTimeout(flush, now.UiMode !== was.UiMode || now.Theme !== was.Theme || now.ThemeColor !== was.ThemeColor || now.Language !== was.Language ? 60 : 300);
    },
    { deep: true },
  );
  watch(
    () => state.config,
    (c) => {
      if (!c || pending || saving || JSON.stringify(c) === JSON.stringify(cfg.value)) return;
      taking = true;
      cfg.value = clone(c);
      void nextTick(() => (taking = false));
    },
  );
  onBeforeUnmount(() => void flush());
  return { cfg, flush };
}
