// How the times of the apps (api.appTimes) are drawn on a line: every pixel belongs to one app, and what is too thin to
// be seen is put together. No Vue in here; scripts/timeline.test.mjs holds the rules.
import type { AppTime } from "./api";

export interface Piece {
  /** px from the left end of the line. */
  x: number;
  w: number;
  /** The app the piece is coloured as, 0 = several, none of them most of it. */
  id: number;
  /** First and last second (clock time as seconds since 1970, `end` is the second after the last). */
  start: number;
  end: number;
  /** Seconds really used in it. */
  used: number;
  /** What is in it, most first. */
  parts: { id: number; secs: number }[];
}

export const HOUR = 3600;
/** A narrower use cannot be told apart from its neighbours. */
export const THIN = 3;
/** An app colours a piece put together of thin ones only when this much of it is its own. */
const OWN = 0.75;

/** One app after the other without overlaps: where two computers were used at once the longer use wins, and a click on
 *  another window within a use is left out. */
function owners(times: AppTime[], from: number, to: number): { t: AppTime; a: number; b: number }[] {
  const at = new Int32Array(Math.max(0, to - from)).fill(-1);
  const len = (i: number) => times[i].end - times[i].start;
  const order = times.map((_, i) => i).filter((i) => times[i].start < to && times[i].end > from);
  for (const i of order.sort((p, q) => len(p) - len(q) || q - p)) at.fill(i, Math.max(0, times[i].start - from), Math.min(to, times[i].end) - from);
  const out: { t: AppTime; a: number; b: number }[] = [];
  for (let s = 0; s < at.length; ) {
    let e = s + 1;
    while (e < at.length && at[e] === at[s]) e++;
    if (at[s] >= 0) out.push({ t: times[at[s]], a: from + s, b: from + e });
    s = e;
  }
  return out;
}

/** The pieces of a line that shows `from` to `to` on `width` px. */
export function pieces(times: AppTime[], from: number, to: number, width: number): Piece[] {
  if (!(width > 0) || to <= from) return [];
  const px = width / (to - from);
  const out: Piece[] = [];
  let thin: { t: AppTime; a: number; b: number }[] = [];
  /** Of a use that is only partly here: the same share of its used seconds. */
  const used = (r: { t: AppTime; a: number; b: number }) => Math.round((r.t.used * (r.b - r.a)) / (r.t.end - r.t.start));
  const put = (rs: typeof thin, start: number, end: number) => {
    const by = new Map<number, number>();
    for (const r of rs) by.set(r.t.id, (by.get(r.t.id) ?? 0) + used(r));
    const parts = [...by].map(([id, secs]) => ({ id, secs })).sort((p, q) => q.secs - p.secs || p.id - q.id);
    const sum = parts.reduce((s, p) => s + p.secs, 0);
    const a = rs[0].a;
    const b = rs[rs.length - 1].b;
    out.push({ x: (a - from) * px, w: (b - a) * px, id: parts[0].secs >= OWN * sum ? parts[0].id : 0, start, end, used: sum, parts });
  };
  const flush = () => {
    if (thin.length) put(thin, thin[0].a, thin[thin.length - 1].b);
    thin = [];
  };
  for (const r of owners(times, from, to)) {
    if ((r.b - r.a) * px >= THIN) {
      flush();
      // the whole use, also where it goes on in the next hour
      const whole = r.a === Math.max(from, r.t.start) && r.b === Math.min(to, r.t.end);
      put([r], whole ? r.t.start : r.a, whole ? r.t.end : r.b);
      if (whole) out[out.length - 1].used = r.t.used;
      continue;
    }
    if (thin.length && (r.a - thin[thin.length - 1].b) * px >= THIN) flush();
    thin.push(r);
  }
  flush();
  return out;
}

const two = (n: number) => String(n).padStart(2, "0");
/** "15:02" of a stamp; the end of a day is 24:00. */
export function clockOf(stamp: number, end = false): string {
  if (end && stamp % (24 * HOUR) === 0) return "24:00";
  const m = Math.floor(stamp / 60);
  return `${two(Math.floor(m / 60) % 24)}:${two(m % 60)}`;
}
export const spanOf = (start: number, end: number) => `${clockOf(start)} – ${clockOf(end, true)}`;

/** "yyyy-MM-dd HH" as a stamp. */
export const stampOf = (hour: string) => Date.UTC(+hour.slice(0, 4), +hour.slice(5, 7) - 1, +hour.slice(8, 10), +hour.slice(11, 13) || 0) / 1000;
