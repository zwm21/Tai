<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { t } from "../../i18n";
import type { Link } from "../../lib/api";
import { openMenu } from "../msg";
import Box from "../ui/Box.vue";
import Btn from "../ui/Btn.vue";
import Fold from "../ui/Fold.vue";
import Line from "../ui/Line.vue";
import Names from "../ui/Names.vue";

const props = defineProps<{ link: Link; others: Link[] }>();
const emit = defineEmits<{ remove: [] }>();
const link = computed(() => props.link);
const name = ref(props.link.Name);
watch(
  () => props.link.Name,
  (n) => (name.value = n),
);
const bad = computed(() => {
  if (!name.value.trim()) return t("simple.set.empty", { name: t("catEdit.name") });
  return props.others.some((l) => l.Name === name.value.trim()) ? t("simple.set.has", { name: t("catEdit.name") }) : "";
});
/** The name counts once the box is left; a bad one goes back to what it was. */
function keep() {
  if (bad.value) name.value = props.link.Name;
  else link.value.Name = name.value = name.value.trim();
}
const draft = ref("");
const error = ref("");
watch(draft, () => (error.value = ""));
async function add() {
  const v = draft.value.trim();
  if (v && ![props.link, ...props.others].some((l) => l.ProcessList.includes(v))) {
    link.value.ProcessList.push(v);
    draft.value = "";
    return;
  }
  error.value = "";
  await nextTick();
  error.value = t(v ? "simple.set.has" : "simple.set.empty", { name: t("simple.link.apps") });
}
const menu = (e: MouseEvent, v: string | number) => openMenu(e, [{ label: t("common.remove"), run: () => (link.value.ProcessList = link.value.ProcessList.filter((x) => x !== v)) }]);
</script>

<template>
  <Fold class="o-link" :title="link.Name">
    <Line :name="t('catEdit.name')" :text="t('simple.link.name.d')"><Box v-model="name" class="nm" :placeholder="t('catEdit.name')" :error="bad" @blur="keep" @enter="keep" /></Line>
    <Line :name="t('simple.link.apps')" :text="t('simple.link.apps.d')" />
    <Names v-if="link.ProcessList.length" class="all" :items="link.ProcessList" :label="t('simple.link.apps')" @menu="menu" />
    <div class="ad">
      <Box v-model="draft" class="in" :placeholder="t('simple.link.apps')" :error="error" @enter="add" />
      <Btn :width="108" @click="add">{{ t("common.add") }}</Btn>
    </div>
    <Btn class="del" kind="danger" icon="Delete" :width="80" @click="emit('remove')">{{ t("simple.link.delete") }}</Btn>
  </Fold>
</template>

<style scoped>
.o-link {
  margin-bottom: 20px;
}
.nm {
  width: 125px;
}
.all {
  margin: 0 15px 10px;
}
.ad {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 10px 15px;
}
.in {
  flex: 1;
}
.del {
  margin: 20px auto 10px;
}
</style>
