<script setup lang="ts">
// 看了哪些页面 (mock vA pages): the period's pages (same title = one row, most time first) as a plain table —
// # · 页面 (sub-domain tag when the section is a sub-domain) · 看了几个小时 · 时长 · 最后一次. Quiet text filters in the
// header: 全部 + the named sections with >= 2 % of the time. The list scrolls (virtualised, fixed 26 px rows): the
// period's pages, then 「以前看过的 · 全部记录」 = every other page of the site's history. Click = open the page in the
// browser; right click = copy the link.
import { computed, ref, watch } from "vue";
import type { PageRow, PageSection } from "../../lib/api";
import { api } from "../../lib/api";
import { hideTip, showTip, tip, tipRow, tipSub, tipTitle } from "../../lib/charts";
import { dur, md, ymdShort } from "../../lib/detail";
import { fail, toast } from "../../lib/store";
import { copyText, openMenu } from "../../lib/ui";
import type { Sel } from "../../lib/time";
import DCard from "./DCard.vue";

const props = defineProps<{
  pages: PageRow[];
  pagesAll: PageRow[];
  sections: PageSection[];
  urlCount: number;
  /** 12/13 · 本周 … */
  ps: string;
  sel: Sel;
  busy?: boolean;
}>();

const sec = ref("");
watch(
  () => props.sections,
  (s) => {
    if (sec.value && !s.some((x) => x.key === sec.value)) sec.value = "";
  },
);
const named = computed(() => {
  const st = props.sections.reduce((a, s) => a + s.secs, 0) || 1;
  return props.sections.filter((s) => s.label && s.secs / st >= 0.02).slice(0, 4);
});
const labelOf = (key: string) => props.sections.find((s) => s.key === key)?.label || "";
const list = computed(() => (sec.value ? props.pages.filter((p) => p.section === sec.value) : props.pages));

const ROW = 26;
const SUBH = 26;
/** One scrolling list: the period's pages first, then 「以前看过的 · 全部记录」 = every other page of all history
 *  (owner 2026-12-19: the list must scroll through the whole history). Section filters apply to both parts. */
type Item = { k: "p"; p: PageRow; i: number } | { k: "o"; p: PageRow } | { k: "h"; n: number };
const older = computed(() => {
  const seen = new Set(list.value.map((p) => p.title));
  const all = sec.value ? props.pagesAll.filter((p) => p.section === sec.value) : props.pagesAll;
  return all.filter((p) => !seen.has(p.title));
});
const items = computed<Item[]>(() => {
  const out: Item[] = list.value.map((p, i) => ({ k: "p", p, i }));
  if (older.value.length) {
    out.push({ k: "h", n: older.value.length });
    for (const p of older.value) out.push({ k: "o", p });
  }
  return out;
});
const tops = computed(() => {
  const t: number[] = [];
  let y = 0;
  for (const it of items.value) {
    t.push(y);
    y += it.k === "h" ? SUBH : ROW;
  }
  return { t, total: y };
});
const scroller = ref<HTMLElement>();
const st = ref(0);
watch([sec, () => props.pages, () => props.pagesAll], () => {
  st.value = 0;
  if (scroller.value) scroller.value.scrollTop = 0;
});
function visible(h: number) {
  const T = tops.value.t;
  const lo = st.value - 8 * ROW;
  const hi = st.value + h + 8 * ROW;
  let i = 0;
  let j = T.length;
  while (i < j) {
    const m = (i + j) >> 1;
    if (T[m] < lo) i = m + 1;
    else j = m;
  }
  const out: { it: Item; top: number }[] = [];
  for (let k = Math.max(0, i - 1); k < T.length && T[k] < hi; k++) out.push({ it: items.value[k], top: T[k] });
  return out;
}
const lastText = (p: PageRow, old: boolean) =>
  props.sel.period === "day" && !old ? `${Number(p.last.slice(11, 13))} 点` : ymdShort(p.last.slice(0, 10));
const tag = (p: PageRow) => (p.section.startsWith("@") ? labelOf(p.section) || p.section.slice(1) : "");

const foot = computed(() => {
  const P = props.pages;
  const tot = P.reduce((a, p) => a + p.secs, 0);
  const top3 = P.slice(0, 3).reduce((a, p) => a + p.secs, 0);
  if (!P.length) return `${props.ps}没有看过网页`;
  return `${props.ps}看了 ${props.urlCount} 个网址 · 前 3 页占 ${Math.round((100 * top3) / Math.max(1, tot))}% · 点一行打开网页`;
});

function hover(e: MouseEvent, p: PageRow, old: boolean) {
  showTip(
    e,
    tip(
      tipTitle(p.title || p.url),
      tipRow(null, old ? "全部记录里看了" : "看了", dur(p.secs), { strong: true }),
      tipRow(null, "看了几个小时", `${p.hours} 个`),
      tipRow(null, "最后一次", `${md(p.last.slice(0, 10))} ${p.last.slice(11, 16)}`),
      tipSub(p.url.length > 70 ? p.url.slice(0, 69) + "…" : p.url),
    ),
  );
}
function open(p: PageRow) {
  hideTip();
  api.openUrl(p.url).catch(fail);
}
function ctx(e: MouseEvent, p: PageRow) {
  e.preventDefault();
  hideTip();
  openMenu(e, [
    { label: "在浏览器打开", icon: "external", run: () => open(p) },
    { label: "复制链接", icon: "copy", run: () => copyText(p.url).then(() => toast("已复制")) },
    { label: "复制标题", icon: "copy", disabled: !p.title, run: () => copyText(p.title).then(() => toast("已复制")) },
  ]);
}
</script>

