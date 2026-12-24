<script setup lang="ts">
// The panel over the page to tick apps or websites (CategoryAppListPage, CategoryWebSiteListPage). `one`: a click is the choice.
import { computed, ref } from "vue";
import { t } from "../../i18n";
import Box from "./Box.vue";
import Btn from "./Btn.vue";
import IcoBtn from "./IcoBtn.vue";
import Option from "./Option.vue";
import Rows from "./Rows.vue";

export interface Choice { id: number; label: string; icon: string }
const props = defineProps<{ title: string; placeholder: string; items: Choice[]; ticked?: Iterable<number>; one?: boolean; find: (it: Choice, key: string) => boolean }>();
const emit = defineEmits<{ close: []; done: [Set<number>] }>();
const on = ref(new Set(props.ticked ?? []));
const key = ref("");
const shown = computed(() => (key.value ? props.items.filter((i) => props.find(i, key.value)) : props.items));
function hit(id: number) {
  if (props.one) return emit("done", new Set([id]));
  if (!on.value.delete(id)) on.value.add(id);
}
</script>

<template>
  <div class="o-choose">
    <div class="mask" />
    <div class="box" role="dialog" :aria-label="title">
      <div class="hd"><span>{{ title }}</span><IcoBtn icon="ChromeClose" :size="12" :aria-label="t('common.close')" @click="emit('close')" /></div>
      <Box v-model="key" class="key" :placeholder="placeholder" />
      <Rows class="all" :items="shown" :h="36">
        <template #default="{ it }"><Option :on="on.has(it.id)" :label="it.label" :icon="it.icon" @click="hit(it.id)" /></template>
      </Rows>
      <div class="ft"><Btn v-if="!one" :width="120" @click="emit('done', on)">{{ t("common.done") }}</Btn></div>
    </div>
  </div>
</template>

<style scoped>
.o-choose {
  position: absolute;
  z-index: 10;
  inset: 0;
}
.mask {
  position: absolute;
  inset: 0;
  background: #000000;
  opacity: 0.7;
}
.box {
  position: absolute;
  inset: 50px 50px auto;
  display: flex;
  flex-direction: column;
  max-height: calc(100% - 100px);
  border: 1px solid var(--o-pop-line);
  border-radius: 10px;
  background: var(--o-pop);
}
.hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex: none;
  height: 40px;
  padding: 0 10px;
}
.key {
  flex: none;
  margin: 10px;
}
.all {
  margin: 0 20px;
}
.ft {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  flex: none;
  height: 80px;
  padding-right: 10px;
}
</style>
