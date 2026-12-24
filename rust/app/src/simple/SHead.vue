<script setup lang="ts">
// Head of a page of 极简: its name, what is next to it (应用 | 网站), and the controls on the right.
import IconButton from "../components/ui/IconButton.vue";

defineProps<{ title: string; back?: string }>();
const emit = defineEmits<{ back: [] }>();
</script>

<template>
  <header class="sh">
    <IconButton v-if="back" icon="left" :title="back" @click="emit('back')" />
    <h1 class="truncate" :title="title">{{ title }}</h1>
    <slot />
    <span class="r"><slot name="right" /></span>
  </header>
</template>

<style scoped>
.sh {
  flex: none;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 12px;
  min-height: 30px;
}
h1 {
  min-width: 0;
  max-width: 340px;
  font-size: 18px;
  font-weight: var(--fw-semibold);
  line-height: 28px;
  letter-spacing: -0.01em;
}
.r {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
