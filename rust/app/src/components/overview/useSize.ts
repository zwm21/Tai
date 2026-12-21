// Element content-box size as refs (ResizeObserver, rAF-coalesced). Tiles size their row counts / heat columns from it.
import { onBeforeUnmount, onMounted, ref, type Ref } from "vue";

export function useSize(el: Ref<HTMLElement | undefined | null>) {
  const w = ref(0);
  const h = ref(0);
  let ro: ResizeObserver | undefined;
  let raf = 0;
  const read = () => {
    const e = el.value;
    if (!e) return;
    w.value = e.clientWidth;
    h.value = e.clientHeight;
  };
  onMounted(() => {
    read();
    ro = new ResizeObserver(() => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(read);
    });
    if (el.value) ro.observe(el.value);
  });
  onBeforeUnmount(() => {
    cancelAnimationFrame(raf);
    ro?.disconnect();
  });
  return { w, h };
}
