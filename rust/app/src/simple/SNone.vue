<script setup lang="ts">
// Nothing in the period; without any website ever recorded, how to get them.
import { ref, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import { api, type CatalogKind } from "../lib/api";
import { Button } from "../components/ui";

const props = defineProps<{ kind: CatalogKind; text?: string }>();
const router = useRouter();
const never = ref(false);
watch(
  () => props.kind,
  async (k) => (never.value = k === "site" && !(await api.allSites().catch(() => [null])).length),
  { immediate: true },
);
</script>

<template>
  <div class="no">
    <template v-if="never">
      <span>{{ t("apps.noSites") }}</span>
      <Button size="sm" @click="router.push('/settings#web')">{{ t("apps.toSettings") }}</Button>
    </template>
    <span v-else>{{ text ?? t("common.noRecords") }}</span>
  </div>
</template>

<style scoped>
.no {
  min-height: 96px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 12px;
  text-align: center;
  font-size: var(--fs-base);
  color: var(--muted-foreground);
}
</style>
