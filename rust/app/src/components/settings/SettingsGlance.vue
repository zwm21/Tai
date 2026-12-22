<script setup lang="ts">
// Right-hand「一览」column (wide screens, 12-dense-varied §3 density / §2 colour):
//   1. dashboard-01 KPI card pair (近 30 天 应用 / 网站 日均): colour square + label, Δ badge top-right, 18px number,
//      sparkline (line + light fill) in the series colour, one-line shadcn footer.
//   2. "Radar Chart" card: 近 12 周 weekday averages (7 axes 一…日, apps in --chart-1, web in --chart-2), footer =
//      busiest weekday.
//   3. dashboard-01 table card: the current state of every section (each row jumps to its section).
// Read-only; edits happen in the groups. Data colours are CSS vars (--primary / --web) → re-themed live.
import { computed } from "vue";
import type { AppInfo, Config } from "../../lib/api";
import { state } from "../../lib/store";
import { addDays, change, today, ymd } from "../../lib/time";
import { durShort } from "../../lib/charts";
import Icon from "../Icon.vue";
import Sparkline from "../charts/Sparkline.vue";
import RadarChart, { type RadarSeries } from "../charts/RadarChart.vue";
import DeltaBadge from "./DeltaBadge.vue";
import CardTrend from "./CardTrend.vue";
import { sliceDays, useUsage } from "./usage";

const props = defineProps<{ cfg: Config; info: AppInfo | null }>();
const emit = defineEmits<{ go: [id: string] }>();

const usage = useUsage();
const loading = computed(() => usage.loading.value);

// ------------------------------------------------------------------ KPIs (last 30 days vs the 30 before)
const win = computed(() => usage.window(30));
const sum = (rows: { app: number; web: number }[], k: "app" | "web") => rows.reduce((s, r) => s + r[k], 0);
const kpis = computed(() => {
  const { cur, prev } = win.value;
  const mk = (k: "app" | "web", label: string, color: string, go: string) => {
    const c = sum(cur, k);
    const p = sum(prev, k);
    const avg = cur.length ? c / cur.length : 0;
    const pavg = prev.length ? p / prev.length : 0;
    const delta = change(c, p);
    const diff = avg - pavg;
    const trend =
      delta === null
        ? { text: "前 30 天没有记录", dir: "flat" as const }
        : Math.abs(diff) < 60
          ? { text: "与前 30 天基本持平", dir: "flat" as const }
          : { text: `比前 30 天日均${diff > 0 ? "多" : "少"} ${durShort(Math.abs(diff))}`, dir: diff > 0 ? ("up" as const) : ("down" as const) };
    return { k, label, color, go, avg, delta, trend, spark: cur.map((r) => r[k]), total: c };
  };
  return [mk("app", "应用 · 日均", "var(--chart-1)", "data"), mk("web", "网站 · 日均", "var(--chart-2)", "web")];
});

// ------------------------------------------------------------------ weekday bars (last 12 full weeks)
const WD = ["一", "二", "三", "四", "五", "六", "日"];
const weekday = computed(() => {
  const t = today();
  const rows = sliceDays(usage.days.value, ymd(addDays(t, -84)), ymd(addDays(t, -1)));
  const app = new Array(7).fill(0);
  const web = new Array(7).fill(0);
  const n = new Array(7).fill(0);
  for (const r of rows) {
    const d = (new Date(r.date + "T00:00:00").getDay() + 6) % 7;
    app[d] += r.app;
    web[d] += r.web;
    n[d]++;
  }
  return { app: app.map((v, i) => (n[i] ? v / n[i] : 0)), web: web.map((v, i) => (n[i] ? v / n[i] : 0)) };
});
const WEEK_TITLES = WD.map((d) => `周${d}`);
const radar = computed<RadarSeries[]>(() => [
  { key: "app", name: "应用", values: weekday.value.app, color: "var(--chart-1)" },
  ...(weekday.value.web.some((v) => v > 0) ? [{ key: "web", name: "网站", values: weekday.value.web, color: "var(--chart-2)" }] : []),
]);
const busiest = computed(() => {
  const w = weekday.value.app;
  const m = Math.max(...w);
  if (!(m > 0)) return null;
  const i = w.indexOf(m);
  const avg = w.reduce((s, v) => s + v, 0) / 7;
  return { day: WD[i], v: m, pct: avg > 0 ? Math.round(((m - avg) / avg) * 100) : 0 };
});

