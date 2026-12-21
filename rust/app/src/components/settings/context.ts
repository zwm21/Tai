// Search plumbing for the Apple Settings page: the page provides the query, each section provides a registry
// its rows report their match state into, so a section can hide itself when none of its rows match.
import { computed, inject, onBeforeUnmount, provide, reactive, watchEffect, type ComputedRef, type InjectionKey, type Ref } from "vue";

export const QUERY_KEY: InjectionKey<Ref<string>> = Symbol("settings-query");

export interface SectionCtx {
  /** The section title matches the query → every row in it is shown. */
  titleMatch: ComputedRef<boolean>;
  rows: Map<symbol, boolean>;
}
/** Page-level registry: section id → visible under the current query (drives the index dimming / empty state). */
export const VIS_KEY: InjectionKey<Map<string, boolean>> = Symbol("settings-visibility");

export const SECTION_KEY: InjectionKey<SectionCtx> = Symbol("settings-section");
/** Section accent colour (CSS expression, e.g. var(--chart-3)) → tints the row icon tiles of that section. */
export const ACCENT_KEY: InjectionKey<() => string | undefined> = Symbol("settings-accent");

export function norm(s: string): string {
  return s.trim().toLowerCase();
}
export function useQuery(): Ref<string> | undefined {
  return inject(QUERY_KEY, undefined);
}
export function provideSection(id: () => string, title: () => string): { ctx: SectionCtx; visible: ComputedRef<boolean>; matches: ComputedRef<number> } {
  const q = useQuery();
  const rows = reactive(new Map<symbol, boolean>());
  const titleMatch = computed(() => {
    const k = norm(q?.value ?? "");
    return !k || norm(title()).includes(k);
  });
  const ctx: SectionCtx = { titleMatch, rows };
  provide(SECTION_KEY, ctx);
  const matches = computed(() => [...rows.values()].filter(Boolean).length);
  const visible = computed(() => {
    const k = norm(q?.value ?? "");
    return !k || titleMatch.value || matches.value > 0;
  });
  const reg = inject(VIS_KEY, undefined);
  if (reg) {
    watchEffect(() => reg.set(id(), visible.value));
    onBeforeUnmount(() => reg.delete(id()));
  }
  return { ctx, visible, matches };
}
