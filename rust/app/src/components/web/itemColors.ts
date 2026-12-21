// Per-item (site) colours from favicons (design 13 §3, contract (c) lib/iconColor.ts): a reactive resolver for lists
// and series. Returns the best-known colour synchronously (itemColor: cached icon colour → category colour unless
// 未分类 → palette slot by rank) and resolves the icon colour in the background; the resolved colour re-renders.
import { reactive } from "vue";
import { MONO, iconColor, isMono, itemColor } from "../../lib/iconColor";

export type ItemColorFn = (iconFile: string | null | undefined, categoryColor: string | null, rank: number) => string;

export function useItemColors(): ItemColorFn {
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
