<script setup lang="ts">
// Footer of the Apps-page list while rows are selected (design 14 §2.6, mock final_filter.png):
// `[−] 已选 3 个 · 改分类 ▾ · 忽略 · 取消 …… 符合 168 个`. The leading box is half-checked (never ✓, so it does not read
// as "all selected"); the right side only appears when a filter is on.
import { ref } from "vue";
import Icon from "../Icon.vue";
import { Popover } from "../ui";
import CatPicker from "./CatPicker.vue";
import type { CatLook } from "./listCols";

defineProps<{
  count: number;
  cats: CatLook[];
  /** Rows matching the filters; null = no filter on (right side hidden). */
  matched: number | null;
  busy?: boolean;
}>();
const emit = defineEmits<{ setCategory: [id: number]; ignore: []; clear: [] }>();
const open = ref(false);
function pick(id: number | null) {
  open.value = false;
  if (id !== null) emit("setCategory", id);
}
</script>

<template>
  <div class="lfoot batch" role="toolbar" aria-label="批量操作">
    <button type="button" class="half" title="取消选择" aria-label="取消选择" @click="emit('clear')">
      <Icon name="minus" :size="10" :stroke="2.8" />
    </button>
    <b class="tnum">已选 {{ count }} 个</b>
    <Popover v-model:open="open" placement="top" align="start" :offset="6">
      <template #trigger="{ toggle }">
        <button type="button" class="bb" :disabled="busy" @click="toggle">改分类<Icon name="down" :size="10" :stroke="2.2" /></button>
      </template>
      <CatPicker :cats="cats" :current="null" check create @pick="pick" />
    </Popover>
    <button type="button" class="bb ghost" :disabled="busy" @click="emit('ignore')">忽略</button>
    <button type="button" class="bb ghost" @click="emit('clear')">取消</button>
    <span class="sp" />
    <span v-if="matched !== null" class="mu tnum">符合 {{ matched }} 个</span>
  </div>
</template>

<style scoped>
.lfoot {
  height: 30px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  margin: 0 4px;
  font-size: 11.5px;
  color: var(--muted-foreground);
  border-top: 1px solid var(--border-soft);
  white-space: nowrap;
}
b {
  color: var(--foreground);
  font-weight: 600;
}
.half {
  display: grid;
  place-items: center;
  width: 14px;
  height: 14px;
  border-radius: 4px;
  background: var(--btn-primary);
  color: var(--btn-primary-foreground);
  flex: none;
  cursor: pointer;
}
.bb {
  height: 22px;
  padding: 0 9px;
  border-radius: 6px;
  background: var(--btn-primary);
  color: var(--btn-primary-foreground);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11.5px;
  cursor: pointer;
}
.bb:hover {
  background: var(--btn-primary-hover);
}
.bb.ghost {
  background: none;
  color: var(--foreground);
  box-shadow: inset 0 0 0 1px var(--border);
}
.bb.ghost:hover {
  background: var(--muted);
}
.bb:disabled {
  opacity: 0.5;
  pointer-events: none;
}
.sp {
  flex: 1;
}
.mu {
  color: var(--muted-foreground);
}
</style>
