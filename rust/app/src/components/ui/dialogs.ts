// The dialogs that are open, the one on top last. Kept by Dialog.vue.
import { shallowReactive, type InjectionKey } from "vue";

export const openDialogs = shallowReactive<symbol[]>([]);
/** Dropdowns and the like that are open. They take keys before a dialog does. */
export const openPopovers = shallowReactive(new Set<symbol>());
/** The open ones inside a popover: is this node in them? */
export type InnerPopovers = Map<symbol, (t: Node) => boolean>;
export const popoverOutside: InjectionKey<InnerPopovers> = Symbol();
