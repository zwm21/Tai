<script setup lang="ts">
// 应用详情 of 极简: what it is, its time in the period and month by month.
import { computed, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { t } from "../i18n";
import { api } from "../lib/api";
import { displayName } from "../lib/actions";
import { catInfos } from "../lib/categories";
import { useIconColor } from "../lib/iconColor";
import { state } from "../lib/store";
import { selToQuery } from "../lib/time";
import AppIcon from "../components/AppIcon.vue";
import IdentityCard from "../components/appdetail/IdentityCard.vue";
import PeriodNav from "../components/PeriodNav.vue";
import { Button, EmptyState } from "../components/ui";
import SHead from "./SHead.vue";
import STime from "./STime.vue";
import { PERIODS, goBack, useData, useSel } from "./use";

const router = useRouter();
const id = Number(useRoute().params.id);
const { period, anchor, end, sel, set } = useSel("p", "week");

/** 设置 › 关联: the apps that are counted together with this one. */
const { data, reload } = useData(
  () => JSON.stringify(state.config?.Links),
  async () => {
    const app = await api.app(id);
    if (!app) return { app, ig: null, linked: [] };
    const key = (s: string) => s.trim().toLowerCase();
    const names = new Set((state.config?.Links ?? []).filter((l) => l.ProcessList.some((p) => key(p) === key(app.name))).flatMap((l) => l.ProcessList.map(key)));
    names.delete(key(app.name));
    const [ig, all] = await Promise.all([api.appIgnoreState(app.name, app.file).catch(() => null), names.size ? api.allApps() : []]);
    return { app, ig, linked: all.filter((a) => names.has(key(a.name))) };
  },
);
const app = computed(() => data.value?.app ?? null);
const color = useIconColor(
  computed(() => app.value?.iconFile),
  computed(() => catInfos("app").find((c) => c.id && c.id === app.value?.categoryId)?.color ?? "var(--chart-1)"),
);
const time = ref<InstanceType<typeof STime>>();
const back = () => goBack(router, "app", sel.value);
</script>

<template>
  <EmptyState v-if="data && !app" class="gone" icon="app" :title="t('detail.missing.app')" :description="t('detail.missing.appNote')">
    <template #action><Button size="sm" icon="left" @click="router.push('/data')">{{ t("detail.toList") }}</Button></template>
  </EmptyState>
  <div v-else class="sp">
    <SHead :title="t('simple.appPage')" :back="t('simple.back')" @back="back">
      <template #right><PeriodNav v-model:period="period" v-model:anchor="anchor" v-model:end="end" :periods="PERIODS" hotkeys /></template>
    </SHead>
    <template v-if="data && app">
      <IdentityCard bar :app="app" :ig="data.ig" :sel="sel" @changed="reload" @cleared="time?.reload()" />
      <div v-if="data.linked.length" class="lk">
        {{ t("simple.linked") }}
        <router-link v-for="a in data.linked" :key="a.id" :to="{ path: `/app/${a.id}`, query: selToQuery(sel, 'p', 'week') }" :title="displayName(a)">
          <AppIcon :file="a.iconFile || undefined" :name="displayName(a)" :size="20" />
        </router-link>
      </div>
      <STime ref="time" :app="app" :sel="sel" :color="color" @go="set" @cleared="time?.reload()" />
    </template>
  </div>
</template>

<style scoped>
.gone {
  padding-top: 60px;
}
.lk {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 0 2px;
  font-size: 12px;
  color: var(--muted-foreground);
}
.lk a {
  display: inline-flex;
}
</style>
