// Per-app colours from app icons (design 13 §3, contract (c) lib/iconColor.ts) for the apps list / inspector / app
// detail: a reactive resolver that returns the best-known colour synchronously (itemColor: cached icon colour →
// category colour unless 未分类 → palette slot by rank) and resolves the icon colour in the background; the resolved
// colour re-renders. Category colours stay only on category badges and the category donut.
import { reactive } from "vue";
import { MONO, iconColor, isMono, itemColor } from "../../lib/iconColor";

export type AppColorFn = (iconFile: string | null | undefined, categoryColor: string | null | undefined, rank: number) => string;

export function useAppColors(): AppColorFn {
  const got = reactive(new Map<string, string | null>());
  const pending = new Set<string>();
  return (file, cat, rank) => {
    if (file) {
      if (got.has(file)) {
        const c = got.get(file);
        if (c) return c;
        if (c === null && isMono(file)) return MONO; // black / white icon → neutral ink, not a palette slot
      } else if (!pending.has(file)) {
        pending.add(file);
        iconColor(file).then(
          (c: string | null) => got.set(file, c),
          () => got.set(file, null),
        );
      }
    }
    return itemColor(file, cat ?? "", rank);
  };
}

/** Signed change for tight cells: "+24%", "−59%"; ≥ +300% reads as a multiple ("×17") instead of "+1640%". */
export function deltaShort(d: number): string {
  if (d >= 300) return `×${Math.round(1 + d / 100)}`;
  return `${d > 0 ? "+" : "−"}${Math.abs(d)}%`;
}
