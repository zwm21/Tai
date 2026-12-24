<script setup lang="ts">
// The label above what was used in the chosen column.
import Ico from "./Ico.vue";
</script>

<template>
  <div class="o-when"><Ico n="Calendar" /><slot /></div>
</template>

<style scoped>
.o-when {
  display: flex;
  align-items: center;
  gap: 5px;
  width: fit-content;
  height: 38px;
  padding: 0 10px;
  border-radius: 10px;
  background: rgb(from var(--o-theme) r g b / 0.05);
  color: var(--o-sub);
  font-size: 13px;
}
</style>
