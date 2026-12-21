<script setup lang="ts">
// "What did I use in this hour?" popover, anchored at a screen point (chart clicks have no DOM trigger).
import { ref, watch } from "vue";
import { useRouter } from "vue-router";
import { api, type App, type AppUsage } from "../../lib/api";
import { displayName } from "../../lib/actions";
import { fail } from "../../lib/store";
import { dur } from "../../lib/time";
import { Avatar, Popover, Skeleton } from "../ui";

const props = defineProps<{ date: string; hour: number | null; x: number; y: number }>();
const open = defineModel<boolean>("open", { default: false });
const emit = defineEmits<{ menu: [app: App, ev: MouseEvent] }>();
const router = useRouter();

const rows = ref<AppUsage[]>([]);
const loading = ref(false);
let seq = 0;

watch(
  () => [open.value, props.date, props.hour] as const,
  async ([o, d, h]) => {
    if (!o || h === null) return;
    const s = ++seq;
    loading.value = true;
    rows.value = [];
    try {
      const r = await api.appUsageInHour(`${d} ${String(h).padStart(2, "0")}:00:00`);
      if (s === seq) rows.value = r.slice(0, 8);
    } catch (e) {
      fail(e);
    } finally {
      if (s === seq) loading.value = false;
    }
  },
  { immediate: true },
);

const pad = (n: number) => String(n).padStart(2, "0");
const total = () => rows.value.reduce((a, r) => a + r.seconds, 0);

function go(a: App) {
  open.value = false;
  router.push(`/app/${a.id}`);
}
</script>

<template>
  <div class="anchor" :style="{ left: x + 'px', top: y + 'px' }">
    <Popover v-model:open="open" placement="bottom" align="center" :width="248" :offset="6">
      <template #trigger><span class="pt" /></template>
      <div class="hp">
        <div class="hd">
          <span class="t tnum">{{ hour === null ? "" : `${pad(hour)}:00 – ${pad(hour + 1)}:00` }}</span>
          <span v-if="rows.length" class="faint tnum">{{ dur(total(), true) }}</span>
        </div>
        <template v-if="loading">
          <Skeleton v-for="k in 3" :key="k" :height="18" class="sk" />
        </template>
        <div v-else-if="!rows.length" class="none">这个小时没有记录</div>
        <button
          v-for="r in rows"
          :key="r.app.id"
          type="button"
          class="row"
          @click="go(r.app)"
          @contextmenu.prevent="emit('menu', r.app, $event)"
        >
          <Avatar :file="r.app.iconFile" :name="displayName(r.app)" :size="16" />
          <span class="nm truncate">{{ displayName(r.app) }}</span>
          <span class="tm tnum">{{ dur(r.seconds, true) }}</span>
        </button>
      </div>
    </Popover>
  </div>
</template>

<style scoped>
.anchor {
  position: fixed;
  width: 0;
  height: 0;
  z-index: var(--z-popover);
}
.pt {
  display: block;
  width: 1px;
  height: 1px;
}
.hp {
  display: flex;
  flex-direction: column;
  gap: 1px;
  font-size: var(--fs-base);
}
.hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 2px 4px 6px;
  font-size: var(--fs-sm);
}
.t {
  font-weight: 600;
}
.sk {
  margin: 3px 4px;
}
.none {
  padding: 8px 4px;
  color: var(--muted-foreground);
  font-size: 12px;
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 26px;
  padding: 0 4px;
  border-radius: var(--radius-sm);
  background: transparent;
  font: inherit;
  color: var(--foreground);
  text-align: left;
  cursor: pointer;
}
.row:hover {
  background: var(--hover);
}
.nm {
  flex: 1;
}
.tm {
  font-size: var(--fs-sm);
  color: var(--muted-foreground);
}
</style>
