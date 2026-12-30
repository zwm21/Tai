<script lang="ts">
// 数据 › 存储占用: what Tai takes on the disk as one bar, the kinds below it with their size and share, and 清理. Measured
// when the row comes into sight, and again after what changes it: the indexes of the database are read for it.

/** 清理 goes on when the page is left, and the row that is there afterwards shows what came of it. */
const usage = ref<StorageUsage | null>(null);
const busy = ref<"" | "clean" | "copies">("");
</script>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../../i18n";
import { api, dataGen, type StorageKind, type StorageUsage } from "../../lib/api";
import { fileSize } from "../../lib/backup";
import { hideTip, showTip, tip, tipRow } from "../../lib/charts";
import { fail, state, toast } from "../../lib/store";
import { confirm } from "../../lib/ui";
import { Button, Skeleton } from "../ui";
import SettingRow from "./SettingRow.vue";

/** A kind keeps its colour whatever its size. */
const COLORS: Record<StorageKind, string> = {
  icons: "var(--chart-1)",
  records: "var(--chart-2)",
  indexes: "var(--chart-3)",
  copies: "var(--chart-4)",
  backups: "var(--chart-5)",
  page: "var(--chart-7)",
  program: "var(--chart-8)",
  free: "var(--chart-6)",
  other: "var(--muted-foreground)",
};
const percent = (x: number) => (x < 0.01 ? "<1%" : `${Math.round(x * 100)}%`);
const root = ref<HTMLElement>();
const parts = computed(() =>
  (usage.value?.parts ?? []).map((p) => ({
    ...p,
    name: t(`set.storage.${p.key}`),
    size: fileSize(p.bytes),
    share: percent(p.bytes / (usage.value!.total || 1)),
    color: COLORS[p.key],
  })),
);
const enter = (e: MouseEvent, p: (typeof parts.value)[number]) => showTip(e, tip(tipRow(p.color, p.name, `${p.size} · ${p.share}`)));

async function measure() {
  if (busy.value) return;
  try {
    const u = await api.storageUsage();
    if (!busy.value) usage.value = u;
  } catch (e) {
    fail(e);
  }
}
const inSight = ref(false);
let seen: IntersectionObserver | undefined;
onMounted(() => {
  seen = new IntersectionObserver((es) => (inSight.value = es[es.length - 1].isIntersecting));
  if (root.value) seen.observe(root.value);
});
watch([inSight, dataGen, () => state.backup?.running], () => {
  if (inSight.value && !state.backup?.running) void measure();
});
onBeforeUnmount(() => {
  seen?.disconnect();
  hideTip();
});

/** What was done before an error is done. */
async function run(what: "clean" | "copies", f: () => Promise<void>) {
  busy.value = what;
  let ok = false;
  try {
    await f();
    ok = true;
  } catch (e) {
    fail(e);
  } finally {
    busy.value = "";
  }
  if (!ok) await measure();
}
const clean = () =>
  run("clean", async () => {
    const r = await api.storageClean();
    usage.value = r.usage;
    toast(r.freed >= 1024 * 1024 ? t("set.storage.cleaned", { size: fileSize(r.freed) }) : t("set.storage.nothing"));
  });
async function dropCopies() {
  if (!(await confirm(t("set.storage.copies"), t("set.storage.copies.ask"), { ok: t("common.delete"), danger: true }))) return;
  await run("copies", async () => {
    usage.value = await api.storageDropCopies();
    toast(t("common.deleted"));
  });
}
</script>

<template>
  <SettingRow icon="database" :label="t('set.storage')" :keywords="t('set.storage.kw')">
    <template #description>
      <span class="tnum">{{ usage ? t("set.storage.total", { size: fileSize(usage.total) }) : "…" }}</span>
    </template>
    <template #control>
      <Button size="sm" :loading="busy === 'clean'" :disabled="!usage || !!busy || state.backup?.running" @click="clean">{{ t("set.storage.clean") }}</Button>
    </template>
    <div ref="root" class="st">
      <Skeleton v-if="!usage" :height="14" />
      <div v-else class="bar" @mouseleave="hideTip()">
        <i v-for="p in parts" :key="p.key" :style="{ flexGrow: p.bytes, background: p.color }" @mousemove="enter($event, p)" />
      </div>
      <div class="list">
        <div v-for="p in parts" :key="p.key" class="p">
          <i class="sq" :style="{ background: p.color }" />
          <span class="n">{{ p.name }}</span>
          <Button v-if="p.key === 'copies'" size="sm" variant="ghost" class="del" :loading="busy === 'copies'" :disabled="!!busy" @click="dropCopies">{{ t("common.delete") }}</Button>
          <span class="v tnum">{{ p.size }}</span>
          <span class="s tnum">{{ p.share }}</span>
        </div>
      </div>
    </div>
  </SettingRow>
</template>

<style scoped>
.st {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  margin-top: 2px;
}
.bar {
  display: flex;
  gap: 2px;
  height: 14px;
  border-radius: var(--radius-sm, 4px);
  overflow: hidden;
}
.bar i {
  flex: 0 1 0;
  min-width: 2px;
  transition: flex-grow 400ms ease-out, background-color 200ms;
}
.list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: 0 24px;
}
.p {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  height: 24px;
  font-size: 11px;
  color: var(--foreground);
}
.sq {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  transition: background-color 200ms;
}
.n {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.v {
  flex: none;
  font-weight: 600;
}
.s {
  flex: none;
  width: 34px;
  text-align: right;
  color: var(--muted-foreground);
}
</style>
