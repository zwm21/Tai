// "平时" per category for the 分类 card (design/13-header-insights.md §9.4.4). Category ids are raw (the card merges
// unknown ids into 未分类). No new Rust query: api.categoryTotals over the baseline windows + cached day hours.
//
//   day        the 28 days before the period, ÷ the recorded days among them
//   live day   the same × the mean share of a recorded base day already behind us at this time of day (A's soFar cut)
//   week       the 4 weeks before, each cut to the same weekday and hour (live) or whole (finished), ÷ weeks with data
//   range      the 4 equal windows before (≤ 28 days) or the previous equal range, whole, ÷ windows with data
import { api, type CategoryTotal } from "../../lib/api";
import { usageNow } from "../../lib/dayStart";
import { checkStatsKey, dayHours, registerCacheClear, type BData } from "./load";
import { daysBetween, lenOf, sd, soFar, sum, windowStarts, type CRange } from "./data";

export interface CatNorm {
  /** usual seconds per raw category id, cut like the period (live day: same time of day; live week: same point) */
  cut: Map<number, number>;
  /** usual seconds per raw category id for a whole day (week view: a whole week), before any cut */
  full: Map<number, number>;
  /** recorded base days (day view) or prior weeks with data (week view) */
  n: number;
}

const pastCache = new Map<string, Map<number, number>>();
registerCacheClear(() => pastCache.clear());
async function ct(s: string, e: string, today: string): Promise<Map<number, number>> {
  checkStatsKey();
  const k = `${s}|${e}`;
  const hit = e < today ? pastCache.get(k) : undefined;
  if (hit) return hit;
  let list: CategoryTotal[] = [];
  try {
    list = (await api.categoryTotals(s, e)) ?? [];
  } catch {
    list = [];
  }
  const m = new Map<number, number>();
  for (const c of list) if (c.seconds > 0) m.set(c.categoryId, (m.get(c.categoryId) ?? 0) + c.seconds);
  if (e < today) {
    if (pastCache.size > 200) pastCache.clear();
    pastCache.set(k, m);
  }
  return m;
}
const scaled = (m: Map<number, number>, f: number) => new Map([...m].map(([k, v]) => [k, v * f] as [number, number]));
function addInto(acc: Map<number, number>, m: Map<number, number>, f = 1) {
  for (const [k, v] of m) acc.set(k, (acc.get(k) ?? 0) + v * f);
}
const mean = (xs: number[]) => (xs.length ? sum(xs) / xs.length : 0);

export async function loadCatNorm(r: CRange, b: BData, now = usageNow()): Promise<CatNorm> {
  if (r.mode === "day") {
    const bs = sd(r.start, -28);
    const be = sd(r.start, -1);
    const rec = daysBetween(bs, be).filter((x) => (b.daily.get(x) ?? 0) > 0);
    if (!rec.length) return { cut: new Map(), full: new Map(), n: 0 };
    const [tots, hours] = await Promise.all([ct(bs, be, r.today), r.live ? Promise.all(rec.map((x) => dayHours(x, r.today))) : Promise.resolve([])]);
    const full = scaled(tots, 1 / rec.length);
    const share = r.live
      ? mean(hours.map((h) => (sum(h) > 0 ? soFar(h, now) / sum(h) : 0)).filter((v) => v > 0)) || 1
      : 1;
    return { cut: scaled(full, share), full, n: rec.length };
  }
  // range: whole windows of the range's length before it (4 when ≤ 28 days, else 1); never cut (§9.8.5 B)
  const range = r.mode === "range";
  const len = range ? lenOf(r) : 7;
  const e = range ? len : r.live ? r.elapsed.length : 7;
  const weeks = windowStarts(r).slice(1);
  const per = await Promise.all(
    weeks.map(async (ws) => {
      const whole = await ct(ws, sd(ws, len - 1), r.today);
      if (!r.live || range) return { cut: whole, whole };
      const cd = sd(ws, e - 1);
      const [fin, cdm, h] = await Promise.all([
        e >= 2 ? ct(ws, sd(ws, e - 2), r.today) : Promise.resolve(new Map<number, number>()),
        ct(cd, cd, r.today),
        dayHours(cd, r.today),
      ]);
      const share = sum(h) > 0 ? Math.min(1, soFar(h, now) / sum(h)) : 0;
      const cut = new Map<number, number>();
      addInto(cut, fin);
      addInto(cut, cdm, share);
      return { cut, whole };
    }),
  );
  const cut = new Map<number, number>();
  const full = new Map<number, number>();
  const withCut = per.filter((p) => sum([...p.cut.values()]) > 0);
  const withWhole = per.filter((p) => sum([...p.whole.values()]) > 0);
  for (const p of withCut) addInto(cut, p.cut, 1 / withCut.length);
  for (const p of withWhole) addInto(full, p.whole, 1 / withWhole.length);
  return { cut, full, n: withCut.length };
}
