// Sliding "active pill / underline" indicator shared by TopBar, Segmented and Tabs.
// Finds the child [data-active="true"] inside `container` and returns a style that moves an
// absolutely positioned indicator under it. First measurement has no transition (no slide from 0).
import { nextTick, onBeforeUnmount, onMounted, ref, watch, type CSSProperties, type Ref } from "vue";

export function useIndicator(container: Ref<HTMLElement | undefined>, active: () => unknown) {
  const style = ref<CSSProperties>({ width: "0px", transform: "translateX(0px)", opacity: 0 });
  const ready = ref(false);
  let measured = false;
  let ro: ResizeObserver | null = null;

  function measure() {
    const c = container.value;
    if (!c) return;
    const el = c.querySelector<HTMLElement>('[data-active="true"]');
    if (!el || el.offsetWidth === 0) {
      style.value = { ...style.value, opacity: 0 };
      return;
    }
    style.value = { width: el.offsetWidth + "px", transform: `translateX(${el.offsetLeft}px)`, opacity: 1 };
    if (!measured) {
      measured = true;
      // enable transitions only after the first position has painted
      requestAnimationFrame(() => requestAnimationFrame(() => (ready.value = true)));
    }
  }

  watch(active, measure, { flush: "post" });
  onMounted(() => {
    nextTick(measure);
    if (container.value && typeof ResizeObserver !== "undefined") {
      ro = new ResizeObserver(() => measure());
      ro.observe(container.value);
      for (const ch of Array.from(container.value.children)) ro.observe(ch);
    }
    document.fonts?.ready.then(() => measure()).catch(() => {});
  });
  onBeforeUnmount(() => ro?.disconnect());

  return { style, ready, measure };
}
