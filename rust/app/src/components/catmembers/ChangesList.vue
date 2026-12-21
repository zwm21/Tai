<script setup lang="ts">
// 成员的变化 (design 16 §8.2): small heading + up to 6 rows of 28 px, newest first: icon 14 · **name** 开始用 /
// 之后没再用 / 接替了 Old · date (`11/19` this year, `2025/5` before). Click = the member's detail page.
import type { MemberChange } from "../../lib/api";
import { shortName } from "../../lib/catalog";
import AppIcon from "../AppIcon.vue";
import { whenText } from "./members";

const props = defineProps<{
  changes: MemberChange[];
  lookup: (id: number) => { name: string; iconFile: string };
}>();
const emit = defineEmits<{ open: [id: number] }>();

function text(c: MemberChange): { b: string; t: string } {
  const nm = shortName(props.lookup(c.id).name);
  if (c.kind === "first") return { b: nm, t: " 开始用" };
  if (c.kind === "last") return { b: nm, t: " 之后没再用" };
  return { b: nm, t: ` 接替了 ${shortName(props.lookup(c.oldId ?? 0).name)}` };
}
</script>

<template>
  <div class="ev">
    <div class="evh">成员的变化</div>
    <button v-for="c in changes.slice(0, 6)" :key="c.kind + c.id + c.day" type="button" class="evr" :title="lookup(c.id).name" @click="emit('open', c.id)">
      <AppIcon :file="lookup(c.id).iconFile" :name="lookup(c.id).name" :size="14" :radius="3" outline />
      <span class="evt"><b>{{ text(c).b }}</b>{{ text(c).t }}</span>
      <span class="when">{{ whenText(c.day) }}</span>
    </button>
  </div>
</template>

<style scoped>
.ev {
  overflow: hidden;
}
.evh {
  height: 24px;
  margin-top: 6px;
  display: flex;
  align-items: flex-end;
  padding-bottom: 4px;
  font-size: 11px;
  color: var(--subtle-foreground);
  border-top: 1px solid var(--border-soft);
}
.evr {
  width: 100%;
  height: 28px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  white-space: nowrap;
  text-align: left;
  border-radius: 5px;
  color: var(--muted-foreground);
}
.evr:hover {
  background: var(--hover);
}
.evt {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
.evt b {
  font-weight: 600;
  color: var(--foreground);
}
.when {
  flex: none;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
</style>
