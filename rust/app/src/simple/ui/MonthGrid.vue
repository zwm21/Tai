<script setup lang="ts">
// The days of a month (Charts, type Month): the longer the time, the stronger the colour.
import { computed } from "vue";
import { t } from "../../i18n";
import { weekdays } from "../../i18n/fmt";
import { addDays, sameDay, today, ymd } from "../../lib/time";
import { dayText, dur } from "../text";
import { roundMax } from "./measure";

/** `days`: seconds by yyyy-MM-dd. */
const props = defineProps<{ month: Date; days: Map<string, number> }>();
const max = computed(() => roundMax(props.days.values()));
const cells = computed(() => {
  const first = new Date(props.month.getFullYear(), props.month.getMonth(), 1);
  const lead = (first.getDay() + 6) % 7;
  const count = new Date(first.getFullYear(), first.getMonth() + 1, 0).getDate();
  return Array.from({ length: count }, (_, i) => {
    const d = addDays(first, i);
    const [v, now] = [props.days.get(ymd(d)) ?? 0, sameDay(d, today())];
    const text = `${dayText(d)} ${v ? dur(v) : t("simple.noRecord")}`;
    return { col: ((lead + i) % 7) + 1, row: Math.floor((lead + i) / 7) + 1, now, size: v ? Math.max(8, (v / max.value) * 20) : 0, tip: now ? t("simple.nowDay", { text }) : text };
  });
});
</script>

<template>
  <div class="o-month" data-c="Charts">
    <div class="wk"><span v-for="(w, i) in weekdays('narrow')" :key="i">{{ w }}</span></div>
    <div class="ds">
      <span v-for="(c, i) in cells" :key="i" :class="{ now: c.now, has: c.size }" :title="c.tip" :style="{ gridColumn: c.col, gridRow: c.row }"
        ><i v-if="c.size" :style="{ width: `${c.size}px`, height: `${c.size}px` }"
      /></span>
    </div>
  </div>
</template>

<style scoped>
.o-month {
  width: 210px;
}
.wk {
  display: grid;
  grid-template-columns: repeat(7, 30px);
  margin-bottom: 10px;
  font-size: 14px;
  text-align: center;
}
.ds {
  display: grid;
  grid-template-columns: repeat(7, 30px);
  justify-items: center;
}
.ds span {
  position: relative;
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  margin: 5px;
  overflow: hidden;
  border-radius: 4px;
  background: var(--o-day);
}
/* 1.x draws a day with a time over the empty one */
.ds .has {
  background: linear-gradient(var(--o-day), var(--o-day)), var(--o-day);
}
.now::after {
  content: "";
  position: absolute;
  inset: 0;
  border: 1px solid var(--o-theme);
  border-radius: 4px;
}
i {
  background: linear-gradient(105deg, transparent -200%, var(--o-theme) 200%);
  filter: blur(7px);
}
</style>
