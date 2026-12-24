<script setup lang="ts">
// The list of 1.x (Charts, type List): icon, name with badges, a bar and the time.
import { computed, ref, watch } from "vue";
import { t } from "../../i18n";
import { badgesOf, type Row } from "../data";
import { dur } from "../text";
import Box from "./Box.vue";
import Empty from "./Empty.vue";
import Img from "./Img.vue";
import { roundMax, textWidth } from "./measure";
import Scroll from "./Scroll.vue";
import Wait from "./Wait.vue";

const H = 60;
const props = withDefaults(
  defineProps<{ rows: Row[] | null; icon?: number; search?: boolean; badges?: boolean; /** The page around it scrolls, not the list. */ flat?: boolean; label?: string }>(),
  { icon: 25 },
);
const emit = defineEmits<{ open: [Row]; menu: [MouseEvent, Row] }>();
const key = ref("");
const max = computed(() => roundMax((props.rows ?? []).map((r) => r.value)));
const sorted = computed(() => [...(props.rows ?? [])].sort((a, b) => b.value - a.value));
/** As 1.x searches: in the name and the path or domain, else for a badge. */
const shown = computed(() => {
  const k = key.value.toLowerCase();
  if (!k) return sorted.value;
  return sorted.value.filter((r) => `${r.name}${r.tip}`.toLowerCase().includes(k) || (props.badges && badgesOf(r).some((b) => b.name.includes(k))));
});

// Only the rows in sight exist: a year of websites has thousands.
const scroll = ref<InstanceType<typeof Scroll>>();
const from = ref(0);
const room = ref(12);
function look() {
  const v = scroll.value?.view;
  if (!v || props.flat) return;
  from.value = Math.max(0, Math.floor(v.scrollTop / H) - 3);
  room.value = Math.ceil(v.clientHeight / H) + 7;
}
const part = computed(() => {
  if (props.flat) return { rows: shown.value, top: 0 };
  const a = Math.min(from.value, Math.max(0, shown.value.length - room.value));
  return { rows: shown.value.slice(a, a + room.value), top: a * H };
});
watch(key, () => scroll.value?.view && (scroll.value.view.scrollTop = 0));

function bar(r: Row) {
  const text = dur(r.value);
  return { text, width: `calc((95% - ${textWidth(text)}px) * ${Math.min(1, r.value / max.value)})` };
}
</script>

<template>
  <div class="o-list" data-c="Charts" :class="{ flat }">
    <template v-if="search && (!rows || rows.length)">
      <div class="sum">{{ t("simple.count", { n: rows?.length ?? 0 }) }}</div>
      <Box v-model="key" class="find" icon="Search" :size="14" :placeholder="t('simple.search')" />
    </template>
    <div v-if="!rows">
      <div v-for="i in 3" :key="i" class="row">
        <Wait :w="50" :h="50" :radius="6" />
        <div class="r"><Wait :w="100" :h="12" /><i class="b0" /></div>
      </div>
    </div>
    <Empty v-else-if="!rows.length" />
    <Scroll v-else ref="scroll" class="sc" :unit="H" :pass="flat" @look="look">
      <div role="list" :aria-label="label" :style="{ height: `${shown.length * H}px`, paddingTop: `${part.top}px` }">
        <div v-for="r in part.rows" :key="r.id" role="listitem" class="row on" @click="emit('open', r)" @contextmenu.stop.prevent="emit('menu', $event, r)">
          <span class="ib"><Img :file="r.icon" :size="icon" :radius="0" fit="contain" /></span>
          <div class="r">
            <div class="nm">
              <span class="n o-one" :title="r.name">{{ r.name }}</span>
              <template v-if="badges"><b v-for="b in badgesOf(r)" :key="b.name" :style="{ backgroundColor: b.color }">{{ b.name }}</b></template>
            </div>
            <div class="v"><i :style="{ width: bar(r).width }" /><span>{{ bar(r).text }}</span></div>
          </div>
        </div>
      </div>
    </Scroll>
  </div>
</template>

<style scoped>
.o-list {
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.o-list > * {
  flex: none;
}
.sum {
  font-size: 14px;
  color: var(--o-sub);
}
.find {
  margin: 10px 0;
}
.o-list > .sc {
  flex: 0 1 auto;
}
.flat {
  display: block;
}
.row {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 60px;
  padding: 5px 0;
}
.ib {
  display: grid;
  place-items: center;
  flex: none;
  width: 50px;
  height: 50px;
  border: 2px solid transparent;
  border-radius: 7px;
  background: var(--o-icon-bg) padding-box;
  transition: border-color 0.3s cubic-bezier(0.32, 0, 0.67, 0), background-color 0.3s cubic-bezier(0.32, 0, 0.67, 0);
}
.r {
  flex: 1;
  min-width: 0;
}
.nm {
  display: flex;
  align-items: center;
  font-size: 14px;
  color: var(--o-default);
}
.n {
  transition: color 0.3s cubic-bezier(0.65, 0, 0.35, 1);
}
b {
  flex: none;
  margin-left: 5px;
  padding: 4px 6px;
  border: 2px solid transparent;
  border-radius: 7px;
  background-clip: padding-box;
  font-size: 10px;
  font-weight: 400;
  color: #ffffff;
}
.v {
  display: flex;
  align-items: center;
  height: 15.96px;
}
.v i {
  height: 8px;
  border-radius: 4px;
  background: var(--o-list-bar, var(--o-progress));
  transition: background 0.3s cubic-bezier(0.32, 0, 0.67, 0);
}
.v span {
  margin-left: 5px;
  white-space: nowrap;
  color: var(--o-sub);
  transition: color 0.3s cubic-bezier(0.65, 0, 0.35, 1);
}
.row.on:hover .n,
.row.on:hover .v span {
  color: var(--o-theme);
}
.row.on:hover .v i {
  background: var(--o-theme);
}
.row.on:hover .ib {
  border-color: var(--o-theme);
  background-color: var(--o-hover);
}
.b0 {
  display: block;
  height: 8px;
  margin-top: 6px;
  background: var(--o-wait);
}
</style>
