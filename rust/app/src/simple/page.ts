// What every page of 极简 gets from Shell.vue.
import { computed, inject, onBeforeUnmount, onMounted, type ComputedRef, type InjectionKey } from "vue";

/** False while another page lies over it: a page stays as it is until 返回 leads back to it. */
export const SHOWN: InjectionKey<ComputedRef<boolean>> = Symbol("shown");

/** F5 reads the page again. */
export function onF5(reload: () => void) {
  const shown = inject(SHOWN, computed(() => true));
  const key = (e: KeyboardEvent) => e.key === "F5" && !e.repeat && shown.value && reload();
  onMounted(() => window.addEventListener("keydown", key));
  onBeforeUnmount(() => window.removeEventListener("keydown", key));
}
