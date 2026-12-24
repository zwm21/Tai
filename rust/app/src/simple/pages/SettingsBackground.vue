<script setup lang="ts">
// 后台计时 (2.x): one row for each app, as in components/settings/BackgroundApps.vue.
import { computed, ref } from "vue";
import { t } from "../../i18n";
import { useBackground, type When } from "../../components/settings/background";
import { displayName } from "../../lib/actions";
import type { BackgroundApp } from "../../lib/api";
import { normText } from "../../lib/catalog";
import { fail } from "../../lib/store";
import { dur } from "../text";
import Btn from "../ui/Btn.vue";
import Choose, { type Choice } from "../ui/Choose.vue";
import IcoBtn from "../ui/IcoBtn.vue";
import Line from "../ui/Line.vue";
import Pick from "../ui/Pick.vue";

const rules = defineModel<BackgroundApp[]>({ required: true });
const { whens, nameOf, about, free, loadApps } = useBackground(rules, dur);
const picking = ref(false);
const choices = computed<Choice[]>(() => free.value.map((a) => ({ id: a.id, label: displayName(a), icon: a.iconFile })));
const pick = () => loadApps().then(() => (picking.value = true), fail);
function add(ids: Set<number>) {
  const a = free.value.find((a) => ids.has(a.id));
  picking.value = false;
  if (a) rules.value = [...rules.value, { Process: a.name, When: "sound" }];
}
const setWhen = (r: BackgroundApp, w: When) => (rules.value = rules.value.map((x) => (x.Process === r.Process ? { ...x, When: w } : x)));
const remove = (r: BackgroundApp) => (rules.value = rules.value.filter((x) => x.Process !== r.Process));
</script>

<template>
  <Line v-for="r in rules" :key="r.Process" :name="nameOf(r)" :text="about(r)">
    <Pick :model-value="r.When" :options="whens" :label="nameOf(r)" @update:model-value="(w) => setWhen(r, w)" />
    <IcoBtn icon="Delete" :size="12" :title="t('common.remove')" :aria-label="t('common.remove')" @click="remove(r)" />
  </Line>
  <Line :name="t('set.back.add')" :text="t('set.back.d')"><Btn icon="CalculatorAddition" :width="100" @click="pick">{{ t("common.add") }}</Btn></Line>
  <Teleport v-if="picking" to="#t1-pop">
    <Choose
      class="pick"
      one
      :title="t('set.back.add')"
      :placeholder="t('simple.search.app')"
      :items="choices"
      :find="(c, k) => normText(c.label).includes(normText(k))"
      @close="picking = false"
      @done="add"
    />
  </Teleport>
</template>

<style scoped>
.pick {
  position: fixed;
  z-index: 30;
  inset: 41px 11px 11px 81px;
}
</style>
