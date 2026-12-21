<script setup lang="ts">
// Link groups editor, rendered as grouped rows inside a SettingSection: one row per group (name field, member
// count, delete) with its process list underneath, then a quiet「新建关联」row. Each group carries a palette colour
// square (var(--chart-N), re-themed live) and a flat member bar (11-shadcn-bento horizontal bar, 4px radius).
// Mutates the bound array in place (deep-watched by Settings).
import type { Link } from "../../lib/api";
import { confirm } from "../../lib/ui";
import { IconButton, Input } from "../ui";
import Icon from "../Icon.vue";
import StringList from "../StringList.vue";
import SettingRow from "./SettingRow.vue";

const chartVar = (i: number) => `var(--chart-${(i % 8) + 1})`;
const maxMembers = () => Math.max(2, ...links.value.map((l) => l.ProcessList.length));

const links = defineModel<Link[]>({ required: true });

function nextName(): string {
  let n = 1;
  while (links.value.some((l) => l.Name === `新的关联${n}`)) n++;
  return `新的关联${n}`;
}
function add() {
  links.value.push({ Name: nextName(), ProcessList: [] });
}
async function remove(i: number) {
  const l = links.value[i];
  if (await confirm("删除关联", `确定删除「${l.Name}」吗？`, { ok: "删除", danger: true })) links.value.splice(i, 1);
}
function dupName(i: number): boolean {
  const n = links.value[i].Name.trim();
  return !n || links.value.some((l, j) => j !== i && l.Name.trim() === n);
}
function state(l: Link): { text: string; cls: string } {
  const n = l.ProcessList.length;
  if (n >= 2) return { text: `${n} 个应用 · 生效中`, cls: "ok" };
  if (n === 1) return { text: "1 个应用 · 至少需要 2 个", cls: "warn" };
  return { text: "空 · 至少需要 2 个", cls: "warn" };
}
</script>

<template>
  <SettingRow
    v-for="(l, i) in links"
    :key="i"
    icon="link"
    :keywords="`关联 ${l.Name} ${l.ProcessList.join(' ')}`"
    stack
  >
    <template #label>
      <i class="gsq" :style="{ background: chartVar(i) }" />
      <Input v-model="l.Name" size="sm" class="name" :maxlength="20" :invalid="dupName(i)" placeholder="关联名称" />
      <span v-if="dupName(i)" class="err">{{ l.Name.trim() ? "名称重复" : "名称不能为空" }}</span>
    </template>
    <template #control>
      <span class="mt" :title="`${l.ProcessList.length} 个应用`">
        <i :style="{ width: (l.ProcessList.length / maxMembers()) * 100 + '%', background: l.ProcessList.length >= 2 ? chartVar(i) : 'var(--warning)' }" />
      </span>
      <span class="st tnum" :class="state(l).cls">{{ state(l).text }}</span>
      <IconButton icon="trash" title="删除关联" size="sm" danger @click="remove(i)" />
    </template>
    <StringList v-model="l.ProcessList" placeholder="进程名，如 Code" :regex="false" empty-text="添加至少两个进程名才会生效" :max-height="88" />
  </SettingRow>
  <SettingRow v-if="!links.length" icon="link" label="还没有关联" description="例如把 Code 与 WindowsTerminal 放在一组，写代码时同时统计终端" />
  <SettingRow keywords="新建关联 添加" clickable class="add" @click="add">
    <template #label><span class="add-l"><Icon name="plus" :size="14" />新建关联</span></template>
  </SettingRow>
</template>

<style scoped>
.gsq {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 3px;
  transition: background-color 200ms;
}
.mt {
  display: block;
  width: 56px;
  height: 8px;
  border-radius: 4px;
  overflow: hidden;
  background: var(--muted);
}
.mt i {
  display: block;
  height: 100%;
  border-radius: 4px;
  transition: width 300ms ease-out, background-color 200ms;
}
.name {
  width: 168px;
  font-weight: var(--fw-semibold);
}
.err {
  font-size: var(--fs-xs);
  color: var(--destructive);
  white-space: nowrap;
}
.st {
  font-size: 12px;
  white-space: nowrap;
}
.st {
  color: var(--muted-foreground);
}
.st.warn {
  color: var(--warning);
}
.add-l {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--foreground);
  font-weight: 500;
}
.add :deep(.chev) {
  display: none;
}
</style>
