<script setup lang="ts">
// 几点在看 (mock vA spans): one row per day (日: the day, big, + the 6 busiest days of the 30 before, dimmed; 周: the
// week's days; 月: every day, weekends on a zone; 年 / long custom: one row per month summed per clock hour) on a
// 6 点 → 次日 6 点 axis. Hours with >= 5 min merge into one rounded bar (shade = how full those hours were, the
// range written inside when it fits); shorter hours are small dots. Hover = the row's spans; click a day = that day.
import { computed } from "vue";
import type { DetailGantt, GanttRow } from "../../lib/api";
import { hideTip, showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, hourWord, md, isPeriodWindow, periodShort, weekday } from "../../lib/detail";
import { state } from "../../lib/store";
import { parseYmd, type Sel } from "../../lib/time";
import DCard from "./DCard.vue";
import { lead, mix, tw } from "./draw";

const props = defineProps<{ g: DetailGantt; sel: Sel; color: string; live: boolean; pend: string; busy?: boolean }>();
const emit = defineEmits<{ day: [ymd: string] }>();

const USE = 300;
const monthRows = computed(() => props.g.rows.some((r) => r.key.length === 7));
const mode = computed<"day" | "week" | "month" | "year">(() => {
  if (monthRows.value) return "year";
  if (props.sel.period === "day") return "day";
  return props.g.rows.length <= 7 ? "week" : "month";
});
const PS = computed(() => periodShort(props.sel));

const title = computed(() => {
  switch (mode.value) {
    case "day":
      return `${PS.value} 和平时看得多的几天几点在看`;
    case "week":
      return props.sel.period === "week" ? `${props.live ? "本周" : "这周"}每天几点在看` : "每天几点在看";
    case "month":
      return props.sel.period === "month" ? `${PS.value}每天几点在看` : "每天几点在看";
    default:
      return "每个月几点在看";
  }
});
const desc = computed(() =>
  mode.value === "day" ? "满 5 分钟的小时并成一条，小点 = 不到 5 分钟 · 下面是前 30 天看得最多的 6 天" : "一小时满 5 分钟算在看，连着的并成一条 · 小点 = 不到 5 分钟",
);

const winWord = computed(() => {
  const n = Math.round((parseYmd(props.g.to).getTime() - parseYmd(props.g.from).getTime()) / 86400000) + 1;
  if (isPeriodWindow(props.sel, props.g.from, props.g.to)) return PS.value;
  if (props.g.to === props.pend && (n === 30 || n === 90)) return `近 ${n} 天`;
  return PS.value;
});
const foot = computed(() => {
  const g = props.g;
  let s = "";
  if (g.usualStart != null && g.usualEnd != null) {
    s = `${lead(winWord.value)}多在 <b>${hourWord(g.usualStart)}</b>开始、<b>${hourWord(g.usualEnd)}</b>收工`;
    if (mode.value === "day" && g.rows[0]) {
      const hrs = g.rows[0].hours;
      let idx = hrs.map((v, i) => (v >= USE ? i : -1)).filter((i) => i >= 0);
      if (!idx.length) idx = hrs.map((v, i) => (v > 0 ? i : -1)).filter((i) => i >= 0);
      if (idx.length) s += ` · ${md(g.rows[0].key)} 是 ${hourWord(idx[0] + 6)}到 ${hourWord(idx[idx.length - 1] + 7)}`;
    }
  }
  if (mode.value === "year") {
    const used = g.rows.filter((r) => r.total > 0).length;
    s = `${lead(PS.value)}有 ${used} 个月看过` + (s ? ` · ${s.replace(/^.*?多在/, "多在")}` : "");
  }
  return s;
});

const rowLabel = (r: GanttRow) => {
  if (r.key.length === 7) return `${Number(r.key.slice(5, 7))} 月`;
  if (mode.value === "month") return String(parseYmd(r.key).getDate());
  return `${weekday(r.key)} ${md(r.key)}`;
};
const isWeekend = (r: GanttRow) => r.key.length === 10 && [0, 6].includes(parseYmd(r.key).getDay());
const isBig = (r: GanttRow, i: number) => (mode.value === "day" ? i === 0 : mode.value === "week" && props.live && r.key === props.pend);

