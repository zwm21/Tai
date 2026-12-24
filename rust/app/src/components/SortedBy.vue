<script setup lang="ts">
// Detail pages: why Tai has put this app or website into its category. Nothing when the user has.
import { ref, watch } from "vue";
import { t } from "../i18n";
import { api, isTauri, type SortedBy } from "../lib/api";
import { logError } from "../lib/errlog";
import { whyText } from "../lib/sorting";

const props = defineProps<{ kind: "app" | "site"; id: number; /** Asked again when it changes. */ category: number }>();
const by = ref<SortedBy | null>(null);
let calls = 0;
watch(
  () => [props.id, props.category],
  async () => {
    const mine = ++calls;
    by.value = null;
    if (!isTauri || !props.category) return;
    try {
      const r = await api.sortedBy(props.kind, props.id);
      if (mine === calls) by.value = r;
    } catch (e) {
      logError("sorted by", e);
    }
  },
  { immediate: true },
);
</script>

<template>
  <div v-if="by" class="by truncate" :title="t('sort.by.tip')">{{ t(by.byHand ? "sort.by.hand" : "sort.by", { why: whyText(by.reason) }) }}</div>
</template>

<style scoped>
.by {
  flex: none;
  margin-top: 6px;
  font-size: 11px;
  color: var(--muted-foreground);
}
</style>
