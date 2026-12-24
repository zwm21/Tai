<script setup lang="ts">
// 提醒 (2.x): one row for each, as in components/settings/ReminderRules.vue.
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { api, dataGen, type Reminder, type ReminderInfo } from "../../lib/api";
import { kindLabel, openReminder } from "../../lib/reminders";
import { fail } from "../../lib/store";
import { confirm } from "../../lib/ui";
import { dur } from "../text";
import Btn from "../ui/Btn.vue";
import IcoBtn from "../ui/IcoBtn.vue";
import Line from "../ui/Line.vue";
import Toggle from "../ui/Toggle.vue";

const props = defineProps<{ webOn: boolean }>();
const rules = defineModel<Reminder[]>({ required: true });
const infos = ref(new Map<number, ReminderInfo>());
/** Windows shows no notifications. */
const blocked = ref(false);
async function load() {
  try {
    const s = await api.reminderState(rules.value);
    infos.value = new Map(s.rules.map((i) => [i.id, i]));
    blocked.value = s.blocked;
  } catch {
    // logged by the backend; the rows show the stored name
  }
}
// their categories and times: 重新整理全部 and 一天从几点开始 on the same page change them
watch(() => [rules.value.map((r) => r.Id).join(), dataGen.value], load, { immediate: true });
onMounted(() => window.addEventListener("focus", load));
onBeforeUnmount(() => window.removeEventListener("focus", load));
const nameOf = (r: Reminder) => infos.value.get(r.Id)?.name || r.Name;
function about(r: Reminder): string {
  const kind = kindLabel(r.Kind);
  const i = infos.value.get(r.Id);
  if (!i) return kind;
  if (i.missing) return t(`set.remind.missing.${r.Kind}`);
  if (i.ignored) return t("set.remind.ignored", { kind });
  if (!props.webOn && (r.Kind === "site" || r.Kind === "siteCategory")) return t("set.remind.webOff", { kind });
  return t(i.fired ? "set.remind.fired" : "set.remind.today", { kind, dur: dur(i.seconds) });
}
function edit(r: Reminder) {
  const i = infos.value.get(r.Id);
  openReminder({ kind: r.Kind, id: r.TargetId, name: nameOf(r), iconFile: i?.iconFile ?? "", color: i?.color }, true);
}
async function remove(r: Reminder) {
  if (await confirm(t("set.remind.delete"), t("set.remind.deleteAsk", { name: nameOf(r) }), { ok: t("common.delete"), danger: true })) rules.value = rules.value.filter((x) => x.Id !== r.Id);
}
</script>

<template>
  <Line v-if="blocked" bad :name="t('set.remind.blocked')" :text="t('set.remind.blocked.d')"><Btn :width="100" @click="api.openPath('ms-settings:notifications').catch(fail)">{{ t("set.remind.openWin") }}</Btn></Line>
  <Line v-for="r in rules" :key="r.Id" :name="nameOf(r)" :text="about(r)">
    <Btn :title="t('set.remind.edit')" :disabled="infos.get(r.Id)?.missing" @click="edit(r)">{{ t("set.remind.perDay", { n: r.Minutes }) }}</Btn>
    <Toggle v-model="r.Enabled" :label="nameOf(r)" />
    <IcoBtn icon="Delete" :size="12" :title="t('set.remind.delete')" :aria-label="t('set.remind.delete')" @click="remove(r)" />
  </Line>
  <Line :name="t('remind.title.add')"><Btn icon="CalculatorAddition" :width="100" @click="openReminder()">{{ t("common.add") }}</Btn></Line>
</template>