function geo(pw: number, ph: number) {
  const rows = props.g.rows;
  const n = Math.max(1, rows.length);
  const M = mode.value;
  const LBL = M === "month" ? 34 : 64;
  const RT = 46;
  const AXH = 16;
  const plotX = LBL;
  const plotW = pw - LBL - RT;
  const hasdiv = M === "week" && rows.some((r) => r.reference);
  const anyBig = rows.some((r, i) => isBig(r, i));
  // month view: a run of >= 3 unused days folds into ONE short row ("4 天没看"), the height goes to the used days
  const fold = new Array<number>(rows.length).fill(1); // 1 = normal row, k > 1 = folded run of k days, 0 = inside a fold
  if (M === "month")
    for (let i = 0; i < rows.length; i++) {
      if (rows[i].total > 0) continue;
      let k = i;
      while (k + 1 < rows.length && rows[k + 1].total === 0) k++;
      if (k - i + 1 >= 3) {
        fold[i] = k - i + 1;
        for (let j = i + 1; j <= k; j++) fold[j] = 0;
      }
      i = k;
    }
  const FOLD_W = 0.9;
  const units = fold.reduce((a, f) => a + (f === 0 ? 0 : f > 1 ? FOLD_W : 1), 0);
  const u = (ph - AXH - 4 - (hasdiv ? 6 : 0)) / (Math.max(1, M === "month" ? units : n) + (anyBig ? 0.7 : 0));
  const xh = (i: number) => plotX + (plotW * i) / 24;
  const year = M === "year";
  const vmax = year ? Math.max(1, ...rows.flatMap((r) => r.hours)) : 3600;
  const thr = year ? 30 : USE;
  const dark = state.dark;
  const grid = [0, 3, 6, 9, 12, 15, 18, 21, 24].map((i) => ({
    x: xh(i),
    cls: i % 6 === 0 ? "vgrid" : "vgrid2",
    label: i % 6 === 0 ? ({ 0: "6 点", 6: "12 点", 12: "18 点", 18: "次日 0 点", 24: "6 点" } as Record<number, string>)[i] : "",
    anchor: i === 0 ? "start" : i === 24 ? "end" : "middle",
  }));
  let y = 2;
  let prevDim: boolean | null = null;
  const out = rows.map((r, ri) => {
    const big = isBig(r, ri);
    const dim = r.reference;
    let div: number | null = null;
    if (hasdiv && prevDim && !dim) {
      div = y + 2;
      y += 6;
    }
    prevDim = dim;
    const fk = fold[ri];
    const rh = fk === 0 ? 0 : u * (big ? 1.7 : fk > 1 ? FOLD_W : 1);
    const yc = y + rh / 2;
    const bh = Math.min(rh * (big ? 0.58 : 0.62), big ? 22 : 16);
    const segs: { x0: number; x1: number; fill: string; txt: string; dk: boolean }[] = [];
    const dots: { cx: number; r: number }[] = [];
    const vals = r.hours;
    for (let i = 0; i < 24; ) {
      const v = vals[i] ?? 0;
      if (v >= thr) {
        let j = i;
        while (j + 1 < 24 && (vals[j + 1] ?? 0) >= thr) j++;
        const seg = vals.slice(i, j + 1);
        const f = seg.reduce((a, b) => a + b, 0) / seg.length / vmax;
        const op = 34 + 66 * Math.sqrt(Math.min(1, f));
        const x0 = xh(i) + 1;
        const x1 = xh(j + 1) - 1;
        const a = (6 + i) % 24;
        const b = (6 + j + 1) % 24 || 24;
        const txt = j > i ? `${a}–${b} 点` : `${a} 点`;
        segs.push({ x0, x1, fill: mix(props.color, Math.round(op)), txt: x1 - x0 >= tw(txt, 10.5) + 10 && bh >= 11 ? txt : "", dk: op >= 70 && !dark });
        i = j + 1;
        continue;
      }
      if (v > 0) dots.push({ cx: xh(i + 0.5), r: u >= 9 ? 2.2 : 1.6 });
      i++;
    }
    const dom = r.key.length === 10 ? parseYmd(r.key).getDate() : 0;
    const showLab = M !== "month" || u >= 10 || [1, 5, 10, 15, 20, 25, 30].includes(dom);
    const showTot = M !== "month" || u >= 9;
    const row = { r, ri, y, rh, yc, bh, big, dim, div, segs, dots, wkend: M === "month" && fk === 1 && isWeekend(r), op: dim ? 0.55 : 1, showLab: showLab && fk === 1, showTot, fold: fk };
    y += rh;
    return row;
  });
  // month view: each folded run carries one muted note; its first–last day sit on the label column
  const idle: { y: number; text: string }[] = [];
  const foldLab: { y: number; text: string }[] = [];
  for (const row of out)
    if (row.fold > 1) {
      if (row.rh >= 9) idle.push({ y: row.yc + 3.5, text: `${row.fold} 天没看` });
      const a = parseYmd(row.r.key).getDate();
      foldLab.push({ y: row.yc + 3.5, text: `${a}–${a + row.fold - 1}` });
    }
  return { pw, ph, LBL, plotX, plotW, AXH, u, grid, rows: out.filter((r) => r.rh > 0), idle, foldLab, M };
}

