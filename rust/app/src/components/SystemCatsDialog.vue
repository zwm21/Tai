<script setup lang="ts">
// 删除自己的分类，换成系统分类: says how many categories the user has, and asks one thing: delete them or not. What the
// category library is sure of is then sorted at once (tai-core `resort.rs`, `fresh`), with the set of the last time. The
// same dialog then says what came out, offers 让 AI 判断 for the rest, and takes it back. Mounted in App.vue while
// lib/sorting.ts `systemCatsOpen` is set.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { t as tx, tn } from "../i18n";
import { api, type ResortChanges, type ResortPlan, type Resorted } from "../lib/api";
import { normalizeColor } from "../lib/charts";
import { errCode } from "../lib/err";
import { forAi, loadBatches, openSort, systemCatsOpen, undoBatch, useChoice } from "../lib/sorting";
import { fail } from "../lib/store";
import CatIcon from "./categories/CatIcon.vue";
import Icon from "./Icon.vue";
import { Button, Dialog, Skeleton } from "./ui";

const open = ref(true);
const { choice, loadSets } = useChoice();
const plan = shallowRef<ResortPlan | null>(null);
const loading = ref(true);
const busy = ref<"" | "delete" | "undo">("");
/** What was done. `left`: without a category, and something for 让 AI 判断. */
const done = shallowRef<(Resorted & { left: number }) | null>(null);
const last = ref<InstanceType<typeof Button>>();

/** The categories that go. */
const mine = computed(() => plan.value?.groups.filter((g) => g.goes) ?? []);
const parts = computed(() =>
  (["app", "site"] as const).map((kind) => ({ kind, name: tx(kind === "app" ? "common.apps" : "common.sites"), list: mine.value.filter((g) => g.kind === kind) })).filter((x) => x.list.length),
);
const ownedBy = (p: ResortPlan) => p.owned.filter((o) => p.groups[o.group].goes);
const owned = computed(() => (plan.value ? ownedBy(plan.value).length : 0));

let gone = false;
onMounted(async () => {
  try {
    await loadSets();
    await load();
  } catch (e) {
    if (!gone) fail(e);
  } finally {
    loading.value = false;
  }
});
onBeforeUnmount(() => {
  gone = true;
  if (plan.value) close(plan.value);
});
const close = (p: ResortPlan) => void api.resortClose(p.id).catch(() => {});
async function load() {
  const p = await api.resortPlan(choice.value, true);
  if (gone) return close(p);
  plan.value = p;
}

/** All that is deleted, to know whether it is still what the user sees. */
const goes = (p: ResortPlan) => JSON.stringify([p.groups.filter((g) => g.goes).map((g) => [g.kind, g.look]), ownedBy(p).map((o) => [o.what, o.id, o.text, o.group])]);
async function remove() {
  const seen = plan.value;
  if (!seen) return;
  busy.value = "delete";
  try {
    // Programs may have come into a category while the question was open.
    await load();
    const p = plan.value!;
    if (goes(p) !== goes(seen)) return fail(JSON.stringify({ code: "resortChanged", args: {} }));
    const nothing: ResortChanges = { groups: {}, lines: {}, owned: {}, countSites: choice.value.countSites, keepEmpty: false };
    const r = await api.resortApply(p.id, nothing);
    void loadBatches();
    done.value = { ...r, left: await rest() };
    busy.value = "";
    await nextTick();
    (last.value?.$el as HTMLElement | undefined)?.focus();
  } catch (e) {
    fail(e);
    if (errCode(e)?.code === "resortChanged") await load().catch(() => {});
  } finally {
    busy.value = "";
  }
}
/** It is done already: without this number only the offer is missing. */
async function rest() {
  try {
    return forAi(await api.sortPlan(choice.value)).length;
  } catch (e) {
    fail(e);
    return 0;
  }
}
const summary = computed(() => {
  const d = done.value;
  return d ? [tn("resort.fresh.removed", d.removed), d.items > d.unsorted ? tn("resort.fresh.sorted", d.items - d.unsorted) : ""].filter(Boolean).join(tx("common.clauseSep")) : "";
});

