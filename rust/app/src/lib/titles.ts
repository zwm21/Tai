// Window titles and the timeline: nothing is recorded before the user was told. The notice waits for the window to be on
// the screen (an autostart begins in the tray), for the import dialog of a first start and for the choice of the mode.
import { watch } from "vue";
import type { Router } from "vue-router";
import { t } from "../i18n";
import { api } from "./api";
import { legacyDialog } from "./legacy";
import { modeOpen, noticeDue, simple } from "./mode";
import { notice, untold } from "./notice";
import { closeAction, fail, onScreen, state, toastAction } from "./store";

export function watchTitleNotice(router: Router) {
  let telling = false;
  let bar = 0;
  watch(simple, (on) => on && closeAction(bar));
  watch(
    () => noticeDue.value && onScreen.value && !legacyDialog.busy && !modeOpen.value,
    async (due) => {
      if (!due || telling) return;
      telling = true;
      const { text, hash } = notice(untold(state.config!.Behavior));
      bar = toastAction(t(text), t("apps.toSettings"), () => void router.push(`/settings${hash}`), true);
      try {
        state.config = await api.noticeShown();
      } catch (e) {
        fail(e);
      } finally {
        telling = false;
      }
    },
    { immediate: true },
  );
}