// ------------------------------------------------------------------ state table
const STATUS: Record<string, { t: string; c: string }> = {
  tracking: { t: "正在记录", c: "var(--success)" },
  idle: { t: "空闲", c: "var(--subtle-foreground)" },
  away: { t: "离开中", c: "var(--warning)" },
  locked: { t: "已锁屏", c: "var(--subtle-foreground)" },
  paused: { t: "已暂停记录", c: "var(--negative)" },
  error: { t: "记录出错", c: "var(--destructive)" },
};
const st = computed(() => STATUS[state.status.state] ?? STATUS.idle);
const THEME = ["浅色", "深色", "跟随系统"];
const PAGE = ["概览", "应用", "网站", "分类"];

const web = computed(() => {
  if (!props.cfg.General.IsWebEnabled) return { t: "已关闭", c: "var(--subtle-foreground)" };
  if (!props.info) return { t: "检测中…", c: "var(--subtle-foreground)" };
  if (props.info.webServerRunning) return { t: "运行中", c: "var(--success)" };
  if (props.info.sandbox) return { t: "测试实例", c: "var(--subtle-foreground)" };
  const t = props.info.webError === "inUse" ? "端口被占用" : props.info.webError === "reserved" ? "端口被系统保留" : "未启动";
  return { t, c: "var(--destructive)" };
});
const links = computed(() => {
  const all = props.cfg.Links;
  return { n: all.length, live: all.filter((l) => l.ProcessList.length >= 2).length };
});
const b = computed(() => props.cfg.Behavior);
const rules = computed(
  () => b.value.IgnoreProcessList.length + b.value.IgnoreURLList.length + (b.value.IsWhiteList ? b.value.ProcessWhiteList.length : 0),
);

interface Row {
  k: string;
  v: string;
  go: string;
  dot?: string;
  sw?: string;
}
const rows = computed<Row[]>(() => [
  { k: "记录", v: st.value.t, dot: st.value.c, go: "behavior" },
  { k: "网站服务", v: web.value.t, dot: web.value.c, go: "web" },
  { k: "离开停止", v: b.value.IsSleepWatch ? "开启" : "关闭", go: "behavior" },
  { k: "过滤规则", v: `${rules.value} 条`, go: "behavior" },
  { k: "白名单", v: b.value.IsWhiteList ? `${b.value.ProcessWhiteList.length} 条` : "关闭", go: "behavior" },
  { k: "关联", v: links.value.n ? `${links.value.live}/${links.value.n} 组生效` : "无", go: "links" },
  { k: "主题", v: THEME[props.cfg.General.Theme] ?? "跟随系统", go: "appearance" },
  { k: "默认页面", v: PAGE[props.cfg.General.StartPage] ?? "概览", go: "general" },
  {
    k: "开机自启",
    v: props.cfg.General.IsStartatboot ? (props.cfg.General.IsStartupShowMainWindow ? "开启" : "仅托盘") : "关闭",
    go: "startup",
  },
]);
</script>

