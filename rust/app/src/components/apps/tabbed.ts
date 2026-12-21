// Context a <TabbedCard> gives its chart card: the card's ChartShell renders the tab strip in place of its title.
import type { InjectionKey, Ref } from "vue";

export interface TabbedCtx {
  labels: Ref<string[]>;
  active: Ref<number>;
  set: (i: number) => void;
}
export const TABBED_KEY: InjectionKey<TabbedCtx> = Symbol("apps.tabbed");
