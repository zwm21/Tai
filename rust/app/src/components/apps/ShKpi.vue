<script setup lang="ts">
// dashboard-01 KPI tile (12-dense-varied §3): muted 11.5px label, 20px numeral (18px compact), Δ badge at the top
// right, ONE footer line (medium text + arrow · muted rest), sparkline (line) or mini bars at the bottom in a strong
// palette colour. Clickable when `interactive` (used as a filter on the 应用 page).
import { computed } from "vue";
import Icon from "../Icon.vue";
import Sparkline from "../charts/Sparkline.vue";
import DeltaBadge from "./DeltaBadge.vue";

const props = withDefaults(
  defineProps<{
    label: string;
    /** pre-formatted numeral; numbers + unit letters are split so units render smaller */
    value: string;
    delta?: number | null;
    /** badge text override (e.g. "+3 新") */
    badge?: string;
    badgeTitle?: string;
    footer?: string;
    footerSub?: string;
    trend?: "up" | "down" | null;
    spark?: number[];
    sparkKind?: "area" | "bars";
    sparkColor?: string;
    highlight?: number | null;
    interactive?: boolean;
    active?: boolean;
    disabled?: boolean;
    compact?: boolean;
    loading?: boolean;
    sparkHeight?: number;
  }>(),
  { sparkHeight: 24, delta: undefined, trend: null, sparkKind: "area", sparkColor: "var(--chart-1)", highlight: null, interactive: false, active: false, disabled: false, compact: false, loading: false },
);
defineEmits<{ click: [] }>();

const parts = computed(() => {
  const t = props.value;
  const re = /(\d[\d,.]*)([^\d\s]*)\s*/g;
  const out: { n: string; u: string }[] = [];
  let m: RegExpExecArray | null;
  let at = 0;
  while ((m = re.exec(t))) {
    if (m.index !== at) return [{ n: t, u: "" }];
    out.push({ n: m[1], u: m[2] });
    at = re.lastIndex;
  }
  return out.length && at === t.length ? out : [{ n: t, u: "" }];
});
const peak = computed(() => Math.max(1, ...(props.spark ?? [])));
const showBadge = computed(() => props.badge !== undefined || props.delta !== undefined);
</script>

<template>
  <component
    :is="interactive ? 'button' : 'div'"
    :type="interactive ? 'button' : undefined"
    class="kpi"
    :class="{ interactive, active, compact }"
    :disabled="interactive ? disabled : undefined"
    @click="interactive && !disabled && $emit('click')"
  >
    <div class="kh">
      <span class="kl">{{ label }}</span>
      <DeltaBadge v-if="showBadge && !loading" :delta="delta" :text="badge" :title="badgeTitle" />
    </div>
    <div class="kv">
      <span v-if="loading" class="sk" />
      <template v-else
        ><template v-for="(p, i) in parts" :key="i">{{ p.n }}<small v-if="p.u">{{ p.u }}</small></template></template
      >
    </div>
    <div v-if="(footer || footerSub) && !loading" class="kf" :title="[footer, footerSub].filter(Boolean).join(' · ')">
      <span v-if="footer" class="kf1">{{ footer }}</span>
      <Icon v-if="trend && footer" :name="trend === 'up' ? 'trend' : 'trend-down'" :size="12" :class="trend === 'up' ? 'up' : 'dn'" />
      <span v-if="footerSub" class="kf2">{{ footerSub }}</span>
    </div>
    <div v-if="spark && spark.length && !loading" class="ks">
      <span v-if="sparkKind === 'bars'" class="kb" aria-hidden="true">
        <i
          v-for="(v, i) in spark"
          :key="i"
          :class="{ dim: highlight != null && highlight !== i }"
          :style="{ height: v > 0 ? Math.max(6, (v / peak) * 100) + '%' : '2px', background: v > 0 ? sparkColor : undefined }"
        />
      </span>
      <Sparkline v-else :values="spark" :height="sparkHeight" :color="sparkColor" :dot="true" :stroke-width="1.5" :area-opacity="0.22" />
    </div>
  </component>
</template>

<style scoped>
.kpi {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 10px 12px;
  background: var(--card);
  color: var(--foreground);
  border: 1px solid var(--card-border, var(--border));
  border-radius: 8px;
  box-shadow: var(--shadow-card);
  font: inherit;
  text-align: left;
}
.kpi.compact {
  padding: 8px 10px;
  gap: 1px;
}
.kpi.interactive:not(:disabled) {
  cursor: pointer;
  transition: background-color var(--dur-1), border-color var(--dur-1);
}
.kpi.interactive:not(:disabled):hover {
  background: color-mix(in oklab, var(--card) 96%, var(--foreground));
}
.kpi.interactive.active {
  border-color: var(--primary);
  box-shadow: inset 0 0 0 1px var(--primary);
}
.kpi:disabled {
  cursor: default;
}
.kh {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-width: 0;
  min-height: 20px;
}
.kl {
  font-size: 11.5px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kv {
  font-size: 20px;
  font-weight: 700;
  line-height: 26px;
  letter-spacing: -0.02em;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.compact .kv {
  font-size: 18px;
  line-height: 23px;
}
.kv small {
  font-size: 0.6em;
  font-weight: 600;
  color: var(--muted-foreground);
  margin: 0 2px 0 1px;
}
.sk {
  display: inline-block;
  width: 72px;
  height: 18px;
  border-radius: 4px;
  background: var(--muted);
  vertical-align: middle;
}
/* the footer never ends in "…": what does not fit on the first line wraps under it (whole words only) */
.kf {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 5px;
  min-width: 0;
  font-size: 11px;
  line-height: 15px;
  white-space: nowrap;
  overflow: hidden;
}
.kf1 {
  flex: none;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 500;
  color: var(--foreground);
}
.kf .up {
  flex: none;
  color: var(--positive);
}
.kf .dn {
  flex: none;
  color: var(--negative);
}
.kf2 {
  color: var(--muted-foreground);
}
.ks {
  margin-top: auto;
  padding-top: 4px;
  min-height: 0;
}
.kb {
  height: 22px;
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: 1fr;
  align-items: end;
  gap: 1px;
}
.kb i {
  display: block;
  border-radius: 2px 2px 0 0;
  background: var(--muted);
  transition: background-color 200ms, opacity 200ms;
}
.kb i.dim {
  opacity: 0.45;
}
</style>