function hover(e: MouseEvent, row: ReturnType<typeof geo>["rows"][number]) {
  const r = row.r;
  const name = r.key.length === 7 ? `${r.key.slice(0, 4)} 年 ${Number(r.key.slice(5, 7))} 月` : `${md(r.key)} ${weekday(r.key)}`;
  const list: string[] = [];
  const vals = r.hours;
  const thr = mode.value === "year" ? 30 : USE;
  for (let i = 0; i < 24; ) {
    if ((vals[i] ?? 0) >= thr) {
      let j = i;
      let s = 0;
      while (j < 24 && (vals[j] ?? 0) >= thr) s += vals[j++];
      list.push(tipRow(props.color, `${hourWord(6 + i)} – ${hourWord(6 + j)}`, dur(s)));
      i = j;
    } else i++;
  }
  showTip(
    e,
    tip(
      tipTitle(name),
      tipRow(null, "一共", r.total > 0 ? dur(r.total) : "没看", { strong: true }),
      ...list.slice(0, 8),
      r.reference && mode.value === "day" ? tipSub("前 30 天里看得多的一天") : null,
      r.key.length === 10 && r.total > 0 && !(mode.value === "day" && row.ri === 0) ? tipSub("点一下看这一天") : null,
    ),
  );
}
function click(row: ReturnType<typeof geo>["rows"][number]) {
  if (row.r.key.length !== 10 || row.r.total <= 0 || (mode.value === "day" && row.ri === 0)) return;
  hideTip();
  emit("day", row.r.key);
}
</script>

<template>
  <DCard :title="title" :desc="desc" :foot="foot" :busy="busy">
    <template #default="{ w, h }">
      <svg :width="w" :height="h">
        <template v-for="G in [geo(w, h)]" :key="'g'">
          <template v-for="row in G.rows" :key="'z' + row.r.key">
            <rect v-if="row.wkend" x="0" :y="row.y" :width="w" :height="row.rh" class="wkend" />
          </template>
          <template v-for="gl in G.grid" :key="gl.x">
            <line :x1="gl.x" :x2="gl.x" y1="0" :y2="h - G.AXH" :class="gl.cls" />
            <text v-if="gl.label" class="ax" :x="gl.x" :y="h - 3" :text-anchor="gl.anchor">{{ gl.label }}</text>
          </template>
          <g v-for="row in G.rows" :key="row.r.key">
            <line v-if="row.div != null" x1="0" :x2="w" :y1="row.div" :y2="row.div" class="divl" />
            <line v-if="G.M === 'month' && !row.r.total" :x1="G.plotX" :x2="G.plotX + G.plotW" :y1="row.yc" :y2="row.yc" class="divl" />
            <line v-else :x1="G.plotX" :x2="G.plotX + G.plotW" :y1="row.yc" :y2="row.yc" class="track" />
            <text v-if="G.M === 'month' && row.showLab" :class="['ax', { b: row.wkend }]" :x="G.LBL - 6" :y="row.yc + 3.5" text-anchor="end">{{ rowLabel(row.r) }}</text>
            <text v-else-if="G.M !== 'month'" :class="row.dim ? 'ph' : ['nm', { b: row.big }]" x="0" :y="row.yc + 4">{{ rowLabel(row.r) }}</text>
            <template v-for="s in row.segs" :key="s.x0">
              <rect :x="s.x0" :y="row.yc - row.bh / 2" :width="s.x1 - s.x0" :height="row.bh" :rx="Math.min(row.bh / 2, 5)" :fill="s.fill" :opacity="row.op" />
              <text v-if="s.txt" :class="['inl', { dk: s.dk }]" :x="(s.x0 + s.x1) / 2" :y="row.yc + 3.8" text-anchor="middle">{{ s.txt }}</text>
            </template>
            <circle v-for="dt in row.dots" :key="dt.cx" :cx="dt.cx" :cy="row.yc" :r="dt.r" :fill="mix(color, 60)" :opacity="row.op" />
            <text v-if="(G.u >= 9 || row.big) && row.r.total && G.M !== 'month'" :class="row.dim ? 'ph' : 'val'" :x="w" :y="row.yc + 4" text-anchor="end">{{ dur(row.r.total) }}</text>
            <text v-else-if="G.M === 'month' && row.r.total && row.showTot" class="ax" :x="w" :y="row.yc + 3.5" text-anchor="end">{{ dur(row.r.total) }}</text>
            <rect
              class="hit"
              :class="{ click: row.r.key.length === 10 && row.r.total > 0 && !(G.M === 'day' && row.ri === 0) }"
              x="0"
              :y="row.y"
              :width="w"
              :height="row.rh"
              @mousemove="hover($event, row)"
              @mouseleave="hideTip"
              @click="click(row)"
            />
          </g>
          <text v-for="t in G.idle" :key="t.y" class="ph halo" :x="G.plotX + G.plotW / 2" :y="t.y" text-anchor="middle">{{ t.text }}</text>
          <text v-for="t in G.foldLab" :key="'f' + t.y" class="ax" :x="G.LBL - 6" :y="t.y" text-anchor="end">{{ t.text }}</text>
        </template>
      </svg>
    </template>
  </DCard>
</template>
