<script setup lang="ts">
// Category list used by the Apps-page list: the toolbar 分类 ▾ filter (with 全部分类 + member counts, final_cat.png),
// the inline 分类 cell dropdown and the batch bar 改分类 ▾. 7 px colour dot (black / grey categories → neutral ink),
// 未分类 = hollow ring, always last. Keyboard: ↑/↓ + Enter. `create` adds 新建分类… at the bottom (#160), which emits
// `pick(NEW_CATEGORY)`; the caller opens the editor and assigns the new category.
import { NEW_CATEGORY } from "../../lib/newCategory";
import { computed, onMounted, ref } from "vue";
import Icon from "../Icon.vue";
import type { CatLook } from "./listCols";

const props = withDefaults(
  defineProps<{
    cats: CatLook[];
    /** Checked / highlighted entry; null = 全部分类 (filter) or nothing (pickers). */
    current: number | null;
    /** id → count. When given, entries are ordered by count (未分类 last) and categories with 0 are left out. */
    counts?: Map<number, number> | null;
    /** Show the `全部分类 N` entry (filter mode). */
    allEntry?: boolean;
    allCount?: number;
    /** Check mark instead of a filled highlight (pickers). */
    check?: boolean;
    /** Show 新建分类… at the bottom (pickers that assign a category). */
    create?: boolean;
  }>(),
  { counts: null, allEntry: false, allCount: 0, check: false, create: false },
);
const emit = defineEmits<{ pick: [id: number | null] }>();

const entries = computed(() => {
  let list = props.cats;
  if (props.counts) {
    const c = props.counts;
    list = list
      .filter((x) => (c.get(x.id) ?? 0) > 0)
      .sort((a, b) => (a.id === 0 ? 1 : 0) - (b.id === 0 ? 1 : 0) || (c.get(b.id) ?? 0) - (c.get(a.id) ?? 0) || a.id - b.id);
  } else {
    list = [...list.filter((x) => x.id !== 0), ...list.filter((x) => x.id === 0)];
  }
  return list;
});
const flat = computed<(number | null)[]>(() => [
  ...(props.allEntry ? [null] : []),
  ...entries.value.map((e) => e.id),
  ...(props.create ? [NEW_CATEGORY] : []),
]);
/** Keyboard index of 新建分类… */
const createIdx = computed(() => flat.value.length - 1);
const active = ref(-1);
const root = ref<HTMLElement>();
onMounted(() => {
  active.value = Math.max(0, flat.value.indexOf(props.current));
  root.value?.focus({ preventScroll: true });
});
function onKey(e: KeyboardEvent) {
  const n = flat.value.length;
  if (!n) return;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    active.value = (active.value + (e.key === "ArrowDown" ? 1 : -1) + n) % n;
    root.value?.querySelectorAll<HTMLElement>(".ci")[active.value]?.scrollIntoView({ block: "nearest" });
  } else if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    emit("pick", flat.value[active.value] ?? null);
  }
}
</script>

<template>
  <div ref="root" class="cpk" role="listbox" tabindex="-1" @keydown="onKey">
    <template v-if="allEntry">
      <button
        type="button"
        class="ci"
        role="option"
        :aria-selected="current === null"
        :class="{ on: !check && current === null, act: active === 0 }"
        @mousemove="active = 0"
        @click="emit('pick', null)"
      >
        <span class="nm">全部分类</span>
        <span class="n tnum">{{ allCount }}</span>
      </button>
      <div class="sep" />
    </template>
    <button
      v-for="(c, i) in entries"
      :key="c.id"
      type="button"
      class="ci"
      role="option"
      :aria-selected="current === c.id"
      :class="{ on: !check && current === c.id, act: active === i + (allEntry ? 1 : 0) }"
      @mousemove="active = i + (allEntry ? 1 : 0)"
      @click="emit('pick', c.id)"
    >
      <i class="dot" :class="{ none: c.color === null }" :style="c.color ? { background: c.color } : undefined" />
      <span class="nm">{{ c.name }}</span>
      <span v-if="counts" class="n tnum">{{ counts.get(c.id) ?? 0 }}</span>
      <Icon v-else-if="check && current === c.id" name="check" :size="12" class="ok" />
    </button>
    <template v-if="create">
      <div class="sep" />
      <button
        type="button"
        class="ci new"
        role="option"
        :aria-selected="false"
        :class="{ act: active === createIdx }"
        @mousemove="active = createIdx"
        @click="emit('pick', NEW_CATEGORY)"
      >
        <Icon name="plus" :size="12" class="pl" />
        <span class="nm">新建分类…</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.cpk {
  min-width: 160px;
  max-height: min(420px, calc(100vh - 80px));
  overflow-y: auto;
  overflow-x: hidden;
  outline: none;
}
.ci {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  height: 28px;
  padding: 0 8px;
  border-radius: var(--radius-sm);
  font-size: var(--fs-base);
  color: var(--foreground);
  text-align: left;
  cursor: default;
}
.ci.act {
  background: var(--muted);
}
.ci.on {
  background: var(--muted);
  font-weight: 600;
}
.nm {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.n {
  margin-left: auto;
  font-size: 11px;
  color: var(--subtle-foreground);
}
.ok {
  margin-left: auto;
  color: var(--foreground);
}
.dot {
  flex: none;
  width: 7px;
  height: 7px;
  border-radius: 50%;
}
.new {
  color: var(--muted-foreground);
}
.pl {
  flex: none;
  margin-left: -2px;
}
.dot.none {
  box-shadow: inset 0 0 0 1px var(--subtle-foreground);
}
.sep {
  height: 1px;
  background: var(--border);
  margin: 4px -4px;
}
</style>
