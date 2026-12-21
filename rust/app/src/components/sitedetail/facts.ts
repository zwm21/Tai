// 全部记录 rows of the site identity card (mock vA ident(), site branch). Values are small HTML strings
// (<b> = strong, <span class="m"> = muted); every name that comes from data is escaped.
import type { SiteDetail } from "../../lib/api";
import { displayName } from "../../lib/actions";
import { dur, md, relHour, splitHour, ymdShort } from "../../lib/detail";
import { today, ymd } from "../../lib/time";
import { escHtml } from "./draw";

export interface FactRow {
  k: string;
  /** HTML */
  v: string;
  /** hover text: the detail a narrow window leaves out */
  tip?: string;
}

const m = (s: string) => `<span class="m">${s}</span>`;

/** `short` (narrow window): bracketed notes and "按小时估算" move into the row's hover text. */
export function siteFactRows(d: SiteDetail, short = false): FactRow[] {
  const f = d.facts;
  if (!f.first) return [{ k: "第一次看", v: m("还没有浏览记录") }];
  const rows: FactRow[] = [];
  const first = splitHour(f.first);
  rows.push({ k: "第一次看", v: `${ymdShort(first.day)}${m(` ${first.hour} 点`)}` });
  const last = splitHour(f.last);
  const webEnd = d.dataEnd ? d.dataEnd.slice(0, 10) : "";
  if (webEnd && webEnd < ymd(today()))
    rows.push(
      short
        ? { k: "最近一次", v: `${md(last.day)} ${last.hour} 点`, tip: `网页记录停在 ${md(webEnd)}` }
        : { k: "最近一次", v: `${md(last.day)} ${last.hour} 点${m(`（网页记录停在 ${md(webEnd)}）`)}` },
    );
  else rows.push({ k: "最近一次", v: relHour(f.last) });
  rows.push({ k: "一共", v: `<b>${dur(f.total)}</b>` });
  rows.push({ k: "看过", v: `<b>${f.days}</b> 天${m(` / ${f.span} 天里`)}` });
  const subs = d.grouped ? d.members.length - 1 : 0;
  rows.push({ k: "看过的网页", v: `${d.urlCountAll.toLocaleString("en-US")} 个${subs > 0 ? m(` · 含 ${subs} 个子域名`) : ""}` });
  rows.push({ k: "看的那天平均", v: dur(f.avg) });
  if (f.peakShare > 0) rows.push({ k: "全部记录里多在", v: `${f.peakHour}–${(f.peakHour + 3) % 24 || 24} 点${m(` · 占 ${Math.round(f.peakShare * 100)}%`)}` });
  if (f.bestDay) rows.push({ k: "最多的一天", v: `${ymdShort(f.bestDay)}${m(" · ")}${dur(f.bestSecs)}` });
  const lr = f.longestRun;
  rows.push({ k: "最长连着看", v: lr && lr.days > 1 ? `${lr.days} 天${m(` · ${md(lr.from)}–${md(lr.to)}`)}` : "没连着过" });
  if (f.currentRun && f.currentRun.days > 1) rows.push({ k: "现在连着", v: `${f.currentRun.days} 天` });
  const g = f.longestGap;
  if (g && g.days > 0) rows.push({ k: "最长没看", v: `${g.days} 天${m(` · ${ymdShort(g.from)}–${md(g.to)} 之间`)}` });
  if (f.rank) rows.push({ k: `${f.rankYear} 年排`, v: `第 <b>${f.rank}</b>${m(short ? ` / ${f.ranked}` : ` / ${f.ranked} 个看过 1 分钟以上的`)}` });
  const w30 = (v: number) => (v <= 0 ? "没看" : v < 60 ? "几乎没看" : dur(v));
  rows.push({ k: "近 30 天", v: f.last30 || f.prev30 ? `${w30(f.last30)}${m(` · 再前 30 天 ${w30(f.prev30)}`)}` : m("没看过") });
  const bt = d.browsers.reduce((s, b) => s + b.secs, 0);
  const b0 = d.browsers.find((b) => b.appId >= 0);
  if (b0 && bt > 0) {
    const app = b0.appId > 0 ? d.apps.find((a) => a.id === b0.appId) : undefined;
    const name = app ? `${escHtml(displayName(app))} 里` : "几个浏览器一起开着";
    const pc = `${Math.round((100 * b0.secs) / bt)}%`;
    rows.push(short ? { k: "多在", v: `${name}${m(` · ${pc}`)}`, tip: "按小时估算" } : { k: "多在", v: `${name}${m(` · ${pc}，按小时估算`)}` });
  }
  return rows;
}
