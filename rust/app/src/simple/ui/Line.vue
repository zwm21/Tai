<script setup lang="ts">
// One setting (SettingPanelItem): name and description at the left, its control at the right.
defineProps<{ name: string; text?: string; bad?: boolean }>();
</script>

<template>
  <div class="o-line">
    <div class="l">
      <div class="n"><slot name="name">{{ name }}</slot></div>
      <div v-if="text || $slots.text" class="d" :class="{ bad }"><slot name="text">{{ text }}</slot></div>
    </div>
    <div class="r"><slot /></div>
  </div>
</template>

<style scoped>
.o-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 16px 15px;
}
.l {
  min-width: 0;
  max-width: 80%;
}
.n {
  font-size: 14px;
}
.d {
  margin-top: 4px;
  color: var(--o-sub);
  overflow-wrap: anywhere;
}
.d.bad {
  color: #f54f4e;
}
.r {
  display: flex;
  align-items: center;
  flex: none;
  gap: 10px;
}
</style>
