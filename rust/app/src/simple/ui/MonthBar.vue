<script setup lang="ts">
// The month control of the page of an app (DatePickerBar): the year in a drop-down, its months in a row.
import { ref } from "vue";
import { t } from "../../i18n";
import { today, ym } from "../../lib/time";
import Ico from "./Ico.vue";
import Names from "./Names.vue";
import Pop from "./Pop.vue";

/** Any day of the month. */
const month = defineModel<Date>({ required: true });
const open = ref(false);
const box = ref<HTMLElement>();
const years = () => Array.from({ length: today().getFullYear() - 2020 }, (_, i) => 2021 + i);
function set(d: Date) {
  if (d <= today() && ym(d) !== ym(month.value)) month.value = d;
}
function pickYear(y: string | number | null) {
  open.value = false;
  set(new Date(Number(y), 0, 1));
}
</script>

<template>
  <div data-c="DatePickerBar">
    <button ref="box" type="button" class="year" :class="{ open }" :title="t('simple.choose')" :aria-expanded="open" @click="open = !open">
      <Ico n="Calendar" class="ic" />{{ month.getFullYear() }}<Ico n="ChevronDown" :size="10" class="ar" />
    </button>
    <Pop v-model:open="open" :at="box" plain>
      <div class="in">
        <span>{{ t("simple.year") }}</span>
        <Names class="list" hide-bar :items="years()" :label="t('simple.year')" :model-value="month.getFullYear()" @update:model-value="pickYear" />
      </div>
    </Pop>
    <div class="mos">
      <button
        v-for="m in 12"
        :key="m"
        type="button"
        :class="{ on: m - 1 === month.getMonth() }"
        :disabled="new Date(month.getFullYear(), m - 1, 1) > today()"
        @click="set(new Date(month.getFullYear(), m - 1, 1))"
      >
        {{ m }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.t1 .year {
  display: flex;
  align-items: center;
  height: 41px;
  padding: 0 15px;
  border-radius: 12px;
  background: var(--o-bg);
  box-shadow: 2px 3.5px 1px rgb(216 210 210 / 0.1);
  font-size: 15px;
  transition: background 0.18s linear;
}
.t1 .year:hover:not(.open) {
  background: var(--o-hover);
}
.ic {
  margin-right: 5px;
  transition: color 0.18s linear;
}
.open .ic {
  color: var(--o-theme);
}
.ar {
  width: 25px;
  height: 25px;
  margin-left: 10px;
  transition: transform 0.18s linear;
}
.open .ar {
  transform: rotate(-180deg);
}
.in {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 10px;
}
.list {
  width: 45.6px;
  height: 120px;
  margin-top: 5px;
  text-align: center;
}
.mos {
  display: flex;
  width: 608px;
  margin-top: 20px;
  padding: 10px;
  border-radius: 10px;
  background: var(--o-bg);
}
.t1 .mos button {
  width: 45px;
  height: 45px;
  margin: 2px;
  border-radius: 50%;
  background: var(--o-month);
  color: var(--o-default);
  text-align: center;
  cursor: pointer;
  transition: background 0.18s cubic-bezier(0.32, 0, 0.67, 0), color 0.18s;
}
.t1 .mos button:hover {
  background: var(--o-hover);
  color: #ffffff;
}
.t1 .mos .on {
  background: var(--o-theme);
  color: #ffffff;
}
.t1 .mos button:disabled {
  background: transparent;
  color: #cccccc;
  cursor: default;
}
</style>
