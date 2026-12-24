<script setup lang="ts">
// 更多: what 1.x did not have, drawn like its settings. The same rows as in pages/Settings.vue, with the same texts.
import { computed, nextTick, onMounted, ref, shallowRef, watch } from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { langs, t, tn } from "../../i18n";
import { clockText } from "../../i18n/fmt";
import CategoryEditor from "../../components/CategoryEditor.vue";
import { importCategoryFile } from "../../components/settings/categoryFile";
import { api, dataGen, type App, type AppInfo, type Category, type Config, type WebCategory } from "../../lib/api";
import { displayName } from "../../lib/actions";
import { backupLine, everyText, fileSize } from "../../lib/backup";
import { dayStart } from "../../lib/dayStart";
import { openLegacyImport } from "../../lib/legacy";
import { mergeReq } from "../../lib/mergeApps";
import { UI_MODES } from "../../lib/mode";
import { askUndo, batchFacts, batches, loadBatches, openResort, openSort, setAutoSort } from "../../lib/sorting";
import { SYSTEM_FONT, fail, setDayStart, setLive, state, toast } from "../../lib/store";
import { rangeOf, today, ymd } from "../../lib/time";
import { confirm, copyText } from "../../lib/ui";
import { setUpdateCheck } from "../../lib/update";
import { openMenu, wrong } from "../msg";
import { untilToday } from "../period";
import { byName, dur } from "../text";
import Box from "../ui/Box.vue";
import Btn from "../ui/Btn.vue";
import Choose, { type Choice } from "../ui/Choose.vue";
import Group from "../ui/Group.vue";
import Line from "../ui/Line.vue";
import Months from "../ui/Months.vue";
import Pick from "../ui/Pick.vue";
import Texts from "../ui/Texts.vue";
import Toggle from "../ui/Toggle.vue";
import SettingsBackground from "./SettingsBackground.vue";
import SettingsReminders from "./SettingsReminders.vue";

const props = defineProps<{ flush: () => Promise<void>; info: AppInfo | null }>();
const emit = defineEmits<{ info: [AppInfo] }>();
const cfg = defineModel<Config>({ required: true });
const busy = ref("");
/** One thing at a time; what goes wrong is said. */
async function run(what: string, f: () => Promise<unknown>) {
  if (busy.value) return;
  busy.value = what;
  try {
    await f();
  } catch (e) {
    fail(e);
  } finally {
    busy.value = "";
  }
}

// ---- recording
const paused = computed(() => state.status.state === "paused");
const record = () => run("rec", async () => (state.status = await api.setPaused(!paused.value)));
const away = computed(() => [1, 3, 5, 10, 15, 30].map((n) => ({ value: n, label: t("common.nMin", { n }) })));
const hours = computed(() => [0, 1, 2, 3, 4, 5, 6].map((h) => ({ value: h, label: clockText(h) })));
const rules = computed(() => [...cfg.value.Behavior.IgnoreProcessList, ...cfg.value.Behavior.IgnoreURLList].some((s) => s.trim()));
const clearIgnored = () =>
  run("ignored", async () => {
    await props.flush(); // the backend matches the saved lists
    const d = await api.ignoredData();
    const back = d.backgroundSeconds ? dur(d.backgroundSeconds) : "";
    const secs = dur(d.appSeconds);
    const apps = !d.apps ? "" : back ? tn("set.clearIgnored.appsBack", d.apps, { dur: secs, back }) : tn("set.clearIgnored.apps", d.apps, { dur: secs });
    const sites = d.sites ? tn("set.clearIgnored.sites", d.sites, { dur: dur(d.siteSeconds) }) : "";
    if (!apps && !sites) return toast(t("set.clearIgnored.nothing"));
    const what = apps && sites ? t("set.clearIgnored.both", { apps, sites }) : apps || sites;
    if (!(await confirm(t("set.clearIgnored"), t("set.clearIgnored.ask", { what }), { ok: t("common.clear"), danger: true }))) return;
    const r = await api.clearIgnored();
    toast(tn("set.clearIgnored.done", r.apps + r.sites));
  });
