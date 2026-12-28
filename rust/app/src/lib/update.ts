// The dialog about a newer version (mounted in App.vue). It opens by itself once for each version, when the window is on
// the screen; later from 设置 › 关于. Checking after the start is off by default: Tai asks about that once. After an update
// Tai says how it went.
import { computed, ref, watch } from "vue";
import { openDialogs, openPopovers } from "../components/ui/dialogs";
import { t } from "../i18n";
import { api, type Update } from "./api";
import { logError } from "./errlog";
import { legacyDialog } from "./legacy";
import { modeOpen, noticeDue, simple } from "./mode";
import { closeAction, fail, onScreen, state, toast, toastAction, undoToast } from "./store";
import { menu } from "./ui";

/** The version the dialog is about, while it is open; `done`: it is the running one, just updated. */
export const updateReq = ref<(Update & { done?: boolean }) | null>(null);
/** What the dot on 设置 is about: a skipped version has none, also when 检查更新 has found it again. */
export const updateNews = computed(() => (state.update?.skipped ? null : state.update));
/** The user asked for the check that found it: the dialog opens even if it was open before. */
const wanted = ref(false);

export function openUpdate(u: Update) {
  wanted.value = false;
  updateReq.value = u;
  markTold(u);
}

/** The user has seen the dialog about it. */
export function markTold(u: Update) {
  if (u.told) return;
  if (state.update?.version === u.version) state.update.told = true;
  api.updateTold(u.version).catch((e) => logError("update told", e));
}

/** Ask GitHub now and show what is new, once no other dialog is open; false = up to date. `again`: also a version that was
 *  shown or skipped before. */
export async function checkNow(again = true): Promise<boolean> {
  const u = await api.checkUpdate();
  state.update = u;
  wanted.value = again && !!u && u.version !== updateReq.value?.version;
  return !!u;
}

export const installUpdate = () => api.updateInstall().catch(fail);

async function tellOutcome() {
  const o = await api.updateOutcome();
  if (!o) return;
  if (o.ok) {
    const text = t("update.done", { v: o.update.version });
    if (o.update.notes) toastAction(text, t("set.update.notes"), () => void (updateReq.value = { ...o.update, done: true }));
    else toast(text);
  } else {
    // The dialog tells why and can try again.
    state.update = o.update;
    wanted.value = true;
  }
}

export async function setUpdateCheck(on: boolean) {
  await api.setUpdateCheck(on);
  if (state.config) state.config.General.CheckUpdateOnStart = on;
}

async function turnOn() {
  await setUpdateCheck(true);
  try {
    if (!(await checkNow(false))) toast(t("set.update.latest"));
  } catch {
    // Not what the user asked for, and logged by the shell. The next start tries again.
  }
}

export function watchUpdates() {
  // Never over another dialog: it may hold unsaved input, or a question that Enter answers. Nor over a menu, which would
  // still take the keys.
  const free = () => onScreen.value && !legacyDialog.busy && !modeOpen.value && !openDialogs.length && !openPopovers.size && !menu.value && !updateReq.value;
  // Without notes it is what an older Tai has found: they come with the next check.
  // 1.x 风格 only shows what the user has asked for.
  const unread = () => !simple.value && !!updateNews.value?.notes && !updateNews.value.told;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The bar about the downloaded version was there. */
  let offered = false;
  let bar = 0;
  watch(
    () => free() && (wanted.value || unread()),
    (due) => {
      clearTimeout(timer);
      // Not at once: a dialog closes for a moment when it lets another one ask something.
      if (due) timer = setTimeout(() => state.update && openUpdate(state.update), 300);
    },
    { immediate: true },
  );

  // The dialog was closed in the meantime.
  watch(
    () => state.updateJob?.phase === "ready" && free() && !undoToast.value,
    (due) => {
      if (due && !offered) {
        offered = true;
        toastAction(t("update.readyBar", { v: state.updateJob!.version }), t("update.restart"), installUpdate, true);
        bar = undoToast.value!.id;
      }
    },
    { immediate: true },
  );
  watch(
    () => state.updateJob?.phase,
    (phase) => {
      if (phase === "downloading") offered = false;
      if (phase !== "ready" && bar && undoToast.value?.id === bar) undoToast.value = null;
      // Nobody would see why: the dialog tells it.
      if (phase === "failed" && !updateReq.value) wanted.value = true;
    },
  );
  tellOutcome().catch((e) => logError("update outcome", e));

  let asked = false;
  let question = 0;
  watch(simple, (on) => on && closeAction(question));
  watch(
    // The notice about what is recorded comes first; the shell then keeps this question for the next start.
    () => !!state.config && !simple.value && !state.config.General.CheckUpdateOnStart && !noticeDue.value && !undoToast.value && free(),
    async (due) => {
      if (!due || asked) return;
      asked = true;
      try {
        if (await api.askUpdateCheck()) question = toastAction(t("update.ask"), t("update.ask.on"), () => turnOn().catch(fail), true);
      } catch (e) {
        logError("update question", e);
      }
    },
    { immediate: true },
  );
}
