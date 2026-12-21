<script setup lang="ts">
import { computed } from "vue";
import type { MeterSegment } from "./types";

const props = withDefaults(
  defineProps<{
    value?: number;
    max?: number;
    color?: string;
    height?: number;
    segments?: MeterSegment[];
    track?: boolean;
    title?: string;
  }>(),
  { value: 0, max: undefined, color: "var(--primary)", height: 4, track: true },
);
const pct = (v: number, m: number) => (m > 0 ? Math.max(0, Math.min(100, (v / m) * 100)) : 0);
const width = computed(() => pct(props.value, props.max ?? 100));
const segs = computed(() => {
  if (!props.segments) return null;
  const total = props.max ?? props.segments.reduce((s, x) => s + Math.max(0, x.value), 0);
  return props.segments.map((s) => ({ ...s, w: pct(s.value, total) }));
});
</script>

<template>
  <div
    class="ui-meter"
    :class="{ track }"
    :style="{ height: height + 'px' }"
    :title="title"
    role="meter"
    :aria-valuenow="segments ? undefined : value"
    :aria-valuemax="segments ? undefined : (max ?? 100)"
  >
    <template v-if="segs">
      <span
        v-for="(s, i) in segs"
        :key="i"
        class="fill seg"
        :style="{ width: s.w + '%', background: s.color }"
        :title="s.label"
      />
    </template>
    <span v-else class="fill" :style="{ width: width + '%', background: color }" />
  </div>
</template>

<style scoped>
.ui-meter {
  display: flex;
  width: 100%;
  border-radius: var(--radius-full);
  overflow: hidden;
}
.track {
  background: var(--muted);
}
.fill {
  display: block;
  height: 100%;
  flex: none;
  transition: width var(--dur-4) var(--ease-out);
}
/* 1px surface-coloured gap between segments */
.seg {
  position: relative;
  border-right: 1px solid var(--chart-gap, var(--card));
}
.seg:last-child {
  border-right: 0;
}
</style>
