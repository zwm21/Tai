<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useSlots } from "vue";

const props = withDefaults(
  defineProps<{
    content?: string;
    placement?: "top" | "bottom" | "left" | "right";
    delay?: number;
    disabled?: boolean;
    maxWidth?: number;
  }>(),
  { placement: "top", delay: 350, disabled: false, maxWidth: 260 },
);
const slots = useSlots();
const trigger = ref<HTMLElement>();
const tip = ref<HTMLElement>();
const show = ref(false);
const pos = ref({ left: 0, top: 0 });
let timer: ReturnType<typeof setTimeout> | undefined;
/** What it shows can come later. */
let ro: ResizeObserver | null = null;
const has = computed(() => !props.disabled && (!!props.content || !!slots.content));

function enter() {
  if (!has.value) return;
  clearTimeout(timer);
  timer = setTimeout(open, props.delay);
}
/** Only for the keyboard: a click leaves the focus where it was, and it comes back with the window. */
function focus(e: FocusEvent) {
  if ((e.target as HTMLElement).matches(":focus-visible")) enter();
}
async function open() {
  show.value = true;
  window.addEventListener("scroll", hide, true);
  await nextTick();
  place();
  if (!tip.value) return;
  ro?.disconnect();
  ro = new ResizeObserver(place);
  ro.observe(tip.value);
}
function hide() {
  clearTimeout(timer);
  show.value = false;
  ro?.disconnect();
  ro = null;
  window.removeEventListener("scroll", hide, true);
}
function place() {
  const t = trigger.value?.getBoundingClientRect();
  const p = tip.value?.getBoundingClientRect();
  if (!t || !p) return;
  const gap = 6;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const calc = (pl: string) => {
    switch (pl) {
      case "bottom":
        return { left: t.left + t.width / 2 - p.width / 2, top: t.bottom + gap };
      case "left":
        return { left: t.left - p.width - gap, top: t.top + t.height / 2 - p.height / 2 };
      case "right":
        return { left: t.right + gap, top: t.top + t.height / 2 - p.height / 2 };
      default:
        return { left: t.left + t.width / 2 - p.width / 2, top: t.top - p.height - gap };
    }
  };
  const flip: Record<string, string> = { top: "bottom", bottom: "top", left: "right", right: "left" };
  let r = calc(props.placement);
  const out = r.top < 4 || r.left < 4 || r.top + p.height > vh - 4 || r.left + p.width > vw - 4;
  if (out) {
    const alt = calc(flip[props.placement]);
    const altOut = alt.top < 4 || alt.left < 4 || alt.top + p.height > vh - 4 || alt.left + p.width > vw - 4;
    if (!altOut) r = alt;
  }
  pos.value = {
    left: Math.max(4, Math.min(r.left, vw - p.width - 4)),
    top: Math.max(4, Math.min(r.top, vh - p.height - 4)),
  };
}
onBeforeUnmount(hide);
</script>

<template>
  <span
    ref="trigger"
    class="ui-tip-trigger"
    @pointerenter="enter"
    @pointerleave="hide"
    @pointerdown="hide"
    @focusin="focus"
    @focusout="hide"
  >
    <slot />
    <Teleport to="body">
    <Transition name="ui-tip">
      <div
        v-if="show && has"
        ref="tip"
        class="ui-tip"
        role="tooltip"
        :style="{ left: pos.left + 'px', top: pos.top + 'px', maxWidth: maxWidth + 'px' }"
      >
        <slot name="content">{{ content }}</slot>
      </div>
    </Transition>
  </Teleport>
  </span>
</template>

<style scoped>
.ui-tip-trigger {
  display: inline-flex;
  min-width: 0;
  max-width: 100%;
}
/* shadcn charts-style tooltip: small card (border, radius 6, shadow) */
.ui-tip {
  position: fixed;
  z-index: var(--z-tooltip);
  padding: 5px 8px;
  border-radius: var(--radius-md);
  background: var(--popover);
  color: var(--popover-foreground);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-pop);
  font-size: var(--fs-sm);
  line-height: 1.4;
  white-space: pre-line;
  word-break: break-word;
  pointer-events: none;
}
html.dark .ui-tip {
  background: var(--tile-raised);
}
.ui-tip-enter-active,
.ui-tip-leave-active {
  transition: opacity var(--dur-2) var(--ease-out), transform var(--dur-2) var(--ease-out);
}
.ui-tip-enter-from,
.ui-tip-leave-to {
  opacity: 0;
}
</style>
