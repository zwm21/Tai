// The hour a day starts at (设置 › 行为 › 一天从几点开始). Every record reaches the pages in usage time: the time on the
// clock minus this hour. A day has the hours 0 to 23 in it, whatever the hour is, and the pages count in them. Only the
// functions of i18n/fmt.ts that write an hour turn it back into one on the clock (scripts/hours.test.mjs checks that).
import { ref } from "vue";

export const dayStart = ref(0);

const plusHours = (d: Date, n: number) => {
  const r = new Date(d);
  r.setHours(r.getHours() + n);
  return r;
};
/** The moment on the clock. */
export const clockTime = (usage: Date): Date => plusHours(usage, dayStart.value);
/** Now, in usage time. */
export const usageNow = (): Date => plusHours(new Date(), -dayStart.value);

/** The hour on the clock, for rules about the time of the day. */
export const clockHour = (h: number): number => (h + dayStart.value) % 24;
/** The hour on the clock at which a night is over: 5, or the start of the day when that is later. */
export const nightEnd = (): number => Math.max(5, dayStart.value);
/** The same hour in usage time. */
export const dawn = (): number => nightEnd() - dayStart.value;
/** 0 to 6 on the clock in usage time: one or two pieces of a day, the longer one first. */
export function nightHours(): [number, number][] {
  const n = dayStart.value;
  return ([[0, 6 - n], [24 - n, 24]] as [number, number][]).filter(([a, b]) => b > a).sort((p, q) => q[1] - q[0] - (p[1] - p[0]));
}
