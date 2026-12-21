// Small pure helpers local to the Web page (duplicated per page dir by design — no new shared lib files).
import { periodLabel, rangeOf, rangeText, spanDays, type Period } from "../../lib/time";
export const pad2 = (n: number) => String(n).padStart(2, "0");
/**
 * Name for a favicon's letter fallback = the registrable label: "www.bilibili.com" → "bilibili",
 * "doc.rust-lang.org" → "rust-lang", "news.ycombinator.com" → "ycombinator", "bbc.co.uk" → "bbc".
 * (Stripping only www/m/en left "doc." / "news." / "mail." sites with a meaningless first letter.)
 */
export function avatarName(domain: string): string {
  const host = domain.replace(/:\d+$/, "").toLowerCase();
  if (/^[\d.]+$/.test(host) || !host.includes(".")) return host || domain;
  const parts = host.split(".").filter(Boolean);
  let i = parts.length - 2;
  // two-part public suffixes such as co.uk / com.cn / ac.jp
  if (i > 0 && parts[i].length <= 3 && /^(co|com|net|org|gov|edu|ac|or|ne|go)$/.test(parts[i])) i--;
  return parts[Math.max(0, i)] || domain;
}
export const hourSpan = (h: number) => `${pad2(h)}:00 – ${pad2(h + 1)}:00`;

/** Short "M月D日 HH:mm" from "yyyy-MM-dd HH:mm:ss". */
export function shortTime(t: string): string {
  if (!t || t.length < 16) return t ?? "";
  return `${Number(t.slice(5, 7))}月${Number(t.slice(8, 10))}日 ${t.slice(11, 16)}`;
}


/** "yyyy-MM-dd HH:mm:ss" → "HH:00". */
export const hourOf = (t: string) => Number(t.slice(11, 13)) || 0;

/** "M月D日 周X" from "yyyy-MM-dd…". */
export function dayTitle(t: string): string {
  const d = new Date(Number(t.slice(0, 4)), Number(t.slice(5, 7)) - 1, Number(t.slice(8, 10)));
  return `${d.getMonth() + 1}月${d.getDate()}日 周${"日一二三四五六"[d.getDay()]}`;
}

/** Display path of a URL (host + path, no scheme/query); the raw string when unparsable. */
export function pathOf(url: string, fallback = ""): string {
  try {
    const u = new URL(url);
    return u.hostname + (u.pathname === "/" ? "" : decodeURI(u.pathname));
  } catch {
    return url || fallback;
  }
}

/** Quantile thresholds (25/50/75%) of the non-zero values → level 0..4 (0 = no data). */
export function quantiler(values: number[]): (v: number) => number {
  const nz = values.filter((v) => v > 0).sort((a, b) => a - b);
  if (!nz.length) return () => 0;
  const q = (p: number) => nz[Math.min(nz.length - 1, Math.floor(p * nz.length))];
  const [a, b, c] = [q(0.25), q(0.5), q(0.75)];
  return (v) => (v <= 0 ? 0 : v <= a ? 1 : v <= b ? 2 : v <= c ? 3 : 4);
}

/** Neutral Δ text: "+12%" / "−8%" / "新" (null = no previous) / "" (no change shown). */
export function deltaText(d: number | null | undefined): string {
  if (d === undefined) return "";
  if (d === null) return "新";
  if (d === 0) return "持平";
  const a = Math.abs(d);
  return `${d > 0 ? "+" : "−"}${a > 999 ? ">999" : a}%`;
}

const WD_SUN = "日一二三四五六";
/** Top-bar period title (contract: "今天 · 12月15日 周二"; "本周 · 12月14日–12月20日"; custom "11月20日 – 12月14日 · 25 天";
 *  other periods = their label). */
export function periodTitle(p: Period, d: Date, end?: Date | null): string {
  if (p === "custom") {
    const r = rangeOf("custom", d, end);
    return `${rangeText(r)} · ${spanDays(r)} 天`;
  }
  const lbl = periodLabel(p, d);
  if (p === "day") return lbl === "今天" || lbl === "昨天" ? `${lbl} · ${d.getMonth() + 1}月${d.getDate()}日 周${WD_SUN[d.getDay()]}` : lbl;
  if (p === "week" && (lbl === "本周" || lbl === "上周")) {
    const r = rangeOf("week", d);
    return `${lbl} · ${r.start.getMonth() + 1}月${r.start.getDate()}日–${r.end.getMonth() + 1}月${r.end.getDate()}日`;
  }
  return lbl;
}

/** Display name of a site: alias, else the page title — except for IP / localhost hosts, whose generated titles are
 *  junk ("0 127", "Localhost:18767"); those show host:port. */
export function siteLabel(s: { alias?: string; title?: string; domain: string }): string {
  if (s.alias) return s.alias;
  const host = s.domain.replace(/:\d+$/, "").toLowerCase();
  if (/^[\d.]+$/.test(host) || host === "localhost" || host.startsWith("[")) return s.domain;
  return s.title || s.domain;
}
