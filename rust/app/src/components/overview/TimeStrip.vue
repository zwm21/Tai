<script setup lang="ts">
// Which app was in front when (#243), from left to right: only colours and, where there is room, icons.
import { computed, onBeforeUnmount, ref } from "vue";
import { t as tx } from "../../i18n";
import type { AppTime } from "../../lib/api";
import { durShort } from "../../lib/catalog";
import { hideTip, showTip, tip, tipIconTitle, tipRow, tipTitle } from "../../lib/charts";
import { pieces, spanOf, type Piece } from "../../lib/timeline";
import AppIcon from "../AppIcon.vue";
import { useSize } from "./useSize";

const props = defineProps<{
  /** By start. */
  times: AppTime[];
  /** First second, and the one after the last (lib/timeline `stampOf`). */
  from: number;
  to: number;
  /** Nothing = the app is left out. */
  item: (id: number) => { name: string; iconFile: string; color: string } | undefined;
  /** Size of the icons. */
  icon: number;
  /** Every other app fades. */
  only?: number;
}>();
const emit = defineEmits<{ open: [id: number] }>();

const el = ref<HTMLElement>();
const { w } = useSize(el);
const list = computed(() => pieces(props.times.filter((t) => props.item(t.id)), props.from, props.to, w.value));
const looks = computed(() =>
  list.value.map((p) => {
    const it = p.id ? props.item(p.id) : undefined;
    return {
      p,
      it,
      icon: it && p.w >= props.icon + 6 ? it : null,
      off: !!props.only && !p.parts.some((x) => x.id === props.only),
      css: {
        left: `${(p.x / w.value) * 100}%`,
        // a gap of 1 px to the next one, but never nothing
        width: `max(1px, calc(${(p.w / w.value) * 100}% - 1px))`,
        "--c": it?.color,
      },
    };
  }),
);

function at(ev: MouseEvent): Piece | undefined {
  const x = ev.clientX - el.value!.getBoundingClientRect().left;
  return list.value.find((p) => x >= p.x && x < p.x + p.w);
}
function onMove(ev: MouseEvent) {
  const p = at(ev);
  if (!p) return hideTip();
  const it = props.item(p.id);
  const time = spanOf(p.start, p.end);
  if (it) return showTip(ev, tip(tipIconTitle(it.name, it.iconFile, "app"), tipRow(null, time, durShort(p.used))));
  const rows = p.parts.slice(0, 3).map((x) => [props.item(x.id), x.secs] as const);
  showTip(
    ev,
    tip(tipTitle(tx("ov.line.several")), tipRow(null, time, durShort(p.used), { muted: true }), ...rows.map(([a, secs]) => a && tipRow(null, a.name, durShort(secs), { icon: a.iconFile }))),
  );
}
function onClick(ev: MouseEvent) {
  const p = at(ev);
  if (p?.id && props.item(p.id)) emit("open", p.id);
}
onBeforeUnmount(hideTip);
</script>

<template>
  <span ref="el" class="hs" aria-hidden="true" @mousemove="onMove" @mouseleave="hideTip" @click="onClick">
    <span v-for="l in looks" :key="l.p.start" class="pc" :class="{ own: l.css['--c'], off: l.off }" :style="l.css">
      <AppIcon v-if="l.icon" :file="l.icon.iconFile" :name="l.icon.name" :size="icon" :radius="3" />
    </span>
  </span>
</template>

<style scoped>
.hs {
  position: relative;
  display: block;
  border-radius: 3px;
  background: color-mix(in oklab, var(--foreground) 4%, transparent);
  overflow: hidden;
}
.pc {
  position: absolute;
  top: 0;
  bottom: 0;
  display: grid;
  place-items: center;
  border-radius: 2px;
  background: color-mix(in oklab, var(--foreground) 14%, var(--card));
  transition: opacity 0.12s;
}
.pc.own {
  background: color-mix(in oklab, var(--c) 55%, var(--card));
  cursor: pointer;
}
:global(html.dark) .pc.own {
  background: color-mix(in oklab, var(--c) 58%, var(--card));
}
.pc.off {
  opacity: 0.25;
}
</style>
