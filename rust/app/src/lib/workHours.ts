// 分类 › 工作时间: only some hours of each day count, by the clock. Whether they do is in the address (`?h=work`), so a page
// that is opened fresh counts the whole day; which hours is a setting (Behavior.WorkFrom / WorkTo).
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import type { HourWindow } from "./api";
import { fail, saveConfig, state } from "./store";

/** The same limits as `Behavior::work_hours` in tai-core/src/config.rs. */
export function workHours(): HourWindow {
  const b = state.config?.Behavior;
  const from = Math.min(b?.WorkFrom ?? 9, 23);
  return { from, to: Math.min(24, Math.max(from + 1, b?.WorkTo ?? 18)) };
}
export async function setWorkHours(h: HourWindow) {
  const c = state.config;
  if (!c) return;
  try {
    await saveConfig({ ...c, Behavior: { ...c.Behavior, WorkFrom: h.from, WorkTo: h.to } });
  } catch (e) {
    fail(e);
  }
}

export function useWorkHours() {
  const route = useRoute();
  const router = useRouter();
  const path = route.path;
  const inUrl = () => route.query.h === "work";
  const work = ref(inUrl());
  watch(inUrl, (on) => {
    if (route.path === path) work.value = on;
  });
  watch(work, (on) => {
    if (route.path !== path || inUrl() === on) return;
    const { h: _, ...rest } = route.query;
    void router.replace({ query: on ? { ...rest, h: "work" } : rest });
  });
  /** What the catalogue is asked for; null = the whole day. */
  const hours = () => (work.value ? workHours() : null);
  /** Changes when other hours count. */
  const hoursKey = computed(() => {
    const h = hours();
    return h ? `${h.from}-${h.to}` : "";
  });
  /** For links to the other 分类 page. */
  const hoursQuery = (): Record<string, string> => (work.value ? { h: "work" } : {});
  return { work, hours, hoursKey, hoursQuery };
}