const titles = ref(0);
const countTitles = () => api.titleCount().then((n) => (titles.value = n), fail);
onMounted(countTitles);
function setTitles(on: boolean) {
  cfg.value.Behavior.IsWindowTitleEnabled = on;
  if (on) cfg.value.Behavior.IsTitleNoticeShown = true;
}
const clearTitles = () =>
  run("titles", async () => {
    if (!(await confirm(t("set.clearTitles"), t("set.clearTitles.ask"), { ok: t("common.clear"), danger: true }))) return;
    await api.clearTitles();
    await countTitles();
    toast(t("common.cleared"));
  });
/** From when to when each app was used. */
const hasTimeline = ref(false);
const findTimeline = () => api.hasTimeline().then((v) => (hasTimeline.value = v), fail);
onMounted(findTimeline);
function setTimeline(on: boolean) {
  cfg.value.Behavior.IsTimelineEnabled = on;
  if (on) cfg.value.Behavior.IsTimelineNoticeShown = true;
}
const clearTimeline = () =>
  run("timeline", async () => {
    if (!(await confirm(t("set.clearTimeline"), t("set.clearTimeline.ask"), { ok: t("common.clear"), danger: true }))) return;
    await api.clearTimeline();
    await findTimeline();
    toast(t("common.cleared"));
  });

// ---- sorting, see components/settings/SortSection.vue
const autoSort = computed(() => !!state.config?.Sorting?.IsEnabled);
onMounted(loadBatches);
watch(dataGen, loadBatches);

// ---- the window
const modes = computed(() => UI_MODES.map((v) => ({ value: v as string, label: t(`mode.${v}`) })));
const languages = computed(() => [{ value: "", label: t("set.lang.system") }, ...langs.value.map((l) => ({ value: l.code, label: l.name }))]);
const language = computed({
  get: () => languages.value.find((o) => o.value === cfg.value.General.Language)?.value ?? "",
  set: (v) => (cfg.value.General.Language = v),
});
const zooms = [100, 110, 125].map((v) => ({ value: v, label: `${v}%` }));
const fonts = computed(() => (["default", "system", "custom"] as const).map((v) => ({ value: v, label: t(`set.font.${v}`) })));
const ownFont = ref(false);
const font = computed({
  get: () => {
    const f = cfg.value.General.FontFamily.trim();
    return ownFont.value ? "custom" : !f ? "default" : f === SYSTEM_FONT ? "system" : "custom";
  },
  set: (m) => {
    ownFont.value = m === "custom";
    cfg.value.General.FontFamily = m === "system" ? SYSTEM_FONT : "";
  },
});

// ---- live display: the tray and its own menu change it too
const live = computed(() => state.config!.Live);
const lines = computed(() => [
  { value: 0, label: t("set.live.line.app") },
  { value: 1, label: t("set.live.line.screen") },
]);

// ---- websites
const server = computed(() => {
  const i = props.info;
  if (!i) return t("set.srv.checking");
  if (i.webServerRunning) return t("set.srv.on");
  if (i.sandbox) return t("set.srv.testLong");
  return t(i.webError === "inUse" ? "set.srv.inUse" : i.webError === "reserved" ? "set.srv.reserved" : "set.srv.other");
});
const askServer = () =>
  run("server", async () => {
    const i = await api.info(true);
    emit("info", i);
    toast(t(i.webServerRunning ? "set.srv.toastOn" : "set.srv.toastOff"), i.webServerRunning ? "info" : "error");
  });

// ---- data
const [from, to] = [ref(today()), ref(today())];
untilToday(from, to);
const daily = ref(false);
const copyTable = () =>
  run("table", async () => {
    const [a, b] = [ymd(rangeOf("month", from.value).start), ymd(rangeOf("month", to.value).end)];
    if (a > b) return wrong(t("simple.set.badRange"));
    const text = await api.usageTable(a, b, daily.value);
    const n = text.split("\n").length - 1; // the first line is the header
    if (!n) return toast(t("common.noRecords"));
    await copyText(text);
    toast(tn("set.table.done", n));
  });
