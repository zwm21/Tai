// 界面: 1.x 风格 (Tai 1.x one to one, src/simple; 极简 in the comments, its name in 2.7.0) or 完整. General.UiMode is empty until the user has chosen, which the dialog in
// App.vue asks once (new and upgraded alike); until then the full pages show.
import { computed } from "vue";
import { saveConfig, state } from "./store";

export type UiMode = "simple" | "full";
export const UI_MODES: UiMode[] = ["simple", "full"];

export const simple = computed(() => state.config?.General.UiMode === "simple");
/** Not chosen yet: the dialog comes before the notice about window titles and anything about updates. */
export const modeOpen = computed(() => !!state.config && !UI_MODES.includes(state.config.General.UiMode as UiMode));

export async function setMode(m: UiMode) {
  const c = state.config;
  if (c) await saveConfig({ ...c, General: { ...c.General, UiMode: m } });
}
