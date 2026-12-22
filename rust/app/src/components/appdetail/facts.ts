// 全部记录 rows of the identity card (vA gen.py ident()): plain key / value pairs over all history.
import type { DetailFacts } from "../../lib/api";
import { dur, md, relHour, ymdShort } from "../../lib/detail";

export interface Fact {
  k: string;
  v: string;
  b?: string;
  m?: string;
}
/** `short` (narrow window): long muted tails shrink so the rows are never cut with "…". `linked` = all-time seconds
 *  credited through a 关联 group (not in 一共 or any total), shown as its own row when > 0. */
export function identityFacts(f: DetailFacts, short = false, linked = 0): Fact[] {
  const link: Fact[] = linked > 0 ? [{ k: "关联计时", v: dur(linked), m: short ? "" : " · 不算进总时长" }] : [];
  if (!f.first) return [{ k: "一共", v: "还没用过" }, ...link];
  const rows: Fact[] = [];
  const fh = Number(f.first.slice(11, 13));
  rows.push({ k: "第一次用", v: ymdShort(f.first.slice(0, 10)), m: ` ${fh} 点` });
  rows.push({ k: "最近一次", v: relHour(f.last) });
  rows.push({ k: "一共", v: "", b: dur(f.total) });
  rows.push(...link);
  rows.push({ k: "用过", v: "", b: String(f.days), m: ` 天 / ${f.span} 天里` });
  rows.push({ k: "用的那天平均", v: dur(f.avg) });
  rows.push({ k: "全部记录里多在", v: `${f.peakHour}–${(f.peakHour + 3) % 24 || 24} 点`, m: ` · 占 ${Math.round(f.peakShare * 100)}%` });
  if (f.bestSecs) rows.push({ k: "最多的一天", v: ymdShort(f.bestDay), m: ` · ${dur(f.bestSecs)}` });
  const lr = f.longestRun;
  rows.push(lr && lr.days > 1 ? { k: "最长连着用", v: `${lr.days} 天`, m: ` · ${md(lr.from)}–${md(lr.to)}` } : { k: "最长连着用", v: "没连着过" });
  if (f.currentRun && f.currentRun.days > 1) rows.push({ k: "现在连着", v: `${f.currentRun.days} 天` });
  const g = f.longestGap;
  if (g) rows.push({ k: "最长没打开", v: `${g.days} 天`, m: short ? ` · ${ymdShort(g.from)} 起` : ` · ${ymdShort(g.from)}–${md(g.to)} 之间` });
  if (f.rank) rows.push({ k: `${f.rankYear} 年排`, v: "第 ", b: String(f.rank), m: short ? ` / ${f.ranked}` : ` / ${f.ranked} 个用过 1 分钟以上的` });
  const w30 = (v: number) => (v <= 0 ? "没用" : v < 60 ? "几乎没用" : dur(v));
  rows.push(f.last30 || f.prev30 ? { k: "近 30 天", v: w30(f.last30), m: ` · 再前 30 天 ${w30(f.prev30)}` } : { k: "近 30 天", v: "", m: "没用过" });
  return rows;
}