const backup = computed(() => backupLine(state.backup, cfg.value.Backup.IsEnabled));
const withOwn = (l: number[], own: number) => (l.includes(own) ? l : [...l, own].sort((a, b) => a - b));
const every = computed(() => withOwn([1, 7], cfg.value.Backup.EveryDays).map((n) => ({ value: n, label: everyText(n) })));
const keep = computed(() => withOwn([3, 7, 14, 30], cfg.value.Backup.KeepCount).map((n) => ({ value: n, label: tn("set.backup.copies", n) })));
/** False: cancelled. */
async function pickFolder() {
  const dir = await open({ directory: true, title: t("set.backup.pick"), defaultPath: cfg.value.Backup.Folder || undefined });
  if (typeof dir !== "string") return false;
  cfg.value.Backup.Folder = dir;
  return true;
}
const setBackup = (on: boolean) => run("folder", async () => (!on || cfg.value.Backup.Folder || (await pickFolder())) && (cfg.value.Backup.IsEnabled = on));
const backupNow = () =>
  run("backup", async () => {
    if (!cfg.value.Backup.Folder && !(await pickFolder())) return;
    await nextTick();
    await props.flush(); // the backend uses the saved settings
    const s = (state.backup = await api.backupNow());
    toast(t("set.backup.done", { size: fileSize(s.lastBytes ?? s.dbBytes) }));
  });

const FILES = [{ name: "JSON", extensions: ["json"] }];
const exportCats = () =>
  run("cats", async () => {
    const path = await save({ filters: FILES, defaultPath: "tai-categories.json" });
    if (!path) return;
    await api.exportCategories(path);
    toast(t("set.cats.exported"));
  });
const importCats = () =>
  run("cats", async () => {
    const path = await open({ filters: FILES, multiple: false });
    if (typeof path !== "string") return;
    await importCategoryFile(path);
  });
/** The editor of 2.x: rules by name, address and window title. */
const editing = shallowRef<{ kind: "app" | "web"; value: Category | WebCategory } | null>(null);
function pickCat(e: MouseEvent) {
  const items = (kind: "app" | "web", l: (Category | WebCategory)[]) => l.map((value) => ({ label: value.name, run: () => (editing.value = { kind, value }) }));
  openMenu(e, [
    { label: t("remind.kind.category"), off: !state.categories.length, sub: items("app", state.categories) },
    { label: t("remind.kind.siteCategory"), off: !state.webCategories.length, sub: items("web", state.webCategories) },
  ]);
}
const merging = shallowRef<App[] | null>(null);
const pickApp = () => run("merge", async () => (merging.value = (await api.allApps()).sort((a, b) => byName(displayName(a), displayName(b)))));
const choices = computed<Choice[]>(() => (merging.value ?? []).map((a) => ({ id: a.id, label: displayName(a), icon: a.iconFile })));
function merge(ids: Set<number>) {
  mergeReq.value = merging.value?.find((a) => ids.has(a.id)) ?? null;
  merging.value = null;
}
const openDir = () => run("dir", async () => props.info && api.openPath(props.info.dataDir));
const copyDir = () => run("dir", async () => props.info && copyText(props.info.dataDir).then(() => toast(t("set.dir.copied"))));

// ---- Tai itself
const oldStart = ref(false);
onMounted(async () => (oldStart.value = await api.legacyAutostart().catch(() => false)));
const stopOld = () =>
  run("old", async () => {
    const r = await api.legacyDisableAutostart();
    if (r === "off") oldStart.value = false;
    toast(t(r === "off" ? "legacy.autostartOff" : r === "declined" ? "legacy.autostartDeclined" : "legacy.autostartFailed"), r === "off" ? "info" : "error");
  });
const openLogs = () => run("dir", async () => props.info && api.openPath(`${props.info.dataDir.replace(/[\\/]+$/, "")}\\Log`));
const copyDiag = () => run("diag", async () => copyText(await api.diagnosticsText()).then(() => toast(t("set.diag.done"))));
</script>

