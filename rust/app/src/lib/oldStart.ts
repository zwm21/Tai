// Tai 1.x still starts with Windows: it records next to this one, and into the same database when both are in one folder;
// there it can also stop with an error over a setting it does not know (#449). Said once, by a bar that turns it off;
// the settings keep a row for it.
import { ref, watch } from "vue";
import { openDialogs } from "../components/ui/dialogs";
import { t } from "../i18n";
import { api } from "./api";
import { legacyDialog } from "./legacy";
import { modeOpen } from "./mode";
import { untold } from "./notice";
import { onScreen, state, toast, toastAction, undoToast } from "./store";

const TOLD_KEY = "tai.oldStartTold";

export const oldStart = ref(false);

export async function findOldStart() {
  oldStart.value = await api.legacyAutostart().catch(() => false);
}

/** Windows may ask for administrator rights. */
export async function stopOldStart() {
  const r = await api.legacyDisableAutostart();
  if (r === "off") oldStart.value = false;
  toast(t(r === "off" ? "legacy.autostartOff" : r === "declined" ? "legacy.autostartDeclined" : "legacy.autostartFailed"), r === "off" ? "info" : "error");
}

export function watchOldStart() {
  if (localStorage.getItem(TOLD_KEY)) return;
  void findOldStart();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = watch(
    () => {
      const c = state.config;
      // After the import dialog, which can turn it off itself, and after the notice about what is recorded.
      return oldStart.value && !!c && !untold(c.Behavior).length && onScreen.value && !legacyDialog.busy && !modeOpen.value && !openDialogs.length && !undoToast.value;
    },
    (due) => {
      clearTimeout(timer);
      if (!due) return;
      // Not at once: the question about updates may be on its way and would take the place of the bar.
      timer = setTimeout(() => {
        stop();
        localStorage.setItem(TOLD_KEY, "1");
        toastAction(t("legacy.autostartOn"), t("legacy.disable"), stopOldStart, true);
      }, 500);
    },
  );
}
