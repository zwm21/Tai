<script setup lang="ts">
// The window of 1.x (DefaultWindow, MainWindow, PageContainer): title bar, navigation, and the page in a frame.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Component } from "vue";
import { useRouter, type RouteLocationNormalizedLoaded } from "vue-router";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { t } from "../i18n";
import LogoMark from "../components/LogoMark.vue";
import { api, isTauri } from "../lib/api";
import { startPath } from "../lib/routes";
import { SYSTEM_FONT, fail, onScreen, state } from "../lib/store";
import { menu } from "../lib/ui";
import "./one.css";
import Frame from "./Frame.vue";
import { menuAt, openMenu, type Entry as MenuEntry } from "./msg";
import Side from "./Side.vue";
import Talk from "./Talk.vue";
import IcoBtn from "./ui/IcoBtn.vue";
import { accent } from "./color";
import { FONT, font } from "./ui/measure";
import Menu from "./ui/Menu.vue";

// ---- colours and font, for everything of 极简: the dialogs of 2.x sit outside of this window
const root = document.documentElement;
root.classList.add("one");
watch(
  () => [state.config?.General.ThemeColor, state.dark] as const,
  ([c, dark]) => root.style.setProperty("--o-theme", accent(c, dark)),
  { immediate: true },
);
watch(
  () => state.config?.General.FontFamily,
  (f) => {
    const name = (f ?? "").replace(/["\\]/g, "").trim();
    font.value = !name ? FONT : name === SYSTEM_FONT ? `system-ui, "Microsoft YaHei UI", sans-serif` : `"${name}", ${FONT}`;
    root.style.setProperty("--o-font", font.value);
  },
  { immediate: true },
);
onBeforeUnmount(() => {
  root.classList.remove("one");
  root.style.removeProperty("--o-theme");
  root.style.removeProperty("--o-font");
});

// ---- pages. The four of the navigation begin anew every time; what is opened from them lies on top until 返回.
interface Open { id: number; route: RouteLocationNormalizedLoaded; page: Component }
const TOP = ["home", "stats", "data", "categories"];
const PATHS = ["/", "/stats", "/data", "/categories"];
const router = useRouter();
const stack = shallowRef<Open[]>([]);
const index = ref(0);
let ids = 0;
let fresh = false;
function show(r: RouteLocationNormalizedLoaded) {
  if (!r.meta.one) return;
  const l = stack.value;
  const [last, before] = [l.at(-1), l.at(-2)];
  const make = (): Open => ({ id: ++ids, route: r, page: r.matched.at(-1)!.components!.default as Component });
  const at = TOP.indexOf(String(r.name));
  if (last?.route.path === r.path && !fresh) stack.value = [...l.slice(0, -1), { ...last, route: r }];
  else if (before?.route.path === r.path && !fresh) stack.value = l.slice(0, -1);
  else if (at >= 0) stack.value = [make()];
  else stack.value = [...(last && window.history.state?.replaced ? l.slice(0, -1) : l), make()];
  if (at >= 0) index.value = at;
  fresh = false;
}
watch(router.currentRoute, show, { immediate: true });
const canBack = computed(() => stack.value.length > 1 || (stack.value.length === 1 && !TOP.includes(String(stack.value[0].route.name))));
const back = () => canBack.value && void router.replace(stack.value.at(-2)?.route.fullPath ?? "/");
function go(i: number) {
  if (stack.value.length === 1 && router.currentRoute.value.path === PATHS[i]) return;
  fresh = true;
  void router.push(PATHS[i]);
}
/** Only the settings need more of the address than its parameters. */
const propsOf = (r: RouteLocationNormalizedLoaded) => (r.name === "settings" ? { hash: r.hash } : r.params);

/** Closing ended the window of 1.x: it opens again with the start page and what is recorded by then. */
let closed = false;
watch(onScreen, async (on) => {
  if (!isTauri) return;
  if (!on) {
    closed = !(await getCurrentWindow().isMinimized().catch(() => true));
    return;
  }
  if (!closed) return;
  closed = false;
  stack.value = [];
  await router.replace(startPath(state.config?.General.StartPage ?? 0));
  if (!stack.value.length) show(router.currentRoute.value);
});

// ---- window
const win = isTauri ? getCurrentWindow() : null;
const max = ref(false);
let unlisten: (() => void) | undefined;
onMounted(async () => {
  if (!win) return;
  max.value = await win.isMaximized();
  unlisten = await win.onResized(async () => (max.value = await win.isMaximized()));
});
onBeforeUnmount(() => unlisten?.());
const paused = computed(() => state.status.state === "paused");
/** 1.x could not pause: the menu of the logo and the one in the tray do. */
function logoMenu(e: MouseEvent) {
  openMenu(e, [{ label: t(paused.value ? "rec.start" : "rec.stop"), run: () => void api.setPaused(!paused.value).then((s) => (state.status = s), fail) }]);
}

// ---- the fourth button of the mouse goes back; WebView2 would go back in its own history
const side = (e: MouseEvent) => {
  if (e.button !== 3 && e.button !== 4) return;
  e.preventDefault();
  if (e.type === "mousedown" && e.button === 3) back();
};
onMounted(() => ["mousedown", "mouseup", "auxclick"].forEach((k) => window.addEventListener(k, side as EventListener, true)));
onBeforeUnmount(() => ["mousedown", "mouseup", "auxclick"].forEach((k) => window.removeEventListener(k, side as EventListener, true)));

// ---- menus, also those of shared code
const open = computed<{ x: number; y: number; items: MenuEntry[] } | null>(() => {
  if (menuAt.value) return menuAt.value;
  const m = menu.value;
  return m && { x: m.x, y: m.y, items: m.items.map((i) => (i === "-" ? i : { label: i.label, off: i.disabled, on: i.checked, run: i.run })) };
});
function shut() {
  menuAt.value = null;
  menu.value = null;
}
watch(stack, () => nextTick(shut));
</script>

<template>
  <div class="t1 o-shell" :class="{ max }">
    <header class="bar" data-tauri-drag-region>
      <div class="back" :class="{ on: canBack }"><IcoBtn icon="Back" :size="10" :title="t('simple.back')" :aria-label="t('simple.back')" :tabindex="canBack ? 0 : -1" @click="back" /></div>
      <LogoMark :size="18" :paused="paused" data-tauri-drag-region @contextmenu.prevent="logoMenu" />
      <span class="tt" data-tauri-drag-region @contextmenu.prevent="logoMenu">Tai<span v-if="paused" class="o-paused"> · {{ t("rec.off") }}</span></span>
      <span class="sp" data-tauri-drag-region />
      <IcoBtn icon="ChromeMinimize" :size="10" :w="46" :h="32" :title="t('top.minimize')" :aria-label="t('top.minimize')" @click="win?.minimize()" />
      <IcoBtn
        :icon="max ? 'ChromeRestore' : 'ChromeMaximize'"
        :size="10"
        :w="46"
        :h="32"
        :title="t(max ? 'simple.restore' : 'top.maximize')"
        :aria-label="t(max ? 'simple.restore' : 'top.maximize')"
        @click="win?.toggleMaximize()"
      />
      <IcoBtn icon="ChromeClose" :size="10" :w="46" :h="32" :title="t('common.close')" :aria-label="t('common.close')" @click="win?.close()" />
    </header>
    <Side :index="index" @go="go" @settings="router.push('/settings')" />
    <main class="area">
      <Frame v-for="(o, i) in stack" :key="o.id" :shown="i === stack.length - 1" :fill="!!o.route.meta.fill"><component :is="o.page" v-bind="propsOf(o.route)" /></Frame>
    </main>
    <div id="t1-pop" />
    <Menu v-if="open" :x="open.x" :y="open.y" :items="open.items" @close="shut" />
  </div>
  <Talk />
</template>

<style scoped>
.o-shell {
  position: fixed;
  inset: 0;
  overflow: hidden;
  border: 1px solid var(--o-window-line);
  background: linear-gradient(to bottom right, var(--o-window) 80%, var(--o-theme) var(--o-gradient-end)) padding-box;
}
.o-shell.max {
  border: 0;
}
.bar {
  position: absolute;
  z-index: 5;
  inset: 0 0 auto;
  display: flex;
  align-items: center;
  height: 32px;
  padding-left: 15px;
}
/* 1.x centres them lower than the buttons of the window */
.bar > :nth-child(-n + 3) {
  margin-top: 3.2px;
}
.back {
  flex: none;
  width: 0;
  overflow: hidden;
  transition: width 0.15s linear;
}
.back.on {
  width: 35px;
  transition-duration: 0.1s;
}
.tt {
  margin-left: 15px;
  color: var(--o-default);
  white-space: nowrap;
}
.sp {
  flex: 1;
  height: 100%;
}
.area {
  position: absolute;
  inset: 40px 10px 10px 80px;
  overflow: hidden;
  border: 1px solid var(--o-content-line);
  border-radius: 5px;
  background: var(--o-content);
}
</style>
