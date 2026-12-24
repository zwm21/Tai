<script setup lang="ts">
// What stands in for something that is still being read.
defineProps<{ w: number; h: number; radius?: number }>();
</script>

<template>
  <span class="o-wait" :style="{ width: `${w}px`, height: `${h}px`, borderRadius: `${radius ?? 0}px`, '--w': `${w}px` }"><i /></span>
</template>

<style scoped>
.o-wait {
  display: block;
  flex: none;
  overflow: hidden;
  background: var(--o-wait);
}
i {
  display: block;
  width: 10px;
  height: 100%;
  background: var(--o-flash);
  opacity: 0.5;
  filter: blur(10px);
  animation: flash 1s cubic-bezier(0.12, 0, 0.39, 0) infinite alternate;
}
@keyframes flash {
  from {
    transform: translateX(-10px) rotate(15deg);
  }
  to {
    transform: translateX(var(--w)) rotate(15deg);
  }
}
</style>
