<script setup lang="ts">
import Img from "./Img.vue";

defineProps<{ on: boolean; label: string; icon?: string | null }>();
</script>

<template>
  <div class="o-option" role="option" :aria-selected="on">
    <span class="ck"><i :class="{ on }" /></span>
    <Img v-if="icon !== undefined" :file="icon" class="im" />
    <span class="tx">{{ label }}</span>
  </div>
</template>

<style scoped>
.o-option {
  display: flex;
  align-items: center;
  padding: 8px 10px;
  border-radius: 10px;
  color: var(--o-text);
  white-space: nowrap;
}
.o-option:hover {
  background: var(--o-hover);
}
.ck {
  display: grid;
  place-items: center;
  flex: none;
  width: 30px;
  height: 20px;
}
i {
  width: 20px;
  height: 20px;
  border: 2px solid #cccccc;
  border-radius: 50%;
}
i.on {
  border-color: var(--o-theme);
  background: var(--o-theme);
  box-shadow: 0 0 10px rgb(128 128 128 / 0.3);
}
.im {
  margin-left: 5px;
}
.tx {
  margin-left: 5px;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
