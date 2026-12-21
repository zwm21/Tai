// Reactive window width (for breakpoint-dependent props such as chart heights and hidden table columns).
import { onBeforeUnmount, onMounted, ref } from "vue";

export function useWindowWidth() {
  const w = ref(window.innerWidth);
  const on = () => (w.value = window.innerWidth);
  onMounted(() => window.addEventListener("resize", on, { passive: true }));
  onBeforeUnmount(() => window.removeEventListener("resize", on));
  return w;
}

export const pad2 = (n: number) => String(n).padStart(2, "0");
