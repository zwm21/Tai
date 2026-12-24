<script setup lang="ts">
// 关联: apps whose time counts together. A group folds; the last button makes a new one.
import { ref, watch } from "vue";
import { t } from "../../i18n";
import type { Link } from "../../lib/api";
import Btn from "../ui/Btn.vue";
import SettingsLink from "./SettingsLink.vue";

const links = defineModel<Link[]>({ required: true });
let ids = 0;
/** What belongs to a group on the screen: it stays with it when another one is removed. */
const keys = ref(links.value.map(() => ++ids));
watch(
  () => links.value.length,
  (n) => {
    if (n !== keys.value.length) keys.value = links.value.map(() => ++ids);
  },
  { flush: "sync" },
);
function add() {
  keys.value.push(++ids);
  links.value.push({ Name: t("simple.link.new"), ProcessList: [] });
}
function remove(i: number) {
  keys.value.splice(i, 1);
  links.value.splice(i, 1);
}
</script>

<template>
  <div class="o-links">
    <SettingsLink v-for="(l, i) in links" :key="keys[i]" :link="l" :others="links.filter((x) => x !== l)" @remove="remove(i)" />
    <Btn class="new" icon="CalculatorAddition" :width="150" @click="add">{{ t("simple.link.add") }}</Btn>
  </div>
</template>

<style scoped>
.o-links {
  margin-bottom: 10px;
}
.new {
  margin: 0 auto;
}
</style>
