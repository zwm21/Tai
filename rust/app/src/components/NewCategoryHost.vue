<script setup lang="ts">
// Mounted once in App.vue: the CategoryEditor behind lib/newCategory.ts createCategory() (#160).
import { finishNewCategory, newCategoryReq } from "../lib/newCategory";
import CategoryEditor from "./CategoryEditor.vue";

function onClose(saved: boolean, id?: number) {
  finishNewCategory(saved && id ? id : null);
}
</script>

<template>
  <CategoryEditor v-if="newCategoryReq.kind" :kind="newCategoryReq.kind" :value="null" :from="newCategoryReq.icon" @close="onClose" />
</template>