<template>
  <div>
    <Group :title="t('simple.more.rec')">
      <Line :name="t(paused ? 'rec.off' : 'rec.on')" :text="t('simple.more.rec.d')"><Btn :width="100" @click="record">{{ t(paused ? "rec.start" : "rec.stop") }}</Btn></Line>
      <Line v-if="cfg.Behavior.IsSleepWatch" :name="t('set.awayAfter')" :text="t('set.awayAfter.d')"><Pick v-model="cfg.Behavior.AwayMinutes" :options="away" :label="t('set.awayAfter')" /></Line>
      <Line :name="t('set.dayStart')" :text="t('set.dayStart.d')"><Pick :model-value="dayStart" :options="hours" :label="t('set.dayStart')" @update:model-value="(h) => run('day', () => setDayStart(h))" /></Line>
      <Line :name="t('set.hideIgnored')" :text="t('set.hideIgnored.d')"><Toggle v-model="cfg.General.HideIgnoredInStats" :label="t('set.hideIgnored')" /></Line>
      <Line :name="t('set.clearIgnored')" :text="t(cfg.Behavior.IgnoreURLList.length ? 'set.clearIgnored.dBoth' : 'set.clearIgnored.d')">
        <Btn kind="danger" icon="Delete" :width="100" :disabled="!rules || !!busy" @click="clearIgnored">{{ t("set.clearIgnored.button") }}</Btn>
      </Line>
      <Line data-at="titles" :name="t('set.titles')" :text="t('set.titles.d')"><Toggle :model-value="cfg.Behavior.IsWindowTitleEnabled" :label="t('set.titles')" @update:model-value="setTitles" /></Line>
      <Line v-if="titles" :name="t('set.clearTitles')" :text="t('set.clearTitles.d')"><Btn kind="danger" icon="Delete" :width="100" :disabled="!!busy" @click="clearTitles">{{ t("common.clear") }}</Btn></Line>
      <Line data-at="timeline" :name="t('set.timeline')" :text="t('simple.more.timeline.d')"><Toggle :model-value="cfg.Behavior.IsTimelineEnabled" :label="t('set.timeline')" @update:model-value="setTimeline" /></Line>
      <Line v-if="hasTimeline" :name="t('set.clearTimeline')" :text="t('set.clearTimeline.d')"><Btn kind="danger" icon="Delete" :width="100" :disabled="!!busy" @click="clearTimeline">{{ t("common.clear") }}</Btn></Line>
    </Group>

    <Group :title="t('set.sec.sort')" data-at="sort">
      <Line :name="t('sort.title')" :text="t('set.sort.d')"><Btn :width="100" @click="openSort()">{{ t("sort.open") }}</Btn></Line>
      <Line :name="t('sort.auto')" :text="t('set.sort.auto.d')"><Toggle :model-value="autoSort" :label="t('sort.auto')" @update:model-value="setAutoSort" /></Line>
      <Line :name="t('resort.title')" :text="t('set.sort.all.d')"><Btn :width="100" @click="openResort">{{ t("sort.open") }}</Btn></Line>
      <Line v-for="b in batches" :key="b.id" :name="t(`sort.undo.${b.kind}`)" :text="batchFacts(b)"><Btn :width="100" @click="askUndo(b)">{{ t("common.undo") }}</Btn></Line>
    </Group>

    <Group :title="t('set.back')"><SettingsBackground v-model="cfg.Behavior.BackgroundApps" /></Group>

    <Group :title="t('set.mode')">
      <Line :name="t('set.mode')" :text="t('set.mode.d')"><Pick v-model="cfg.General.UiMode" :options="modes" :label="t('set.mode')" /></Line>
      <Line :name="t('set.lang')" :text="t('set.lang.d')"><Pick v-model="language" :options="languages" :label="t('set.lang')" /></Line>
      <Line :name="t('set.zoom')" :text="t('set.zoom.d')"><Pick v-model="cfg.General.UiZoom" :options="zooms" :label="t('set.zoom')" /></Line>
      <Line :name="t('set.font')" :text="t(font === 'custom' ? 'set.font.dCustom' : 'set.font.d')">
        <Box v-if="font === 'custom'" v-model="cfg.General.FontFamily" class="w" :max="64" :placeholder="t('set.font.placeholder')" />
        <Pick v-model="font" :options="fonts" :label="t('set.font')" />
      </Line>
      <Line :name="t('set.tray')" :text="t('simple.more.tray.d')"><Toggle v-model="cfg.General.ShowTrayIcon" :label="t('set.tray')" /></Line>
    </Group>

    <Group :title="t('set.sec.live')" data-at="live">
      <Line :name="t('set.live.strip')" :text="t('set.live.strip.d')"><Toggle :model-value="live.Strip" :label="t('set.live.strip')" @update:model-value="(v) => setLive({ Strip: v })" /></Line>
      <Line v-if="live.Strip" :name="t('set.live.line')"><Pick :model-value="live.ScreenLine ? 1 : 0" :options="lines" :label="t('set.live.line')" @pick="(v) => setLive({ ScreenLine: v === 1 })" /></Line>
      <Line :name="t('set.live.panel')" :text="t('set.live.panel.d')"><Toggle :model-value="live.Panel" :label="t('set.live.panel')" @update:model-value="(v) => setLive({ Panel: v })" /></Line>
      <Line v-if="live.Strip || live.Panel" :name="t('set.live.lock')" :text="t('set.live.lock.d')"><Toggle :model-value="live.Locked" :label="t('set.live.lock')" @update:model-value="(v) => setLive({ Locked: v })" /></Line>
    </Group>

    <Group :title="t('set.sec.reminders')" data-at="reminders"><SettingsReminders v-model="cfg.Reminders" :web-on="cfg.General.IsWebEnabled" /></Group>

    <Group :title="t('set.overlay')">
      <Texts v-model="cfg.Behavior.OverlayProcessList" fixed :name="t('set.overlay')" :text="t('set.overlay.d')" :placeholder="t('set.overlay.placeholder')" />
    </Group>
    <Group v-if="cfg.Behavior.IsWindowTitleEnabled" :title="t('set.noTitles')">
      <Texts v-model="cfg.Behavior.TitleIgnoreProcessList" :name="t('set.noTitles')" :text="t('set.noTitles.d')" :placeholder="t('set.noTitles.placeholder')" />
    </Group>

    <Group :title="t('set.sec.web')">
      <Line v-if="cfg.General.IsWebEnabled" :name="t('set.srv')" :text="server"><Btn :width="100" :disabled="!!busy" @click="askServer">{{ t("set.srv.refresh") }}</Btn></Line>
      <Line :name="t('set.urlWhite')" :text="t('set.urlWhite.d')"><Toggle v-model="cfg.Behavior.IsURLWhiteList" :label="t('set.urlWhite')" /></Line>
      <Texts v-if="cfg.Behavior.IsURLWhiteList" v-model="cfg.Behavior.URLWhiteList" urls :name="t('set.urlWhite.short')" :text="t('set.urlWhite.empty')" :placeholder="t('set.urlWhite.placeholder')" />
    </Group>

    <Group :title="t('set.table')">
      <div class="tb">
        <span class="gray">{{ t("simple.more.table.d") }}</span>
        <Months v-model:from="from" v-model:to="to"><Btn :width="80" :disabled="!!busy" @click="copyTable">{{ t("common.copy") }}</Btn></Months>
        <Toggle v-model="daily" class="dl" :text="t('set.table.daily')" />
      </div>
    </Group>

    <Group :title="t('set.sec.data')">
      <Line :name="t('set.backup')" :text="backup.text" :bad="backup.bad">
        <Btn :width="100" :disabled="!!busy || state.backup?.running" @click="backupNow">{{ t("set.backup.now") }}</Btn>
        <Toggle :model-value="cfg.Backup.IsEnabled" :label="t('set.backup')" @update:model-value="setBackup" />
      </Line>
      <Line v-if="cfg.Backup.Folder" :name="t('set.backup.to')" :text="cfg.Backup.Folder"><Btn :width="100" @click="run('folder', pickFolder)">{{ t("set.backup.change") }}</Btn></Line>
      <Line v-if="cfg.Backup.IsEnabled" :name="t('set.backup.often')" :text="tn('set.backup.often.d', cfg.Backup.KeepCount, { size: fileSize(state.backup?.lastBytes ?? state.backup?.dbBytes ?? 0) })">
        <Pick v-model="cfg.Backup.EveryDays" :options="every" :label="t('set.backup.often')" />
        <Pick v-model="cfg.Backup.KeepCount" :options="keep" :label="t('set.backup.often')" />
      </Line>
      <Line :name="t('legacy.title.manual')" :text="t('set.import.d')"><Btn :width="100" @click="openLegacyImport">{{ t("set.import.button") }}</Btn></Line>
      <Line :name="t('simple.more.merge')" :text="t('simple.more.merge.d')"><Btn :width="100" @click="pickApp">{{ t("simple.choose") }}</Btn></Line>
      <Line :name="t('catEdit.rules')" :text="t('simple.more.rules.d')"><Btn :width="100" :disabled="!state.categories.length && !state.webCategories.length" @click="pickCat">{{ t("simple.choose") }}</Btn></Line>
      <Line :name="t('set.cats')" :text="t('set.cats.d')">
        <Btn :width="80" :disabled="!!busy || (!state.categories.length && !state.webCategories.length)" @click="exportCats">{{ t("common.export") }}</Btn>
        <Btn :width="80" :disabled="!!busy" @click="importCats">{{ t("common.import") }}</Btn>
      </Line>
      <Line :name="t('set.dir')" :text="info?.dataDir">
        <Btn :width="80" @click="copyDir">{{ t("set.dir.copy") }}</Btn>
        <Btn :width="80" @click="openDir">{{ t("common.open") }}</Btn>
      </Line>
    </Group>

    <Group title="Tai">
      <Line v-if="oldStart" :name="t('set.oldAutostart')" :text="t('set.oldAutostart.d')" bad><Btn :width="100" :disabled="!!busy" @click="stopOld">{{ t("legacy.disable") }}</Btn></Line>
      <Line :name="t('set.updateOnStart')" :text="t('set.updateOnStart.d')">
        <Toggle :model-value="!!state.config?.General.CheckUpdateOnStart" :label="t('set.updateOnStart')" @update:model-value="(v) => run('update', () => setUpdateCheck(v))" />
      </Line>
      <Line :name="t('set.log')" :text="t('set.log.d')"><Btn :width="100" @click="openLogs">{{ t("set.log.open") }}</Btn></Line>
      <Line :name="t('set.diag')" :text="t('set.diag.d')"><Btn :width="100" :disabled="!!busy" @click="copyDiag">{{ t("set.diag.copy") }}</Btn></Line>
      <Line :name="t('set.quit')" :text="t('set.quit.d')"><Btn :width="100" @click="run('quit', api.quit)">{{ t("set.quit.button") }}</Btn></Line>
    </Group>

    <Teleport v-if="merging" to="#t1-pop">
      <Choose
        class="pick"
        one
        :title="t('simple.pick.app')"
        :placeholder="t('simple.search.app')"
        :items="choices"
        :find="(c, k) => c.label.toLowerCase().includes(k.toLowerCase())"
        @close="merging = null"
        @done="merge"
      />
    </Teleport>
    <CategoryEditor v-if="editing" :kind="editing.kind" :value="editing.value" @close="editing = null" />
  </div>
</template>

<style scoped>
.w {
  width: 160px;
}
.tb {
  padding: 20px;
}
.gray {
  color: #989ca1;
}
.tb > :nth-child(2) {
  margin: 10px 0;
}
.pick {
  position: fixed;
  z-index: 30;
  inset: 41px 11px 11px 81px;
}
</style>
