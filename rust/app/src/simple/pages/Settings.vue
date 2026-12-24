<script setup lang="ts">
// 设置 (Views/SettingPage). The first five tabs are those of 1.x; what only 2.x has is in 更多 (SettingsMore.vue).
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { lang, t } from "../../i18n";
import T from "../../i18n/T";
import LogoMark from "../../components/LogoMark.vue";
import { themeName } from "../../components/settings/names";
import { api, type AppInfo } from "../../lib/api";
import { withDayStart } from "../../lib/actions";
import { fail, state } from "../../lib/store";
import { rangeOf, today, ymd } from "../../lib/time";
import { checkNow, openUpdate } from "../../lib/update";
import { accent } from "../color";
import { useConfig } from "../config";
import { ask, done, wrong } from "../msg";
import { untilToday } from "../period";
import { askDays } from "../text";
import Btn from "../ui/Btn.vue";
import ColorPick from "../ui/ColorPick.vue";
import Group from "../ui/Group.vue";
import Line from "../ui/Line.vue";
import Months from "../ui/Months.vue";
import Pick from "../ui/Pick.vue";
import Tabs from "../ui/Tabs.vue";
import Texts from "../ui/Texts.vue";
import Toggle from "../ui/Toggle.vue";
import SettingsLinks from "./SettingsLinks.vue";
import SettingsMore from "./SettingsMore.vue";

const props = defineProps<{ hash?: string }>();
const { cfg, flush } = useConfig();
const root = ref<HTMLElement>();
const tab = ref(0);
const tabs = computed(() => [t("set.sec.general"), t("set.sec.links"), t("set.sec.behavior"), t("set.sec.data"), t("set.sec.about"), t("common.more")]);

