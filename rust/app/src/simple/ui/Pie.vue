<script setup lang="ts">
import { computed, ref } from "vue";
import { dur } from "../text";
import Empty from "./Empty.vue";
import Scroll from "./Scroll.vue";

const props = defineProps<{ items: { name: string; value: number; color: string }[]; size: number }>();
const over = ref(-1);
const parts = computed(() => {
  const l = [...props.items].filter((i) => i.value > 0).sort((a, b) => a.value - b.value);
  const all = l.reduce((a, b) => a + b.value, 0);
  const r = props.size / 2;
  const at = (v: number) => `${r + r * Math.sin(v * Math.PI * 2)} ${r - r * Math.cos(v * Math.PI * 2)}`;
  let sum = 0;
  return l.map((i) => {
    const [a, b] = [sum / all, (sum += i.value) / all];
    const d = l.length === 1 ? `M${r} 0A${r} ${r} 0 1 1 ${r - 0.01} 0Z` : `M${r} ${r}L${at(a)}A${r} ${r} 0 ${b - a > 0.5 ? 1 : 0} 1 ${at(b)}Z`;
    return { ...i, d, tip: `${i.name} ${dur(i.value)}` };
  });
});
const names = computed(() => [...parts.value].reverse());
</script>

<template>
  <Empty v-if="!parts.length" />
  <div v-else class="o-pie" data-c="Charts">
    <svg :width="size" :height="size">
      <path v-for="(p, i) in parts" :key="i" :d="p.d" :style="{ fill: p.color, opacity: over < 0 || over === i ? 1 : 0.2 }" @mouseenter="over = i" @mouseleave="over = -1">
        <title>{{ p.tip }}</title>
      </path>
    </svg>
    <Scroll class="names">
      <div v-for="p in names" :key="p.name" class="nm" :title="p.tip"><i :style="{ background: p.color }" /><span class="o-one">{{ p.name }}</span></div>
    </Scroll>
  </div>
</template>

<style scoped>
.o-pie {
  display: flex;
  align-items: center;
}
svg {
  flex: none;
}
.names {
  flex: 1;
  min-width: 0;
  max-height: 100%;
  margin-left: 20px;
}
.nm {
  display: flex;
  align-items: center;
  width: fit-content;
  max-width: calc(100% - 10px);
  margin: 0 5px;
  padding: 7px 2px;
  color: var(--o-sub);
}
i {
  flex: none;
  width: 12px;
  height: 12px;
  margin-right: 5px;
  border-radius: 2px;
}
</style>
