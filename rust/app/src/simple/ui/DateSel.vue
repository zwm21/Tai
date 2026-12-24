<script setup lang="ts">
// The date control of 1.x (DateSelect): arrows on both sides, a calendar below.
import { computed, ref, watch } from "vue";
import { t } from "../../i18n";
import { dateText, weekdays } from "../../i18n/fmt";
import { addDays, addMonths, sameDay, today } from "../../lib/time";
import { dayOrToday, monthText, yearText } from "../text";
import Btn from "./Btn.vue";
import Ico from "./Ico.vue";
import IcoBtn from "./IcoBtn.vue";
import Pop from "./Pop.vue";

const props = withDefaults(defineProps<{ type?: "day" | "month" | "year" }>(), { type: "day" });
const date = defineModel<Date>({ required: true });
const open = ref(false);
const box = ref<HTMLElement>();
const year = ref(0);
const month = ref(0);
/** The day of the month that is marked; none after another month was opened. */
const day = ref<number | null>(null);
function show(d: Date) {
  [year.value, month.value, day.value] = [d.getFullYear(), d.getMonth(), d.getDate()];
}
watch(date, show, { immediate: true });
const text = computed(() => (props.type === "year" ? yearText(date.value) : props.type === "month" ? monthText(date.value) : dayOrToday(date.value)));

function go(n: number) {
  const d = new Date(year.value, month.value, day.value ?? 1);
  const to = props.type === "day" ? addDays(d, n) : addMonths(d, props.type === "month" ? n : n * 12);
  if (to.getFullYear() < 2020 || to > today()) return;
  date.value = to;
}
function turn(y: number, m: number) {
  if (y < 2020 || y > today().getFullYear() || m < 0 || m > 11) return;
  [year.value, month.value] = [y, m];
  const d = date.value;
  day.value = d.getFullYear() === y && d.getMonth() === m ? d.getDate() : null;
}
const days = computed(() => {
  const first = new Date(year.value, month.value, 1);
  const lead = (first.getDay() + 6) % 7;
  const count = new Date(year.value, month.value + 1, 0).getDate();
  return Array.from({ length: lead + count }, (_, i) => {
    const d = addDays(first, i - lead);
    return { n: d.getDate(), old: i < lead, off: i < lead || d > today(), now: sameDay(d, today()) };
  });
});
function done() {
  open.value = false;
  date.value = new Date(year.value, month.value, day.value ?? 1);
}
function toggle() {
  if (!open.value) show(date.value);
  open.value = !open.value;
}
</script>

<template>
  <div class="o-date" data-c="DateSelect">
    <IcoBtn icon="ChevronLeft" :size="12" class="prev" :aria-label="t('period.goPrev')" @click="go(-1)" />
    <button ref="box" type="button" class="box" :aria-expanded="open" @click="toggle"><Ico n="Calendar" class="ic" />{{ text }}</button>
    <IcoBtn icon="ChevronRight" :size="12" class="next" :aria-label="t('period.goNext')" @click="go(1)" />
    <Pop v-model:open="open" :at="box" grey>
      <div class="cal">
        <div class="hd">
          <IcoBtn icon="ChevronLeft" :size="12" :aria-label="t('period.goPrev')" @click="turn(year - 1, month)" />
          <span class="y">{{ t("date.ySp", { y: year }) }}</span>
          <IcoBtn icon="ChevronRight" :size="12" :aria-label="t('period.goNext')" @click="turn(year + 1, month)" />
          <template v-if="type !== 'year'">
            <IcoBtn icon="ChevronLeft" :size="12" :aria-label="t('period.goPrev')" @click="turn(year, month - 1)" />
            <span class="m">{{ dateText("date.mSp", new Date(year, month, 1)) }}</span>
            <IcoBtn icon="ChevronRight" :size="12" :aria-label="t('period.goNext')" @click="turn(year, month + 1)" />
          </template>
        </div>
        <template v-if="type === 'day'">
          <div class="wk"><span v-for="(w, i) in weekdays('narrow')" :key="i">{{ w }}</span></div>
          <div class="ds">
            <button v-for="(d, i) in days" :key="i" type="button" :class="{ off: d.off, now: d.now, on: !d.old && d.n === day }" :disabled="d.off" @click="day = d.n">{{ d.n }}</button>
          </div>
        </template>
        <Btn class="ok" :width="100" @click="done">{{ t("simple.confirm") }}</Btn>
      </div>
    </Pop>
  </div>
</template>

<style scoped>
.o-date {
  display: flex;
  align-items: center;
  width: max-content;
}
.prev {
  margin-right: 5px;
}
.next {
  margin-left: 5px;
}
.t1 .box {
  display: flex;
  align-items: center;
  height: 38px;
  padding: 0 18px;
  border-radius: 5px;
  background: var(--o-bg);
  box-shadow: 2px 3.5px 1px rgb(216 210 210 / 0.1);
  white-space: nowrap;
}
.o-date:hover .box {
  background: var(--o-hover);
}
.o-date:hover .ic {
  color: var(--o-theme);
}
.ic {
  margin-right: 5px;
}
.cal {
  padding: 10px;
}
.hd {
  display: flex;
  align-items: center;
  height: 40px;
}
.y,
.m {
  flex: none;
  min-width: 50px;
  margin: 0 5px;
  text-align: center;
  white-space: nowrap;
}
.m {
  min-width: 30px;
}
.wk {
  display: flex;
  width: 250px;
  height: 26.46px;
  margin-top: 15px;
  border-bottom: 0.5px solid var(--o-split);
  color: var(--o-sub);
}
.wk span {
  width: 35px;
  text-align: center;
}
.ds {
  display: flex;
  flex-wrap: wrap;
  width: 250px;
  margin-top: 10px;
}
.t1 .ds button {
  width: 35px;
  height: 35px;
  border: 2px solid transparent;
  border-radius: 6px;
  background: transparent padding-box;
  text-align: center;
}
.t1 .ds .now {
  background-color: rgb(from var(--o-theme) r g b / 0.1);
  color: var(--o-theme);
}
.t1 .ds button:not(:disabled):hover {
  background-color: var(--o-hover);
}
.t1 .ds .off {
  color: var(--o-off);
}
.t1 .ds .on:not(.off) {
  background-color: var(--o-theme);
  color: #ffffff;
}
.ok {
  margin: 10px 0 0 auto;
}
</style>