/** From a notice: /settings#titles, /settings#web. */
async function jump() {
  const to = (props.hash ?? "").replace(/^#/, "");
  const at = ({ links: 1, behavior: 2, data: 3, about: 4, titles: 5, timeline: 5, sort: 5, reminders: 5, live: 5, web: 0 } as Record<string, number>)[to];
  if (at === undefined) return;
  tab.value = at;
  await nextTick();
  root.value?.querySelector(`[data-at="${to}"]`)?.scrollIntoView({ block: "center" });
}
onMounted(jump);
watch(() => props.hash, jump);

// ---- 常规
const num = (l: string[]) => l.map((label, value) => ({ value, label }));
const pages = computed(() => num([t("nav.overview"), t("nav.stats"), t("nav.data"), t("nav.categories")]));
const themes = computed(() => num([0, 1, 2].map(themeName)));
const count = (n: number) => num(Array.from({ length: n }, (_, i) => String(i + 1)));
/** 1.x went up to 20; what was chosen elsewhere stays. */
const more = computed(() => count(Math.max(20, cfg.value.General.IndexPageMoreNum + 1)));
const color = computed({ get: () => accent(cfg.value.General.ThemeColor, state.dark), set: (v) => (cfg.value.General.ThemeColor = v) });

// ---- 数据
const now = today();
const [delFrom, delTo, outFrom, outTo] = [ref(now), ref(now), ref(now), ref(now)];
untilToday(delFrom, delTo, outFrom, outTo);
const busy = ref(false);
/** First and last day; false when the months are the wrong way round. */
function span(from: Date, to: Date): [string, string] | false {
  const [a, b] = [ymd(rangeOf("month", from).start), ymd(rangeOf("month", to).end)];
  if (a <= b) return [a, b];
  wrong(t("simple.set.badRange"));
  return false;
}
async function clear() {
  const r = span(delFrom.value, delTo.value);
  if (!r || !(await ask(t("simple.set.delTitle"), askDays(t("simple.set.delAsk"))))) return;
  busy.value = true;
  try {
    await api.clearRange(...r);
    done(t("simple.set.delDone"));
  } catch (e) {
    fail(e);
  } finally {
    busy.value = false;
  }
}
async function write() {
  const r = span(outFrom.value, outTo.value);
  if (!r) return;
  const dir = await open({ directory: true, title: t("simple.set.outPick") }).catch(fail);
  if (typeof dir !== "string") return;
  busy.value = true;
  try {
    await api.exportData(dir, ...r);
    done(t("simple.set.outDone"));
  } catch (e) {
    fail(e);
  } finally {
    busy.value = false;
  }
}

// ---- 关于
const REPO = "https://github.com/woijfwefw/Tai";
const ISSUES = `${REPO}/issues`;
const info = ref<AppInfo | null>(null);
onMounted(() => void api.info(false).then((i) => (info.value = i), fail));
const checking = ref(false);
/** 下载并更新 is at work: its dialog has the progress and 重启并更新, so there is nothing to ask GitHub. */
const updating = computed(() => (state.updateJob && state.updateJob.phase !== "failed" && state.update ? state.updateJob : null));
const progress = computed(() => {
  const j = updating.value;
  if (!j) return "";
  return j.phase === "downloading" ? t("set.update.getting", { v: j.version, p: Math.floor((j.done / (j.total || 1)) * 100) }) : t("update.readyBar", { v: j.version });
});
async function check() {
  if (updating.value) return openUpdate(state.update!);
  checking.value = true;
  try {
    if (!(await checkNow())) done(t("set.update.latest"));
  } catch {
    wrong(t("set.update.failed")); // logged by the backend
  } finally {
    checking.value = false;
  }
}
const go = (url: string) => void api.openUrl(url).catch(fail);
/** How to install the browser extension. */
const guide = computed(() => `${REPO}/blob/master/${lang.value === "zh-CN" ? "README.zh-CN.md#2-%E5%90%AF%E7%94%A8%E7%BD%91%E7%AB%99%E7%BB%9F%E8%AE%A1%E5%8F%AF%E9%80%89" : "README.md#2-track-websites-optional"}`);
</script>

<template>
  <div ref="root" class="o-p">
    <div class="o-h1 h">{{ t("nav.settings") }}</div>
    <Tabs v-model="tab" :width="276" :items="tabs" />

    <div v-if="tab === 0" class="tab">
      <Group :title="t('simple.set.basic')">
        <Line :name="t('set.autostart')" :text="t('simple.set.autostart.d')"><Toggle v-model="cfg.General.IsStartatboot" :label="t('set.autostart')" /></Line>
        <Line :name="t('simple.set.startPage')" :text="t('simple.set.startPage.d')"><Pick v-model="cfg.General.StartPage" :options="pages" :label="t('simple.set.startPage')" /></Line>
        <Line :name="t('simple.set.show')" :text="t('simple.set.show.d')"><Toggle v-model="cfg.General.IsStartupShowMainWindow" :label="t('simple.set.show')" /></Line>
      </Group>
      <Group :title="t('set.sec.appearance')">
        <Line :name="t('simple.set.theme')" :text="t('simple.set.theme.d')"><Pick v-model="cfg.General.Theme" :options="themes" :label="t('simple.set.theme')" /></Line>
        <Line :name="t('simple.set.color')"><ColorPick v-model="color" /></Line>
        <Line :name="t('simple.set.size')" :text="t('simple.set.size.d')"><Toggle v-model="cfg.General.IsSaveWindowSize" :label="t('simple.set.size')" /></Line>
      </Group>
      <Group :title="t('simple.set.home')">
        <Line :name="t('simple.set.frequent')"><Pick v-model="cfg.General.IndexPageFrequentUseNum" :options="count(10)" :label="t('simple.set.frequent')" /></Line>
        <Line :name="t('simple.set.more')"><Pick v-model="cfg.General.IndexPageMoreNum" :options="more" :label="t('simple.set.more')" /></Line>
      </Group>
      <Group :title="t('simple.set.functions')" data-at="web">
        <Line :name="t('simple.set.web')" :text="t('simple.set.web.d')"><Toggle v-model="cfg.General.IsWebEnabled" :label="t('simple.set.web')" /></Line>
      </Group>
    </div>

    <SettingsLinks v-else-if="tab === 1" v-model="cfg.Links" class="tab" />

    <div v-else-if="tab === 2" class="tab">
      <Group :title="t('simple.set.prefs')">
        <Line :name="t('simple.set.sleep')" :text="t('simple.set.sleep.d')"><Toggle v-model="cfg.Behavior.IsSleepWatch" :label="t('simple.set.sleep')" /></Line>
      </Group>
      <Group :title="t('set.ignoreApp')">
        <Texts v-model="cfg.Behavior.IgnoreProcessList" :name="t('set.ignoreApp')" :text="t('simple.set.match')" :placeholder="t('simple.set.match.ph')" />
      </Group>
      <Group :title="t('simple.set.ignoreUrl')">
        <Texts v-model="cfg.Behavior.IgnoreURLList" urls :name="t('simple.set.ignoreUrl')" :text="t('simple.set.ignoreUrl.d')" :placeholder="t('simple.set.ignoreUrl.ph')" />
      </Group>
      <Group :title="t('simple.set.white')">
        <Line :name="t('simple.set.white')" :text="t('simple.set.white.d')"><Toggle v-model="cfg.Behavior.IsWhiteList" :label="t('simple.set.white')" /></Line>
        <Texts v-model="cfg.Behavior.ProcessWhiteList" :name="t('simple.set.white')" :text="t('simple.set.match')" :placeholder="t('simple.set.match.ph')" />
      </Group>
    </div>

    <div v-else-if="tab === 3" class="tab">
      <Group :title="t('simple.set.del')" bad tight>
        <div class="mo">
          <Months v-model:from="delFrom" v-model:to="delTo"><Btn kind="danger" icon="Delete" :width="80" :disabled="busy" :title="t('simple.set.delTip')" @click="clear">{{ t("simple.set.delRun") }}</Btn></Months>
        </div>
      </Group>
      <Group :title="t('set.export')">
        <div class="mo out">
          <span>{{ withDayStart(t("simple.set.outAs")) }}</span>
          <Months v-model:from="outFrom" v-model:to="outTo"><Btn icon="Share" :width="80" :disabled="busy" @click="write">{{ t("common.export") }}</Btn></Months>
        </div>
      </Group>
    </div>

    <div v-else-if="tab === 4" class="tab about">
      <LogoMark :size="25" />
      <div class="o-row v">
        <span>{{ t("simple.set.version", { v: info?.version ?? "" }) }}</span>
        <Btn v-show="!checking" class="up" icon="SetlockScreen" :width="120" @click="check">{{ t(updating ? "set.update.notes" : "set.update") }}</Btn>
        <span v-if="progress" class="job">{{ progress }}</span>
      </div>
      <div class="p1"><a href="#" @click.prevent="go(guide)">{{ t("simple.set.guide") }}</a></div>
      <div class="p2"><T k="simple.set.source"><template #link><a href="#" @click.prevent="go(REPO)">{{ REPO }}</a></template></T></div>
      <div class="p3"><T k="simple.set.talk"><template #link><a href="#" @click.prevent="go(ISSUES)">{{ ISSUES }}</a></template></T></div>
      <div class="p4">{{ t("simple.set.credits") }}</div>
      <div class="p3 gray">{{ t("simple.set.emoji") }}</div>
    </div>

    <SettingsMore v-else v-model="cfg" class="tab" :flush="flush" :info="info" @info="info = $event" />
  </div>
</template>

<style scoped>
.h {
  margin: 5px 0 20px;
}
.tab {
  display: flex; /* margins add up in 1.x */
  flex-direction: column;
  margin-top: 17px;
}
.mo {
  padding: 30px 20px 20px;
}
.out {
  padding-top: 20px;
}
.out > span {
  display: block;
  margin-bottom: 10px;
  color: #989ca1;
}
.about {
  align-items: flex-start;
  height: 255px;
  padding: 20px;
  border-radius: 6px;
  background: var(--o-panel);
}
.v {
  height: 35px;
  margin-top: 10px;
}
.up {
  margin-left: 20px;
}
.job {
  margin-left: 10px;
  color: var(--o-sub);
}
.p1 {
  margin-top: 30px;
}
.p2 {
  margin-top: 15px;
}
.p3 {
  margin-top: 5px;
}
.p4 {
  margin-top: 10px;
}
.gray {
  color: gray;
}
.t1 a {
  color: #0066cc;
  text-decoration: underline;
  cursor: pointer;
}
.t1 a:hover {
  color: #ff0000;
}
</style>
