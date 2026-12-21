// Settings row icons (12-dense-varied §2: every card shows colour). A tile takes its section's accent (a palette var,
// e.g. var(--chart-3)) as a soft tint with a deepened glyph, so a palette roll re-themes it live. Without an accent it
// falls back to the neutral zinc outline square; destructive rows (清空 / 退出) always get the destructive tint.
export type TileTone = "neutral" | "danger";

export const TILE_TONES: Record<TileTone, { bg: string; fg: string; bd: string }> = {
  neutral: { bg: "var(--background)", fg: "var(--muted-foreground)", bd: "var(--border)" },
  danger: { bg: "var(--destructive-soft)", fg: "var(--destructive)", bd: "transparent" },
};

/** Tinted tile colours for an accent CSS colour expression. */
export function accentTile(c: string): { bg: string; fg: string; bd: string } {
  return {
    bg: `color-mix(in oklab, ${c} 15%, transparent)`,
    fg: `color-mix(in oklab, ${c} 78%, var(--foreground))`,
    bd: "transparent",
  };
}
