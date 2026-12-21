<script setup lang="ts">
// KpiCard: shadcn dashboard-01 "SectionCards" card, dense (12-dense-varied §3, ref design/ref/shadcn-dash.jpg).
//   row 1: muted 11px label · Δ badge (outline, ↗ / ↘ + "+12.5%") top-right
//   row 2: bold numeral (sm 16 · md 19 · lg 22px, tabular; units as smaller muted spans via `unit` or the #value slot)
//   footer: line 1 = foreground medium text + trend icon ("Trending up this month ↗"), line 2 = muted text
//   optional #spark slot: a tiny sparkline / mini bars pinned to the bottom (fills the remaining height)
// Plain white card, 1px zinc border, radius 8, padding 10px 12px; `fill` makes it take the parent's height (bento).
// `color`: optional accent (CSS colour) for a small square dot before the label (12 §2: every card shows colour).
import { computed } from "vue";
import Icon from "../Icon.vue";
import Badge from "./Badge.vue";
import Skeleton from "./Skeleton.vue";

const props = withDefaults(
  defineProps<{
    label: string;
    value: string | number;
    /** Suffix after the numeral (smaller, muted). */
    unit?: string;
    /** Signed % change for the Δ badge (undefined = no badge, null = "—"). */
    delta?: number | null;
    /** Footer line 1 (e.g. "比昨天多 2h 31m"). */
    trend?: string;
    /** Trend icon after line 1 (default: from the delta sign, up when unknown). */
    trendDir?: "up" | "down" | "none";
    /** Footer line 2 (muted). */
    note?: string;
    /** Numeral size: sm 16 · md 19 · lg 22 (default md). */
    size?: "sm" | "md" | "lg";
    /** Fill the parent height (bento tile). */
    fill?: boolean;
    interactive?: boolean;
    active?: boolean;
    loading?: boolean;
    /** Accent colour (CSS colour / var()): small square before the label. */
    color?: string;
  }>(),
  { delta: undefined, size: "md", fill: false, interactive: false, active: false, loading: false },
);
defineEmits<{ click: [e: MouseEvent] }>();
const dir = computed(() => {
  if (props.trendDir) return props.trendDir;
  return props.delta != null && props.delta < 0 ? "down" : "up";
});
</script>

<template>
  <section
    class="kpi"
    :class="[`s-${size}`, { fill, interactive, active }]"
    :tabindex="interactive ? 0 : undefined"
    @click="$emit('click', $event)"
  >
    <div class="top">
      <i v-if="color" class="sq" :style="{ background: color }" />
      <span class="lab truncate">{{ label }}</span>
      <slot name="badge">
        <Badge v-if="delta !== undefined" variant="delta" :delta="delta" size="sm" />
      </slot>
    </div>
    <div v-if="loading" class="val"><Skeleton width="60%" :height="24" /></div>
    <div v-else class="val">
      <slot name="value">{{ value }}<small v-if="unit">{{ unit }}</small></slot>
    </div>
    <div v-if="$slots.spark" class="spark"><slot name="spark" /></div>
    <div v-else-if="fill" class="grow" />
    <footer v-if="trend || note || $slots.footer" class="ft">
      <slot name="footer">
        <div v-if="trend" class="tr">
          <span class="truncate">{{ trend }}</span>
          <Icon v-if="dir !== 'none'" :name="dir === 'down' ? 'trend-down' : 'trend'" :size="12" :stroke="2" class="ti" />
        </div>
        <div v-if="note" class="nt truncate">{{ note }}</div>
      </slot>
    </footer>
  </section>
</template>

<style scoped>
.kpi {
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding: 10px 12px;
  background: var(--card);
  color: var(--card-foreground);
  border: 1px solid var(--card-border);
  border-radius: var(--card-radius, 8px);
  box-shadow: var(--shadow-card);
  container-type: inline-size;
}
.kpi.fill {
  height: 100%;
  min-height: 0;
  overflow: hidden;
}
.interactive {
  cursor: pointer;
  transition: background-color var(--dur-1), border-color var(--dur-1);
}
.interactive:hover {
  background: color-mix(in oklab, var(--card) 97%, var(--foreground));
}
.active {
  border-color: var(--foreground);
}
.top {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  min-height: 18px;
}
.sq {
  width: 8px;
  height: 8px;
  border-radius: 2px;
  flex: none;
}
.lab {
  flex: 1;
  font-size: var(--fs-sm);
  line-height: 14px;
  color: var(--muted-foreground);
}
.val {
  flex: none;
  margin-top: 2px;
  font-family: var(--font-display);
  font-weight: var(--fw-bold);
  letter-spacing: -0.02em;
  line-height: 1.15;
  font-variant-numeric: tabular-nums;
  color: var(--foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.s-sm .val {
  font-size: 16px;
}
.s-md .val {
  font-size: var(--fs-kpi);
}
.s-lg .val {
  font-size: clamp(18px, 10cqw, var(--fs-hero));
}
.val :deep(small),
.val small {
  font-size: 0.55em;
  font-weight: var(--fw-medium);
  color: var(--muted-foreground);
  margin: 0 3px 0 1px;
  letter-spacing: 0;
}
.spark {
  flex: 1;
  min-height: 18px;
  margin-top: 4px;
  display: flex;
  align-items: flex-end;
  min-width: 0;
}
.spark > :deep(*) {
  width: 100%;
}
.grow {
  flex: 1;
}
.ft {
  flex: none;
  margin-top: 6px;
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  font-size: var(--fs-sm);
  line-height: 14px;
}
.tr {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  font-weight: var(--fw-medium);
  color: var(--foreground);
}
.ti {
  flex: none;
}
.nt {
  color: var(--muted-foreground);
}
</style>
