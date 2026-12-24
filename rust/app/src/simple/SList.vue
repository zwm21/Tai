<script setup lang="ts">
// A short list of apps or websites; the longest bar is the first one. What is over `max` comes with a click.
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import { t } from "../i18n";
import type { CatalogKind } from "../lib/api";
import type { CatalogItem } from "../lib/catalog";
import type { Sel } from "../lib/time";
import SNone from "./SNone.vue";
import SRow from "./SRow.vue";
import { itemMenu, openItem } from "./use";

const props = defineProps<{ kind: CatalogKind; items: CatalogItem[]; sel: Sel; max?: number; loading?: boolean; more?: boolean }>();
const emit = defineEmits<{ changed: [] }>();
const router = useRouter();

const all = ref(false);
watch(() => [props.kind, props.sel], () => (all.value = false));
const rows = computed(() => (all.value || !props.max ? props.items : props.items.slice(0, props.max)));
const open = (i: CatalogItem) => openItem(router, props.kind, i, props.sel);
</script>

<template>
  <div class="sl">
    <SRow v-for="i in rows" :key="i.id" :item="i" :seconds="i.period" :max="items[0].period" @open="open(i)" @menu="itemMenu($event, i, () => open(i), () => emit('changed'))" />
    <button v-if="more && rows.length < items.length" type="button" class="all" @click="all = true">{{ t("simple.showAll", { n: items.length }) }}</button>
    <SNone v-if="!items.length && !loading" :kind="kind" />
  </div>
</template>

<style scoped>
.sl {
  min-width: 0;
}
.all {
  width: 100%;
  height: 30px;
  border-radius: 6px;
  font-size: var(--fs-base);
  color: var(--muted-foreground);
}
.all:hover {
  color: var(--foreground);
  background: var(--hover);
}
</style>