<template>
  <aside class="gl" aria-label="设置一览">
    <!-- KPI cards (dashboard-01) -->
    <button v-for="c in kpis" :key="c.k" type="button" class="card kpi" @click="emit('go', c.go)">
      <div class="k-top">
        <span class="k-l"><i class="sq" :style="{ background: c.color }" />{{ c.label }}</span>
        <DeltaBadge v-if="!loading" :delta="c.delta" title="近 30 天较前 30 天" />
      </div>
      <div class="k-v tnum">{{ loading ? "…" : durShort(c.avg) }}</div>
      <div class="k-sp"><Sparkline :values="c.spark" :height="26" :color="c.color" :area-opacity="0.18" :dot="false" /></div>
      <CardTrend
        :text="loading ? '载入中…' : c.trend.text"
        :dir="c.trend.dir"
        :sub="loading ? '' : `近 30 天合计 ${durShort(c.total)}`"
      />
    </button>

    <!-- Radar Chart -->
    <section class="card wk">
      <header class="c-h">
        <h3 class="c-t">每周节律</h3>
        <p class="c-d">近 12 周 · 每个星期几的日均</p>
      </header>
      <div class="wk-plot">
        <RadarChart
          v-if="!loading"
          :axes="WD"
          :series="radar"
          :titles="WEEK_TITLES"
          :height="168"
          empty-text="还没有记录"
        />
      </div>
      <footer class="c-f">
        <CardTrend
          v-if="busiest"
          :text="`周${busiest.day}最忙，日均 ${durShort(busiest.v)}`"
          :dir="busiest.pct > 0 ? 'up' : 'flat'"
          :sub="busiest.pct > 0 ? `比一周平均高 ${busiest.pct}%` : '一周各天差不多'"
        />
        <CardTrend v-else text="还没有足够的记录" sub="近 12 周" />
      </footer>
    </section>

    <!-- state table (dashboard-01 table) -->
    <section class="card tbl">
      <div class="th">
        <span>项目</span>
        <span>状态</span>
      </div>
      <button v-for="r in rows" :key="r.k" type="button" class="tr" @click="emit('go', r.go)">
        <span class="k">{{ r.k }}</span>
        <span class="v ellipsis" :title="r.v">
          <span v-if="r.dot" class="dot" :style="{ background: r.dot }" />
          <span v-if="r.sw" class="sw" :style="{ background: r.sw }" />
          {{ r.v }}
        </span>
        <Icon name="right" :size="12" class="chev" />
      </button>
    </section>
  </aside>
</template>

<style scoped>
.gl {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
}
.card {
  border: 1px solid var(--card-border, var(--border));
  border-radius: var(--card-radius);
  background: var(--card);
  color: var(--card-foreground, var(--foreground));
  min-width: 0;
}

/* KPI card */
.kpi {
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  padding: 10px 12px;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--dur-1);
}
.kpi:hover {
  border-color: color-mix(in oklab, var(--border) 60%, var(--muted-foreground));
}
.kpi:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 1px;
}
.k-top {
  display: flex;
  align-items: center;
  gap: 8px;
}
.k-l {
  flex: 1;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  color: var(--muted-foreground);
}
.sq {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  transition: background-color 200ms;
}
.k-v {
  font-size: 18px;
  font-weight: 700;
  line-height: 24px;
  letter-spacing: -0.02em;
  color: var(--foreground);
}
.k-sp {
  height: 26px;
  margin: 0 -2px 2px;
}

/* chart card */
.wk {
  padding: 10px 12px;
}
.c-t {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 18px;
}
.c-d {
  margin: 1px 0 0;
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
}
.wk-plot {
  height: 168px;
  margin-top: 2px;
}
.c-f {
  margin-top: 6px;
}

/* table card */
.tbl {
  overflow: hidden;
}
.th {
  display: flex;
  justify-content: space-between;
  height: 26px;
  align-items: center;
  padding: 0 28px 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--muted);
  font-size: 11px;
  font-weight: 500;
  color: var(--foreground);
}
.tr {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 26px;
  padding: 0 10px 0 12px;
  border: 0;
  border-bottom: 1px solid var(--border);
  background: transparent;
  font-size: 12px;
  text-align: left;
  transition: background var(--dur-1);
}
.tr:last-child {
  border-bottom: 0;
}
.tr:hover {
  background: color-mix(in oklab, var(--muted) 50%, transparent);
}
.k {
  flex: none;
  width: 60px;
  color: var(--muted-foreground);
}
.v {
  flex: 1;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  font-weight: 500;
  color: var(--foreground);
}
.dot {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
}
.sw {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 3px;
  transition: background-color 200ms;
}
.chev {
  flex: none;
  color: var(--muted-foreground);
}
</style>
