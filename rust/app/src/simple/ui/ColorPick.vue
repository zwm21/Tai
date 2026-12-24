<script setup lang="ts">
import { computed, ref } from "vue";
import { t } from "../../i18n";
import Btn from "./Btn.vue";
import Pop from "./Pop.vue";

const color = defineModel<string>({ required: true });
const COLORS = ["#00FFAB", "#017aff", "#6c47ff", "#39c0c8", "#f96300", "#f34971", "#ff9382", "#f5c900", "#cdad7a", "#aabb5d", "#000000", "#2B20D9"];
const open = ref(false);
const box = ref<HTMLElement>();
const more = ref<HTMLInputElement>();
const six = computed(() => (/^#[0-9a-f]{6}$/i.test(color.value) ? color.value : "#000000"));
function pick(c: string) {
  color.value = c;
  open.value = false;
}
</script>

<template>
  <button ref="box" type="button" class="o-color" data-c="ColorSelect" :aria-label="t('simple.color.pick')" @click="open = !open">
    <i :style="{ background: color }" />
    <Pop v-model:open="open" :at="box" :dx="2.6" :dy="-1.5" grey>
      <div class="in">
        <span>{{ t("simple.color.pick") }}</span>
        <div class="all">
          <button v-for="c in COLORS" :key="c" type="button" :class="{ on: c === color }" :aria-label="c" @click="pick(c)"><i :style="{ background: c }" /></button>
        </div>
        <Btn class="own" :width="120" @click="more?.showPicker()">{{ t("simple.color.own") }}</Btn>
        <input ref="more" type="color" tabindex="-1" aria-hidden="true" :value="six" @change="pick(($event.target as HTMLInputElement).value)" />
      </div>
    </Pop>
  </button>
</template>

<style scoped>
.t1 .o-color {
  display: grid;
  place-items: center;
  flex: none;
  width: 38px;
  height: 38px;
  border: 2px solid #f7f8fa;
  border-radius: 6px;
}
.t1 .o-color:hover {
  background: var(--o-hover);
}
.o-color i {
  width: 28px;
  height: 28px;
  border-radius: 4px;
}
.in {
  position: relative;
  width: 273px;
  padding: 10px;
}
.all {
  display: flex;
  flex-wrap: wrap;
  margin-top: 10px;
}
.t1 .all button {
  display: grid;
  place-items: center;
  width: 35px;
  height: 35px;
  border: 2px solid transparent;
  border-radius: 6px;
  background: #ffffff padding-box;
}
.t1 .all button:hover {
  background-color: #e8e6ff;
}
.t1 .all .on {
  border-color: var(--o-theme);
}
.all i {
  width: 25px;
  height: 25px;
  border-radius: 4px;
}
.own {
  margin-left: auto;
}
input {
  position: absolute;
  right: 10px;
  bottom: 10px;
  width: 1px;
  height: 1px;
  padding: 0;
  border: 0;
  opacity: 0;
  pointer-events: none;
}
</style>
