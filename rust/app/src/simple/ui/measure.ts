// Widths of texts, which 1.x needs for its bars and lines.

/** The font of 1.x. */
export const FONT = `"Tai 1x", "Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif`;
let ctx: CanvasRenderingContext2D | null = null;
const known = new Map<string, number>();
export function textWidth(s: string, size = 12): number {
  if (known.size > 4000) known.clear();
  const k = `${size} ${s}`;
  let w = known.get(k);
  if (w === undefined) {
    ctx ??= document.createElement("canvas").getContext("2d")!;
    ctx.font = `${size}px ${FONT}`;
    w = ctx.measureText(s).width;
    known.set(k, w);
  }
  return w;
}
/** A line of text of 12 px. */
export const LINE = 15.96;
/** The highest value of a chart that shows shares of it (1.x: at least 10, then the next even number and 2 more). */
export const roundMax = (values: Iterable<number>) => {
  let m = 10;
  for (const v of values) m = Math.max(m, v);
  return Math.floor(m / 2 + 0.5) * 2 + 2;
};
