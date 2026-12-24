<script setup lang="ts">
// The navigation of 1.x: a page name with its icon; the chosen one shows the icon alone, and a bar slides to it.
import { ref, watch } from "vue";
import { t } from "../i18n";
import { updateNews } from "../lib/update";
import type { IconName } from "./icons";
import Ico from "./ui/Ico.vue";

const props = defineProps<{ index: number }>();
const emit = defineEmits<{ go: [number]; settings: [] }>();
const items: { text: "nav.overview" | "nav.stats" | "nav.data" | "nav.categories"; icon: IconName; on: IconName }[] = [
  { text: "nav.overview", icon: "Home", on: "HomeSolid" },
  { text: "nav.stats", icon: "ZeroBars", on: "FourBars" },
  { text: "nav.data", icon: "Calendar", on: "CalendarSolid" },
  { text: "nav.categories", icon: "EndPoint", on: "EndPointSolid" },
];
const bar = ref<HTMLElement>();
watch(
  () => props.index,
  (to, from) => {
    if (!bar.value || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    bar.value.style.transformOrigin = `0 ${to > from ? 200 : 0}px`;
    bar.value.animate(
      [
        { transform: "scaleY(1)", easing: "cubic-bezier(.12,0,.39,0)" },
        { transform: "scaleY(1.6)", easing: "cubic-bezier(.61,1,.88,1)" },
        { transform: "scaleY(1)" },
      ],
      700,
    );
  },
);
</script>

<template>
  <nav class="o-side">
    <div ref="bar" class="bar"><i :style="{ transform: `translateY(${index * 60 + 7.6}px)` }" /></div>
    <button v-for="(it, i) in items" :key="it.text" type="button" class="it" :class="{ on: i === index }" :aria-current="i === index ? 'page' : undefined" :aria-label="t(it.text)" @click="emit('go', i)">
      <Ico :n="i === index ? it.on : it.icon" :size="17" class="ic" /><span class="tt">{{ t(it.text) }}</span>
    </button>
    <button type="button" class="it set" :aria-label="t('nav.settings')" @click="emit('settings')">
      <Ico n="Settings" :size="17" class="ic" /><span class="tt">{{ t("nav.settings") }}</span>
      <em v-if="updateNews" :title="t('top.update', { v: updateNews.version })" />
    </button>
  </nav>
</template>

<style scoped>
.o-side {
  position: absolute;
  left: 9.6px;
  top: 41.6px;
  bottom: 10.6px;
  width: 60px;
}
.bar {
  position: absolute;
  z-index: 1;
  left: 0;
  top: 10px;
  pointer-events: none;
}
.bar i {
  display: block;
  width: 5px;
  height: 25px;
  border-radius: 2px;
  background: var(--o-theme);
  transition: transform 0.35s cubic-bezier(0.12, 0, 0.39, 0);
}
.t1 .it {
  position: relative;
  display: block;
  width: 60px;
  height: 60px;
  border-radius: 10px;
  color: var(--o-nav);
}
.t1 .it.on {
  background: var(--o-nav-on);
  color: var(--o-theme);
}
.t1 .it:hover {
  background: var(--o-hover);
}
.t1 .it.set {
  position: absolute;
  bottom: 0;
}
.ic {
  position: absolute;
  inset: 5px;
  transform: translateY(-5px);
  transition: transform 0.25s cubic-bezier(0.34, 1.56, 0.64, 1);
}
.on .ic {
  transform: none;
  transition: transform 0.5s cubic-bezier(0.36, 0, 0.66, -0.56);
}
.tt {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 5px;
  font-size: 10px;
  text-align: center;
  white-space: nowrap;
}
.on .tt {
  visibility: hidden;
}
em {
  position: absolute;
  right: 12px;
  top: 10px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--o-danger);
}
</style>
