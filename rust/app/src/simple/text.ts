// How 1.x writes durations and dates (Core/Librarys/Time.cs): what is left over is cut off, not rounded.
import { t } from "../i18n";
import { compareNames, dateText, hourNum, onDay } from "../i18n/fmt";
import { withDayStart } from "../lib/actions";
import { today, ymd } from "../lib/time";

/** 36分钟16秒, 1小时6分. With the same steps as 1.x, whose division by 60 now and then loses a second. */
export function dur(seconds: number): string {
  const s = Math.trunc(seconds);
  if (s < 60) return t("simple.dur.s", { s });
  const minutes = s / 60;
  const m = Math.trunc(minutes);
  if (minutes < 60) {
    const rest = Math.trunc((minutes - m) * 60);
    return rest > 0 ? t("simple.dur.ms", { m, s: rest }) : t("simple.dur.m", { m });
  }
  const hours = minutes / 60;
  const h = Math.trunc(hours);
  const rest = Math.trunc((hours - h) * 60);
  return rest > 0 ? t("simple.dur.hm", { h, m: rest }) : t("simple.dur.h", { h });
}
/** 3.41 of the figures on 统计; six minutes and less are 0. */
export const hoursText = (seconds: number) => (seconds / 3600 > 0.1 ? (seconds / 3600).toFixed(2) : "0");

export const dayText = (d: Date | string) => dateText("date.ymdPadded", d);
export const monthText = (d: Date | string) => dateText("date.ymPadded", d);
export const yearText = (d: Date | string) => dateText("date.y", d);
/** 今天 or the date. */
export const dayOrToday = (d: Date) => (ymd(d) === ymd(today()) ? t("date.today") : dayText(d));
/** 2026年12月24日 09点. `h` is counted from the start of the day, see i18n/fmt.ts. */
export const hourText = (day: string, h: number) =>
  t("simple.dateHour", { date: day, at: onDay(h, t("simple.hour", { h: String(hourNum(h)).padStart(2, "0") })) });
/** A question about days: first when they start, if not at midnight. */
export function askDays(q: string): string {
  const a = withDayStart("");
  return a ? t("common.sentences", { a, b: q }) : q;
}
/** Latin names come before Chinese ones, as .NET sorts them. */
export function byName(a: string, b: string): number {
  let i = 0;
  while (i < a.length && a[i].toLowerCase() === b[i]?.toLowerCase()) i++;
  const [x, y] = [a[i], b[i]].map((c) => /\p{Script=Han}/u.test(c ?? ""));
  return x !== y && a[i] && b[i] ? (x ? 1 : -1) : compareNames(a, b);
}
