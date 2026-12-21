<script setup lang="ts">
// dashboard-01 Δ badge: outline pill, trend arrow + signed percentage ("↗ +12.5%"), 12 §2: tinted by direction
// (--positive / --negative); `text` overrides the label (e.g. "新", drawn in the primary colour).
import { computed } from "vue";
import Icon from "../Icon.vue";
import { deltaShort } from "./appColors";

const props = defineProps<{ delta?: number | null; text?: string; title?: string }>();
const label = computed(() => {
  if (props.text) return props.text;
  const d = props.delta;
  if (d === undefined || d === null || !Number.isFinite(d)) return "—";
  if (d === 0) return "持平";
  return deltaShort(d);
});
const dir = computed(() => (props.text || !props.delta ? 0 : props.delta > 0 ? 1 : -1));
</script>

<template>
  <span class="db tnum" :class="dir > 0 ? 'up' : dir < 0 ? 'dn' : text ? 'tx' : ''" :title="title">
    <Icon v-if="dir !== 0" :name="dir > 0 ? 'trend' : 'trend-down'" :size="11" />
    {{ label }}
  </span>
</template>

<style scoped>
.db {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 18px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: 4px;
  font-size: 10.5px;
  font-weight: 500;
  line-height: 1;
  color: var(--foreground);
  background: var(--card);
  white-space: nowrap;
}
.db.tx {
  color: var(--primary);
  border-color: color-mix(in oklab, var(--primary) 40%, var(--border));
}
.db.up {
  color: var(--positive);
  background: color-mix(in oklab, var(--positive) 8%, var(--card));
  border-color: color-mix(in oklab, var(--positive) 30%, var(--border));
}
.db.dn {
  color: var(--negative);
  background: color-mix(in oklab, var(--negative) 8%, var(--card));
  border-color: color-mix(in oklab, var(--negative) 30%, var(--border));
}
</style>
