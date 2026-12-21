<script setup lang="ts">
// ====================================================================================================================
// PeriodNav — period switch (日/周/月/年/自定义) + ‹ label › + 今天. Clamped to 2020-01-01..today.
// size="sm" is the top-bar form (design/13 §4, teleported into #tb-period): 24px controls; the label is a button that
// opens a month calendar (日/周: pick a day / week) or the RangePicker (自定义, and 月/年 when custom is enabled).
//
//   <PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" size="sm" hotkeys />
//
// Models
//   period : Period  ("day" | "week" | "month" | "year" | "custom")
//   anchor : Date    fixed periods: any day inside the period; custom: the FIRST day of the range
//   end    : Date | null   custom: the LAST day (inclusive, never after today); fixed periods: null.
//            Binding v-model:end is what turns 自定义 on (see `custom`). All three are written in the same tick when
//            a range is applied, so a page watcher on [period, anchor, end] fires once.
// Props
//   periods : Period[]  fixed periods offered (default 日/周/月/年; Overview passes ['day','week']). Listing "custom"
//                       here is allowed and equals custom=true.
//   custom  : boolean   show 自定义. Default: on when the parent binds v-model:end, off otherwise (pages that don't
//                       handle `end` yet keep the old control). Pass :custom="false" to hide it explicitly.
//   presets : PresetKey[]  RangePicker preset column (default 近7天/近30天/本月/上月/今年/去年; add "all" for 全部)
//   hotkeys : boolean   ←/→ = ‹ ›, T = 今天 (ignored in inputs, dialogs, menus and inside open popovers)
//   size    : "sm" | "md"
// Behaviour
//   - choosing 自定义 does not change `period` by itself: it opens the RangePicker (pre-filled with the current range);
//     the picked range goes through normalize(), so an exact day / week / month / year comes back as that period.
//   - ‹ › use shiftSel(): custom moves by its length; a forward step past today snaps to [today−len+1, today].
//   - 今天 / T: fixed periods jump to today; custom keeps its length and ends today (12/01–12/14 → 12/03–12/16).
//   - choosing 日/周/月/年 sets anchor = today and end = null.
// Page helpers in lib/time.ts: rangeOf(p, anchor, end), previousRange(p, anchor, end), periodLabel(p, anchor, end),
// selFromQuery(route.query, "p", allowed, dflt) / selToQuery(sel, "p", dflt, route.query) for ?p=custom&s=&e=.
// ====================================================================================================================
import { computed, getCurrentInstance, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { canShift, periodLabel, periodName, rangeOf, selToToday, shiftSel, spanDays, today, ymd, type Period, type Sel } from "../lib/time";
import { dialog, menu } from "../lib/ui";
import RangePicker, { type PresetKey } from "./RangePicker.vue";
import { Button, IconButton, Popover, Segmented } from "./ui";
import MonthGrid from "./ui/MonthGrid.vue";

const props = withDefaults(
  defineProps<{ periods?: Period[]; custom?: boolean; presets?: PresetKey[]; hotkeys?: boolean; size?: "sm" | "md" }>(),
  {
    periods: () => ["day", "week", "month", "year"],
    custom: false,
    presets: undefined,
    hotkeys: false,
    size: "md",
  },
);
const period = defineModel<Period>("period", { required: true });
const anchor = defineModel<Date>("anchor", { required: true });
const end = defineModel<Date | null>("end", { default: null });

const vnodeProps = getCurrentInstance()?.vnode.props ?? {};
const endBound = "onUpdate:end" in vnodeProps || "end" in vnodeProps;
const customSet = "custom" in vnodeProps;
const customOn = computed(() => (customSet ? props.custom : endBound) || props.periods.includes("custom"));
const fixed = computed(() => props.periods.filter((p) => p !== "custom"));
/** periods a picked range may normalise to */
const allowed = computed<Period[]>(() => [...fixed.value, "custom"]);

const todayTip: Record<Period, string> = { day: "回到今天", week: "回到本周", month: "回到本月", year: "回到今年", custom: "移到今天" };
const options = computed(() => {
  const ps: Period[] = customOn.value ? [...fixed.value, "custom"] : fixed.value;
  return ps.map((p) => ({ value: p, label: periodName[p], title: p === "custom" ? "选择任意日期范围" : undefined }));
});
const sel = computed<Sel>(() => ({ period: period.value, anchor: anchor.value, end: period.value === "custom" ? end.value : null }));
// the top-bar form (sm) has little room: short wording (`12月14日 周一`, `本周 · 12/14–12/20`)
const label = computed(() => periodLabel(period.value, anchor.value, end.value, props.size === "sm"));
const range = computed(() => rangeOf(period.value, anchor.value, end.value));
const rangeTitle = computed(() => {
  const r = range.value;
  const base = `${ymd(r.start)} ~ ${ymd(r.end)}`;
  return period.value === "custom" ? `${base} · ${spanDays(r)} 天` : base;
});
const containsToday = computed(() => {
  const t = today();
  return range.value.start <= t && t <= range.value.end;
});
const canPrev = computed(() => canShift(period.value, anchor.value, -1, end.value));
const canNext = computed(() => canShift(period.value, anchor.value, 1, end.value));

function apply(s: Sel) {
  period.value = s.period;
  anchor.value = s.anchor;
  end.value = s.period === "custom" ? s.end : null;
}
function go(n: number) {
  if (!canShift(period.value, anchor.value, n, end.value)) return;
  apply(shiftSel(sel.value, n));
}
function setPeriod(p: string | number | undefined) {
  if (p === "custom") {
    openPicker("range");
    return;
  }
  apply({ period: p as Period, anchor: today(), end: null });
}
/** clicking the active 自定义 segment again reopens the picker */
function onReselect(v: string | number) {
  if (v === "custom") openPicker("range");
}
function goToday() {
  if (!containsToday.value) apply(selToToday(sel.value));
}

// ---- label popover: month calendar (day / week) or RangePicker (custom; month / year when custom is enabled)
const pickOpen = ref(false);
const pickMode = ref<"cal" | "range">("cal");
const labelMode = computed<"cal" | "range" | null>(() =>
  period.value === "day" || period.value === "week" ? "cal" : period.value === "custom" || customOn.value ? "range" : null,
);
function openPicker(m: "cal" | "range") {
  pickMode.value = m;
  pickOpen.value = true;
}
function onLabel() {
  if (pickOpen.value) {
    pickOpen.value = false;
    return;
  }
  if (labelMode.value) openPicker(labelMode.value);
}
function onApply(s: Sel, close: () => void) {
  apply(s);
  close();
}

// day / week calendar (MonthGrid, filled selection; week = whole row)
const view = ref(new Date(anchor.value.getFullYear(), anchor.value.getMonth(), 1));
const calFocus = ref<Date | null>(null);
const calKbd = ref(false);
watch(pickOpen, (o) => {
  if (o) {
    view.value = new Date(anchor.value.getFullYear(), anchor.value.getMonth(), 1);
    calFocus.value = anchor.value;
    calKbd.value = false;
  }
});
const viewTitle = computed(() => `${view.value.getFullYear()}年${view.value.getMonth() + 1}月`);
const canPrevMonth = computed(() => new Date(view.value.getFullYear(), view.value.getMonth(), 0) >= new Date(2020, 0, 1));
const canNextMonth = computed(() => new Date(view.value.getFullYear(), view.value.getMonth() + 1, 1) <= today());
const moveMonth = (n: number) => (view.value = new Date(view.value.getFullYear(), view.value.getMonth() + n, 1));
function onCalFocus(d: Date) {
  calFocus.value = d;
  calKbd.value = true;
  view.value = new Date(d.getFullYear(), d.getMonth(), 1);
}
function pickDay(d: Date, close: () => void) {
  if (d > today() || d < new Date(2020, 0, 1)) return;
  anchor.value = d;
  close();
}

function onKey(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  if (t?.closest("input, textarea, [contenteditable='true'], .ui-pop")) return;
  if (pickOpen.value || dialog.value || menu.value || e.ctrlKey || e.altKey || e.metaKey) return;
  if (document.querySelector(".ui-dlg-mask")) return;
  if (e.key === "ArrowLeft") {
    if (t?.closest('[role="radiogroup"], [role="listbox"]')) return;
    e.preventDefault();
    go(-1);
  } else if (e.key === "ArrowRight") {
    if (t?.closest('[role="radiogroup"], [role="listbox"]')) return;
    e.preventDefault();
    go(1);
  } else if (e.key === "t" || e.key === "T") {
    goToday();
  }
}
onMounted(() => props.hotkeys && window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="pn" :class="`s-${size}`">
    <!-- leftmost + only when away from today: appearing never shifts the arrows under the cursor, and the bar
         no longer reads "今天 › 今天" -->
    <Button
      v-if="size === 'md' && !containsToday"
      size="sm"
      variant="outline"
      icon="history"
      class="today"
      :title="todayTip[period] + '（T）'"
      @click="goToday"
      >今天</Button
    >
    <Segmented v-if="options.length > 1" :model-value="period" :options="options" size="sm" @update:model-value="setPeriod" @reselect="onReselect" />
    <div class="nav">
      <IconButton icon="left" size="sm" variant="outline" title="上一段" :disabled="!canPrev" @click="go(-1)" />
      <Popover v-if="labelMode" v-model:open="pickOpen" :align="pickMode === 'range' ? 'end' : 'center'" padding="md">
        <template #trigger>
          <button
            type="button"
            class="label tnum pick"
            :class="{ open: pickOpen }"
            :title="`${rangeTitle} · ${labelMode === 'range' ? '选择日期范围' : '选择日期'}`"
            @click="onLabel"
          >
            {{ label }}
          </button>
        </template>
        <template #default="{ close }">
          <RangePicker
            v-if="pickMode === 'range'"
            :start="range.start"
            :end="range.end"
            :allowed="allowed"
            :presets="presets"
            @apply="onApply($event, close)"
            @cancel="close"
          />
          <div v-else class="cal">
            <div class="cal-h">
              <IconButton icon="left" size="sm" title="上个月" :disabled="!canPrevMonth" @click="moveMonth(-1)" />
              <span class="cal-t">{{ viewTitle }}</span>
              <IconButton icon="right" size="sm" title="下个月" :disabled="!canNextMonth" @click="moveMonth(1)" />
            </div>
            <MonthGrid
              :month="view"
              :start="range.start"
              :end="range.end"
              :focus="calFocus"
              :focus-cell="calKbd"
              fill
              :week-rows="period === 'week'"
              @pick="pickDay($event, close)"
              @update:focus="onCalFocus"
            />
            <button v-if="!containsToday" type="button" class="cal-today" @click="(goToday(), close())">{{ todayTip[period] }}</button>
          </div>
        </template>
      </Popover>
      <span v-else class="label tnum" :title="rangeTitle">{{ label }}</span>
      <IconButton icon="right" size="sm" variant="outline" title="下一段" :disabled="!canNext" @click="go(1)" />
    </div>
  </div>
</template>

<style scoped>
.pn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: var(--h-md);
  flex: none;
}
.nav {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.label {
  min-width: 104px;
  padding: 0 2px;
  text-align: center;
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
  color: var(--foreground);
  white-space: nowrap;
}
.s-sm {
  height: var(--h-sm);
  gap: 6px;
}
.s-sm .label {
  min-width: 96px;
  font-size: var(--fs-sm);
}
.pick {
  height: 100%;
  border-radius: var(--radius-md);
  cursor: pointer;
  transition: background var(--dur-1);
}
.pick:hover,
.pick.open {
  background: var(--hover);
}
.s-sm .pick {
  height: var(--h-sm);
  line-height: var(--h-sm);
}
.cal {
  width: 224px;
  user-select: none;
}
.cal-h {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.cal-t {
  font-size: var(--fs-base);
  font-weight: var(--fw-semibold);
}
.cal-today {
  width: 100%;
  height: var(--h-sm);
  margin-top: 6px;
  border-radius: var(--radius-md);
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
  box-shadow: inset 0 0 0 1px var(--border);
  cursor: pointer;
}
.cal-today:hover {
  background: var(--hover);
  color: var(--foreground);
}
.today :deep(svg) {
  color: var(--primary);
}
</style>