async function undo() {
  busy.value = "undo";
  try {
    await undoBatch(done.value!.batch);
    open.value = false;
  } catch (e) {
    fail(e);
  } finally {
    busy.value = "";
  }
}
/** Another dialog, after the leave transition of this one. */
function then(show: () => void) {
  open.value = false;
  setTimeout(show, 160);
}
function onClosed() {
  // let the leave transition play before App.vue unmounts us
  setTimeout(() => (systemCatsOpen.value = false), 140);
}
</script>

<template>
  <Dialog
    v-model:open="open"
    :title="tx(done ? 'resort.fresh.done' : 'resort.fresh.title')"
    :description="done || (plan && !mine.length) ? undefined : tx('resort.fresh.lead')"
    :width="460"
    :busy="!!busy"
    @close="onClosed"
  >
    <template v-if="done">
      <div class="sum">
        <Icon name="check-circle" :size="16" />
        <span>{{ summary }}</span>
      </div>
      <div v-if="done.left" class="left">
        <span class="lt">
          <b>{{ tn("sort.ai.left", done.left) }}</b>
          <span>{{ tx("sort.ai.left.d") }}</span>
        </span>
        <Button variant="primary" icon="zap" :disabled="!!busy" @click="then(() => openSort(false, true))">{{ tx("sort.ai") }}</Button>
      </div>
    </template>
    <Skeleton v-else-if="loading" :height="96" :radius="8" />
    <div v-else-if="!plan" class="none">{{ tx("common.loadFailed") }}</div>
    <div v-else-if="!mine.length" class="none">{{ tx("resort.fresh.none") }}</div>
    <template v-else>
      <b class="n">{{ tn("resort.fresh.n", mine.length) }}</b>
      <div class="box">
        <section v-for="x in parts" :key="x.kind">
          <h4>{{ x.name }} {{ x.list.length }}</h4>
          <div class="chips">
            <span v-for="g in x.list" :key="g.look.id" class="chip">
              <CatIcon :id="g.look.id" :icon-file="g.look.iconFile" :color="normalizeColor(g.look.color)" :size="14" />
              <span class="truncate" :title="g.look.name">{{ g.look.name }}</span>
            </span>
          </div>
        </section>
      </div>
      <p v-if="owned" class="owned">{{ tn("resort.fresh.owned", owned) }}</p>
    </template>

    <template #footer>
      <template v-if="done">
        <Button variant="ghost" :loading="busy === 'undo'" :disabled="!!busy" @click="undo">{{ tx("common.undo") }}</Button>
        <span class="sp" />
        <Button ref="last" :disabled="!!busy" @click="open = false">{{ tx("common.done") }}</Button>
      </template>
      <template v-else-if="plan && !mine.length">
        <Button @click="open = false">{{ tx("common.close") }}</Button>
        <Button variant="primary" @click="then(() => openSort())">{{ tx("sort.title") }}</Button>
      </template>
      <template v-else>
        <Button :disabled="!!busy" @click="open = false">{{ tx("resort.fresh.keep") }}</Button>
        <Button variant="destructive" :loading="busy === 'delete'" :disabled="!!busy || !plan" @click="remove">{{ tx("common.delete") }}</Button>
      </template>
    </template>
  </Dialog>
</template>

<style scoped>
.n {
  flex: none;
  font-weight: 600;
}
.box {
  flex: 0 1 auto;
  min-height: 60px;
  max-height: 260px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}
.box h4 {
  margin-bottom: 6px;
  font-size: 11.5px;
  font-weight: 500;
  color: var(--muted-foreground);
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  max-width: 100%;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
.owned {
  flex: none;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.none {
  padding: 10px 0 2px;
  color: var(--muted-foreground);
}
.sum {
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 500;
}
.sum :deep(svg) {
  flex: none;
}
.left {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
}
.lt {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 11.5px;
  color: var(--muted-foreground);
}
.lt b {
  font-size: var(--fs-base);
  font-weight: 500;
  color: var(--foreground);
}
.sp {
  flex: 1;
}
</style>
