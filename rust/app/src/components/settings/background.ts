// 后台计时 (#386, #258): what the rows of both layouts show for the chosen apps (tai-core background.rs).
import { computed, ref, watch, type Ref } from "vue";
import { t } from "../../i18n";
import { displayName } from "../../lib/actions";
import { api, type App, type BackgroundApp, type IgnoreState } from "../../lib/api";
import { state } from "../../lib/store";
import { today, ymd } from "../../lib/time";

const WHEN = ["sound", "run"] as const;
export type When = (typeof WHEN)[number];
const key = (process: string) => process.toLowerCase();

export function useBackground(rules: Ref<BackgroundApp[]>, dur: (seconds: number) => string) {
  const whens = computed(() => WHEN.map((value) => ({ value, label: t(`set.back.${value}`) })));
  const apps = ref<App[]>([]);
  const todays = ref(new Map<number, number>());
  const states = ref(new Map<string, IgnoreState>());
  const byName = computed(() => new Map(apps.value.map((a) => [key(a.name), a])));
  const appOf = (r: BackgroundApp) => byName.value.get(key(r.Process));
  const nameOf = (r: BackgroundApp) => (appOf(r) ? displayName(appOf(r)!) : r.Process);

  async function load() {
    if (!rules.value.length) return;
    try {
      const d = ymd(today());
      const [all, back] = await Promise.all([api.allApps(), api.backgroundDays(d, d)]);
      apps.value = all;
      todays.value = new Map(back.days.map((x) => [x.id, x.seconds]));
      const list = await Promise.all(rules.value.map(async (r) => [key(r.Process), await api.appIgnoreState(r.Process, appOf(r)?.file ?? "")] as const));
      states.value = new Map(list);
    } catch {
      /* logged by the backend; the rows fall back to the process name */
    }
  }
  watch(
    () => [rules.value.map((r) => r.Process).join(), state.tick, state.config?.Behavior.IgnoreProcessList.join("\n"), state.config?.Behavior.IsWhiteList, state.config?.Behavior.ProcessWhiteList.join("\n")],
    load,
    { immediate: true },
  );

  /** Today's time, or why there is none. */
  function about(r: BackgroundApp): string | undefined {
    const s = states.value.get(key(r.Process));
    if (s?.ignored) return t("set.back.ignored");
    if (s && state.config?.Behavior.IsWhiteList && !s.whiteListed) return t("set.back.notAllowed");
    const secs = todays.value.get(appOf(r)?.id ?? 0);
    return secs ? t("set.back.today", { dur: dur(secs) }) : undefined;
  }
  /** The apps to choose from: used before and not in the list yet, most used first. */
  const free = computed(() => {
    const have = new Set(rules.value.map((r) => key(r.Process)));
    return apps.value.filter((a) => a.totalTime > 0 && !have.has(key(a.name))).sort((a, b) => b.totalTime - a.totalTime);
  });
  const loadApps = async () => void (apps.value = await api.allApps());
  return { whens, appOf, nameOf, about, free, loadApps };
}
