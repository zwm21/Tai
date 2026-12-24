// 屏幕时间 by category (#441): the bars of one day (24 hours) or of a range (days, weeks or months) and their layers.
import { t as tx, tn } from "../../i18n";
import { dateRange, dateText, hourNum, wd } from "../../i18n/fmt";
import type { CatalogKind, CategoryBucket } from "../../lib/api";
import { catInfos, catOfId, knownCats } from "../../lib/categories";
import { cssColor, hourRange, parseRgb } from "../../lib/charts";
import { state } from "../../lib/store";
import { dur, parseYmd } from "../../lib/time";
import { INK, isAchromatic, mix } from "../categories/draw";
import { sum, weekStartOf } from "./data";

export type CatUnit = "hour" | "day" | "week" | "month";
/** One bar: its first and last day, and seconds by category (0 = 未分类, also deleted categories). */
export interface CatSlot {
  s: string;
  e: string;
  total: number;
  by: Map<number, number>;
}
export interface CatLayer {
  /** category id, 0 = 未分类, REST = 其余 N 类 */
  id: number;
  ids: number[];
  total: number;
}
export const REST = -1;
/** With 其余, 未分类 and the day before these are the 8 rows a tooltip has. */
const NAMED = 5;

/** What one bar stands for in a range of `n` days, so that the bars stay wide enough to point at. */
export const unitFor = (n: number): CatUnit => (n <= 120 ? "day" : n <= 731 ? "week" : "month");

/** Hourly or daily buckets → bars. */
export function foldSlots(buckets: CategoryBucket[], unit: CatUnit, known: Set<number>): CatSlot[] {
  const out = new Map<string, CatSlot>();
  for (const b of buckets) {
    const day = b.time.slice(0, 10);
    const key = unit === "hour" ? b.time : unit === "day" ? day : unit === "week" ? weekStartOf(day) : day.slice(0, 7);
    let slot = out.get(key);
    if (!slot) out.set(key, (slot = { s: day, e: day, total: 0, by: new Map() }));
    slot.e = day;
    for (const [id, v] of b.values) {
      if (v <= 0) continue;
      const k = catOfId(id, known);
      slot.by.set(k, (slot.by.get(k) ?? 0) + v);
      slot.total += v;
    }
  }
  // two apps can have the same minutes (another computer's data, old linked apps): an hour stays an hour, like everywhere
  if (unit === "hour")
    for (const s of out.values()) {
      if (s.total <= 3600) continue;
      for (const [k, v] of s.by) s.by.set(k, (v * 3600) / s.total);
      s.total = 3600;
    }
  return [...out.values()];
}

/** Bottom to top: the categories, most time first; the smallest as one layer when there are too many; 未分类. */
export function layersOf(slots: CatSlot[]): CatLayer[] {
  const tot = new Map<number, number>();
  for (const s of slots) for (const [k, v] of s.by) tot.set(k, (tot.get(k) ?? 0) + v);
  const one = (id: number): CatLayer => ({ id, ids: [id], total: tot.get(id)! });
  const named = [...tot.keys()].filter((k) => k !== 0).sort((a, b) => tot.get(b)! - tot.get(a)! || a - b);
  const keep = named.length > NAMED + 1 ? named.slice(0, NAMED) : named;
  const rest = named.slice(keep.length);
  return [...keep.map(one), ...(rest.length ? [{ id: REST, ids: rest, total: sum(rest.map((k) => tot.get(k)!)) }] : []), ...(tot.has(0) ? [one(0)] : [])];
}
export const layerAt = (l: CatLayer, s: CatSlot | undefined) => sum(l.ids.map((k) => s?.by.get(k) ?? 0));

export interface CatBars {
  unit: CatUnit;
  slots: CatSlot[];
  layers: (CatLayer & { name: string; color: string; values: number[] })[];
  labels: string[];
  /** Weekends, when a bar is a day. */
  shade: number[];
}
/** Everything ScreenChart needs for the buckets of a range. */
export function catBars(kind: CatalogKind, buckets: CategoryBucket[], unit: CatUnit): CatBars {
  const slots = foldSlots(buckets, unit, knownCats(kind));
  const ls = layersOf(slots);
  const infos = new Map(catInfos(kind).map((c) => [c.id, c]));
  const colorOf = (id: number) => (id < 0 ? "var(--chart-other)" : infos.get(id)!.color);
  // Black, white and grey categories: shades of the ink, darker ones darker, away from the greys of 其余 and 未分类.
  const level = (id: number) => parseRgb(cssColor(colorOf(id)))[0] * (state.dark ? -1 : 1);
  const grey = ls.map((l) => l.id).filter((id) => id > 0 && isAchromatic(colorOf(id))).sort((a, b) => level(a) - level(b));
  const greys = new Map(grey.map((id, i) => [id, mix(INK, 100 - (30 * i) / Math.max(1, grey.length - 1))]));
  const weekday = (day: string) => parseYmd(day).getDay();
  // ≤ 7 days that do not repeat a weekday: label them 一 … 日
  const names = slots.length <= 7 && new Set(slots.map((q) => wd(weekday(q.s), "short"))).size === slots.length;
  const label = (day: string, i: number) =>
    unit === "hour" ? String(hourNum(i)) : unit === "month" ? dateText("date.m", day) : dateText(unit === "day" && names ? "date.axisDay" : "date.mdNum", day);
  return {
    unit,
    slots,
    layers: ls.map((l) => ({
      ...l,
      name: l.id === REST ? tn("cats.otherCats", l.ids.length) : (infos.get(l.id)?.name ?? tx("cat.uncategorized")),
      color: greys.get(l.id) ?? (l.id > 0 ? mix(colorOf(l.id), 85) : colorOf(l.id)),
      values: slots.map((q) => layerAt(l, q)),
    })),
    labels: slots.map((q, i) => label(q.s, i)),
    shade: unit === "day" ? slots.flatMap((q, i) => (weekday(q.s) % 6 ? [] : [i])) : [],
  };
}
/** What bar `i` stands for: 14:00–15:00 · 12月24日 周四 · 12/21–12/27 · 2026年12月. */
export function slotTitle(b: CatBars, i: number): string {
  const { s, e } = b.slots[i];
  if (b.unit === "hour") return hourRange(i);
  return b.unit === "month" ? dateText("date.ym", s) : s === e ? dateText("date.mdw", s) : dateRange(s, e, "long");
}
/** The parts of bar `i` for its tooltip, most first; `room` = rows at most. */
export function slotRows(b: CatBars, i: number, room: number): { color: string; name: string; value: string }[] {
  const parts = b.layers.map((l) => ({ rest: l.id === REST, color: l.color, name: l.name, v: l.values[i], n: l.ids.length })).filter((x) => x.v > 0).sort((x, y) => y.v - x.v);
  if (parts.length > room) {
    // one 其余 row, also when the bar has one of its own
    parts.sort((x, y) => Number(x.rest) - Number(y.rest));
    const rest = parts.splice(room - 1);
    parts.push({ color: "var(--chart-other)", name: tn("cats.otherCats", sum(rest.map((x) => x.n))), v: sum(rest.map((x) => x.v)), n: 0, rest: true });
  }
  return parts.map((x) => ({ color: x.color, name: x.name, value: dur(x.v, true) }));
}