<template>
  <DCard title="看了哪些页面" desc="同名页面合成一行，按时长排 · 子域名也算在内" :foot="foot" :busy="busy">
    <template v-if="named.length" #right>
      <div class="flt">
        <button type="button" :class="{ on: !sec }" @click="sec = ''">全部</button>
        <button v-for="s in named" :key="s.key" type="button" :class="{ on: sec === s.key }" @click="sec = sec === s.key ? '' : s.key">{{ s.label }}</button>
      </div>
    </template>
    <template #default="{ h }">
      <div class="pg th">
        <span class="no">#</span><span class="pt">页面</span><span class="ph2">看了几个小时</span><span class="pd">时长</span><span class="pl">最后一次</span>
      </div>
      <div v-if="!items.length" class="none">{{ ps }}没有看过网页</div>
      <div v-else ref="scroller" class="pgs scroll-thin" :style="{ height: h - 24 + 'px' }" @scroll.passive="st = ($event.target as HTMLElement).scrollTop">
        <div v-if="!list.length" class="none sm">{{ ps }}没有看过网页 · 下面是全部记录</div>
        <div class="inner" :style="{ height: tops.total + 'px' }">
          <template v-for="{ it, top } in visible(h - 24)" :key="it.k === 'h' ? 'h' : it.k + it.p.url + it.p.title">
            <div v-if="it.k === 'h'" class="pg sub2" :style="{ top: top + 'px' }">
              <span class="no" /><span class="pt">以前看过的 · 全部记录 {{ it.n }} 个</span><span /><span /><span />
            </div>
            <div
              v-else
              class="pg"
              :class="{ old: it.k === 'o' }"
              :style="{ top: top + 'px' }"
              @mousemove="hover($event, it.p, it.k === 'o')"
              @mouseleave="hideTip"
              @click="open(it.p)"
              @contextmenu="ctx($event, it.p)"
            >
              <span class="no">{{ it.k === "p" ? it.i + 1 : "·" }}</span>
              <span class="pt"><span v-if="tag(it.p)" class="tg">{{ tag(it.p) }}</span>{{ it.p.title || it.p.url }}</span>
              <span class="ph2">{{ it.p.hours }}</span>
              <span class="pd"><b>{{ dur(it.p.secs) }}</b></span>
              <span class="pl">{{ lastText(it.p, it.k === "o") }}</span>
            </div>
          </template>
        </div>
      </div>
    </template>
  </DCard>
</template>

<style scoped>
.flt {
  display: flex;
  gap: 10px;
  padding-top: 1px;
  white-space: nowrap;
}
.flt button {
  font-size: 11.5px;
  color: var(--subtle-foreground);
}
.flt button:hover {
  color: var(--foreground);
}
.flt button.on {
  color: var(--foreground);
  font-weight: 600;
}
.pgs {
  overflow-y: auto;
  overflow-x: hidden;
  position: relative;
}
.inner {
  position: relative;
}
.inner .pg {
  position: absolute;
  left: 0;
  right: 0;
}
.pg {
  display: grid;
  grid-template-columns: 22px minmax(0, 1fr) 62px 58px 64px;
  align-items: center;
  gap: 6px;
  height: 26px;
  font-size: 12px;
  border-bottom: 1px solid var(--border-soft);
  cursor: pointer;
}
.pg:not(.th):not(.sub2):hover {
  background: var(--hover);
}
.pg.th {
  height: 24px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border);
  cursor: default;
}
.pg .no {
  color: var(--subtle-foreground);
  font-size: 10.5px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.pg .pt {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pg .ph2,
.pg .pd,
.pg .pl {
  text-align: right;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.pg .ph2,
.pg .pl {
  color: var(--muted-foreground);
}
.pg .pd b {
  font-weight: 600;
}
.pg.sub2 {
  height: 24px;
  font-size: 11px;
  color: var(--muted-foreground);
  border-bottom: 1px solid var(--border);
  align-items: end;
  padding-bottom: 3px;
  cursor: default;
}
.pg.old .pt {
  color: var(--muted-foreground);
}
.pg.old .pd b {
  font-weight: 500;
}
.tg {
  font-size: 10.5px;
  color: var(--muted-foreground);
  box-shadow: inset 0 0 0 1px var(--border);
  border-radius: 4px;
  padding: 0 5px;
  margin-right: 6px;
}
.none.sm {
  padding: 8px 0;
  font-size: 11.5px;
}
.none {
  padding: 18px 0;
  text-align: center;
  font-size: 12px;
  color: var(--subtle-foreground);
}
@media (max-width: 1299px) {
  .pg {
    grid-template-columns: 22px minmax(0, 1fr) 54px 50px 54px;
    font-size: 11.5px;
  }
}
</style>
