<script setup lang="ts">
import { computed } from "vue";
import { t } from "../i18n";
import type { CatalogKind } from "../lib/api";
import Segmented from "../components/ui/Segmented.vue";

const kind = defineModel<CatalogKind>({ required: true });
const options = computed(() => [
  { value: "app", label: t("common.apps") },
  { value: "site", label: t("common.sites") },
]);
</script>

<template>
  <Segmented v-model="kind" :options="options" />
</template>
