<script setup lang="ts">
// Left column, bottom 常和它一起用的 (vA gen.py partners()): one row per app that was in use in the same hours — icon,
// name, a meter (share of this app's hours, bar in the partner's icon colour) with a thin 平时 tick, the shared hours,
// and ×N against 平时 ("新" when it was never there). Row height follows the card; click a row → that app's page.
import { computed } from "vue";
import { useRouter } from "vue-router";
import type { App, CoList, WebSite } from "../../lib/api";
import { displayName, siteName } from "../../lib/actions";
import { showTip, tip, tipIconTitle, tipRow, tipSub } from "../../lib/charts";
import { coMultiplier, isPeriodWindow, periodShort, windowWord, type DetailKind } from "../../lib/detail";
import { itemColor } from "../../lib/iconColor";
import { selToQuery, type Sel } from "../../lib/time";
import AppIcon from "../AppIcon.vue";
import DCard from "./DCard.vue";
import { narrow, shortName, tw, type FootPart } from "./geo";

const props = defineProps<{
  kind: DetailKind;
  sel: Sel;
  co: CoList;
  apps: App[];
  sites: WebSite[];
  busy?: boolean;
}>();
const router = useRouter();
const appBy = computed(() => new Map(props.apps.map((a) => [a.id, a])));
const siteBy = computed(() => new Map(props.sites.map((s) => [s.id, s])));

interface Row {
  id: number;
  name: string;
  file: string;
  color: string;
  hours: number;
  share: number;
  base: number | null;
  mult: string | null;
  up: boolean;
}
const rows = computed<Row[]>(() => {
  const n = Math.max(1, props.co.hours);
  return props.co.rows.map((r, i) => {
    const it = props.kind === "site" ? siteBy.value.get(r.id) : appBy.value.get(r.id);
    const name = it ? (props.kind === "site" ? siteName(it as WebSite) : displayName(it as App)) : `#${r.id}`;
    const file = it?.iconFile ?? "";
    const share = r.hours / n;
    const mult = coMultiplier(share, r.base);
    return { id: r.id, name, file, color: itemColor(file, null, i, name), hours: r.hours, share, base: r.base, mult, up: mult === "新" || (r.base != null && r.base > 0 && share / r.base >= 1.5) };
  });
});
const win = computed(() => {
  const p = periodShort(props.sel);
  if (isPeriodWindow(props.sel, props.co.from, props.co.to)) return p;
  const w = windowWord(props.co.from, props.co.to);
  return /–/.test(w) && props.sel.period !== "custom" ? p : w;
});
const thr = computed(() => (props.kind === "site" ? 3 : 5));
const desc = computed(
  () => `${win.value}，同一小时${props.co.light ? "都打开过" : narrow.value ? `都用 ${thr.value} 分钟+` : `都用了 ${thr.value} 分钟以上`} · 竖线 = 平时`,
);
const foot = computed<FootPart[]>(() => {
  const r0 = rows.value[0];
  const nm = r0 ? (narrow.value ? shortName(r0.name) : r0.name) : "";
  if (narrow.value && r0) return [`${props.co.hours} 个小时里 ${Math.round(r0.share * 100)}% 也开着 ${nm}`];
  return [`它${props.kind === "site" ? "看" : "用"}到的 ${props.co.hours} 个小时里` + (r0 ? `，${Math.round(r0.share * 100)}% 也开着 ${nm}` : "")];
});

function fit(w: number, h: number) {
  const base = narrow.value ? 24 : 26;
  const n = Math.max(1, Math.floor((h - 4) / base));
  const list = rows.value.slice(0, n);
  const rh = list.length >= 3 ? Math.min(32, (h - 4) / list.length) : base;
  const top = Math.max(0.01, ...list.map((r) => r.share));
  // narrow: short names (Chrome, Telegram), no multiplier column, a 50 px meter — the name gets the room
  const nar = narrow.value || w < 250;
  const nm = (r: Row) => (nar ? shortName(r.name) : r.name);
  const fixed = nar ? 16 + 50 + 38 + 3 * 6 : 158;
  const nw = Math.max(40, Math.min(140, w - fixed, Math.max(40, ...list.map((r) => tw(nm(r), 12))) + 4));
  const gtc = nar ? `16px ${nw}px minmax(50px, 1fr) 38px` : `16px ${nw}px minmax(0, 1fr) 38px 30px`;
  return { list, rh, top, nw, nar, nm, gtc };
}
function open(r: Row) {
  router.push({ path: `/${props.kind === "site" ? "site" : "app"}/${r.id}`, query: selToQuery(props.sel, "p", "week") });
}
function hover(ev: MouseEvent, r: Row) {
  showTip(
    ev,
    tip(
      tipIconTitle(r.name, r.file, props.kind),
      tipRow(r.color, "一起用的小时", `${r.hours} 时 · ${Math.round(r.share * 100)}%`, { strong: true }),
      r.base != null && tipRow(null, "平时", `${Math.round(r.base * 100)}%`, { muted: true }),
      tipSub("点一下看它"),
    ),
  );
}
</script>

<template>
  <DCard :desc="desc" :foot="foot" :busy="busy">
    <template #title>{{ kind === "site" ? "同时在看的网站" : "常和它一起用的" }}</template>
    <template #default="{ w, h }">
      <div v-if="!rows.length" class="empty">这段时间没和别的一起用过</div>
      <div v-else class="prs">
        <template v-for="F in [fit(w, h)]" :key="'f'">
          <button
            v-for="r in F.list"
            :key="r.id"
            type="button"
            class="pr"
            :style="{ height: F.rh + 'px', gridTemplateColumns: F.gtc }"
            @click="open(r)"
            @mousemove="hover($event, r)"
          >
            <AppIcon :file="r.file" :name="r.name" :size="16" :radius="kind === 'site' ? 8 : 4" />
            <span class="pn">{{ F.nm(r) }}</span>
            <span class="pb">
              <i :style="{ width: Math.max(2, (100 * r.share) / F.top) + '%', background: r.color }" />
              <b v-if="r.base != null" class="tk" :style="{ left: Math.min(100, (100 * r.base) / F.top) + '%' }" />
            </span>
            <span class="pv"><b>{{ r.hours }}</b><span class="m"> 时</span></span>
            <span v-if="!F.nar" class="mx" :class="{ up: r.up }">{{ r.mult ?? "" }}</span>
          </button>
        </template>
      </div>
    </template>
  </DCard>
</template>

<style scoped>
.prs {
  display: flex;
  flex-direction: column;
  padding-top: 2px;
}
.pr {
  display: grid;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  text-align: left;
  border-radius: 4px;
  margin: 0 -4px;
  padding: 0 4px;
  color: var(--foreground);
}
.pr:hover {
  background: var(--hover);
}
.pn {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pb {
  position: relative;
  height: 6px;
  border-radius: 3px;
  background: var(--muted);
}
.pb i {
  display: block;
  height: 100%;
  border-radius: 3px;
  opacity: 0.85;
}
.pb .tk {
  position: absolute;
  top: -3px;
  width: 1.5px;
  height: 12px;
  margin-left: -0.75px;
  background: var(--foreground);
  opacity: 0.55;
  border-radius: 1px;
}
.pv {
  text-align: right;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.pv b {
  font-weight: 600;
}
.pv .m {
  font-size: 10.5px;
  color: var(--muted-foreground);
}
.mx {
  font-size: 10.5px;
  color: var(--muted-foreground);
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.mx.up {
  color: var(--primary-text);
}
.empty {
  color: var(--subtle-foreground);
  font-size: 12px;
  padding: 10px 0;
}
</style>
