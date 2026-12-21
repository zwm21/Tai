<script setup lang="ts">
// 成员页左上 · 身份 + 事实 (design 16 §8.1, mock cat_rd2/combo gen.py facts_card): category emoji 30 · name (16/600) +
// colour dot · muted "应用分类 · 颜色 #f34971" · 编辑 (CategoryEditor) · ⋯ (删除分类 / 新建分类); then 8 key/value
// rows of 30 px (sites: 7, no 目录匹配). Period words come from lib/categories catWords (§9).
import { computed } from "vue";
import { iconUrl, type CatalogKind, type Category } from "../../lib/api";
import type { AnyCategory, CatInfo, CatWords } from "../../lib/categories";
import { openMenu } from "../../lib/ui";
import Icon from "../Icon.vue";
import { Button, IconButton } from "../ui";
import { narrow } from "../appdetail/geo";
import { durBig, durx, ymdText, type MRow } from "./members";

const props = defineProps<{
  kind: CatalogKind;
  info: CatInfo;
  /** The stored category (null = 未分类). */
  cat: AnyCategory | null;
  rows: MRow[];
  words: CatWords;
  /** Seconds of every app / site in the period (the 占比 denominator). */
  allPeriod: number;
}>();
const emit = defineEmits<{ edit: []; remove: []; create: [] }>();

const noun = computed(() => (props.kind === "app" ? "应用" : "网站"));
const records = computed(() => props.rows.reduce((s, r) => s + r.ids.length, 0));
const used = computed(() => props.rows.filter((r) => r.period > 0).length);
const period = computed(() => props.rows.reduce((s, r) => s + r.period, 0));
const prev = computed(() => props.rows.reduce((s, r) => s + r.prev, 0));
const total = computed(() => props.rows.reduce((s, r) => s + r.total, 0));
const first = computed(() => props.rows.reduce((m, r) => (r.firstDay && (!m || r.firstDay < m) ? r.firstDay : m), ""));
const top = computed(() => props.rows.find((r) => r.period > 0) ?? null);
const dirMatch = computed(() => (props.kind === "app" && props.cat ? !!(props.cat as Category).isDirectoryMatch : false));

interface Fact { k: string; v: string; b?: boolean; up?: string; m?: string }
const facts = computed<Fact[]>(() => {
  const w = props.words;
  const p = period.value;
  const q = prev.value;
  const out: Fact[] = [
    { k: "成员", v: `${records.value} 个 · ${w.pw}用了 ${used.value} 个` },
    p > 0 ? { k: w.pw, v: durx(p), b: true } : { k: w.pw, v: "", m: "没用" },
    q > 0
      ? { k: w.prev, v: durx(q), up: p >= 1.5 * q ? ` · 现在是 ${(p / q).toFixed(1)} 倍` : undefined }
      : { k: w.prev, v: "", m: "没用" },
    { k: `占${w.pw}全部${noun.value}`, v: props.allPeriod > 0 ? `${Math.round((100 * p) / props.allPeriod)}%` : "—" },
    { k: "一共", v: total.value > 0 ? durBig(total.value) : "0" },
    { k: "最早一条记录", v: ymdText(first.value) },
    top.value ? { k: `${w.pw}用得最多`, v: `${top.value.short} ${durx(top.value.period)}` } : { k: `${w.pw}用得最多`, v: "", m: "—" },
  ];
  if (props.kind === "app" && props.cat) out.push(dirMatch.value ? { k: "目录匹配", v: "开了" } : { k: "目录匹配", v: "", m: "没开 · 在编辑里设置" });
  return out;
});

const emoji = computed(() => iconUrl(props.info.iconFile));
const colorText = computed(() => (props.cat?.color ? props.cat.color.toLowerCase() : ""));
function more(ev: MouseEvent) {
  openMenu(ev, [
    { label: "删除分类", icon: "trash", danger: true, disabled: !props.cat, run: () => emit("remove") },
    { label: "新建分类", icon: "plus", run: () => emit("create") },
  ]);
}
</script>

<template>
  <section class="fc" :class="{ nar: narrow }">
    <div class="idh">
      <img v-if="emoji" class="emo" :src="emoji" width="30" height="30" alt="" />
      <span v-else class="emo none"><Icon :name="cat ? 'tag' : 'inbox'" :size="16" /></span>
      <div class="idt">
        <div class="idn">
          <span class="truncate" :title="info.name">{{ info.name }}</span>
          <i class="dot" :style="{ background: info.color }" />
        </div>
        <div class="sub truncate">
          {{ kind === "app" ? "应用分类" : "网站分类" }}<template v-if="colorText"> · 颜色 {{ colorText }}</template>
          <template v-if="!cat"> · 还没归类的都在这里</template>
        </div>
      </div>
      <template v-if="cat">
        <Button size="sm" icon="edit" :title="narrow ? '编辑分类' : undefined" @click="emit('edit')">{{ narrow ? "" : "编辑" }}</Button>
        <IconButton icon="more" size="sm" variant="outline" title="更多" @click="more" />
      </template>
    </div>
    <div class="facts">
      <div v-for="f in facts" :key="f.k" class="fr">
        <span class="k">{{ f.k }}</span>
        <span class="v" :title="f.v + (f.up ?? '') + (f.m ?? '')">
          <b v-if="f.b">{{ f.v }}</b><template v-else>{{ f.v }}</template><span v-if="f.up" class="up">{{ f.up }}</span><span v-if="f.m" class="m">{{ f.m }}</span>
        </span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.fc {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--card);
  color: var(--card-foreground);
  border: 1px solid var(--card-border);
  border-radius: 8px;
  box-shadow: var(--shadow-card);
}
.idh {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 14px 14px 10px;
  min-width: 0;
}
.emo {
  flex: none;
  width: 30px;
  height: 30px;
  display: block;
}
.emo.none {
  display: grid;
  place-items: center;
  border-radius: 50%;
  border: 1.3px dashed var(--muted-foreground);
  color: var(--muted-foreground);
}
.idt {
  flex: 1;
  min-width: 0;
}
.idn {
  font-size: 16px;
  font-weight: 600;
  line-height: 21px;
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  white-space: nowrap;
}
.dot {
  flex: none;
  width: 11px;
  height: 11px;
  border-radius: 50%;
}
.sub {
  font-size: 11px;
  line-height: 15px;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.facts {
  flex: 1;
  min-height: 0;
  padding: 2px 14px 6px;
  overflow: hidden;
}
.fr {
  height: 30px;
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  font-size: 12px;
  white-space: nowrap;
  border-bottom: 1px solid var(--border-soft);
}
.nar .fr {
  font-size: 11.5px;
}
.fr:last-child {
  border-bottom: 0;
}
.fr .k {
  flex: none;
  color: var(--muted-foreground);
}
.fr .v {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}
.fr .v b {
  font-weight: 600;
}
.fr .up {
  color: var(--primary-text);
  font-size: 11px;
}
.fr .m {
  color: var(--muted-foreground);
}
</style>
