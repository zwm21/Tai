// 按天, 按周, 按月 and 按年 of 统计 and of the detail pages: each has its own date, as in 1.x.
import { computed, reactive, toRef, watch, type Ref } from "vue";
import { dateText, hourNum, weekdays } from "../i18n/fmt";
import { addDays, dayKey, rangeOf, today, type Range } from "../lib/time";

/** 一天从几点开始 can make today the day before, while a page waits below the settings: no date of it may lie after today. */
export function untilToday(...dates: Ref<Date>[]) {
  watch(dayKey, () => dates.forEach((d) => d.value > today() && (d.value = today())), { flush: "sync" });
}

export function usePeriod() {
  /** `tab`: 0 day, 1 week, 2 month, 3 year. `week`: 0 this one, 1 the last one. */
  const at = reactive({ tab: 0, day: today(), week: 0, month: today(), year: today() });
  untilToday(toRef(at, "day"), toRef(at, "month"), toRef(at, "year"));
  const range = computed<Range>(() => {
    if (at.tab === 1) return rangeOf("week", addDays(today(), -7 * at.week));
    if (at.tab === 2) return rangeOf("month", at.month);
    return at.tab === 3 ? rangeOf("year", at.year) : rangeOf("day", at.day);
  });
  const step = computed(() => (["hour", "day", "day", "month"] as const)[at.tab]);
  /** Below the columns of a chart. */
  const names = computed<string[]>(() => {
    const { start, end } = range.value;
    if (at.tab === 1) return weekdays("short");
    if (at.tab === 3) return Array.from({ length: 12 }, (_, i) => dateText("date.m", new Date(start.getFullYear(), i, 1)));
    return at.tab ? Array.from({ length: end.getDate() }, (_, i) => String(i + 1)) : Array.from({ length: 24 }, (_, i) => String(hourNum(i)));
  });
  return { at, range, step, names };
}
export type Period = ReturnType<typeof usePeriod>;
