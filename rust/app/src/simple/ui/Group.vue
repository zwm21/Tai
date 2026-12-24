<script setup lang="ts">
// A group on the settings page: its name and a card. one.css draws the lines between the items (`o-set`).
defineProps<{ title?: string; bad?: boolean; tight?: boolean }>();
</script>

<template>
  <section class="o-group" :class="{ tight }">
    <div v-if="title" class="tt" :class="{ bad }">{{ title }}</div>
    <div class="o-set"><slot /></div>
  </section>
</template>

<style scoped>
.o-group {
  margin: 10px 0 20px;
}
.tight {
  margin-bottom: 5px;
}
.tt {
  margin-bottom: 10px;
  font-size: 14px;
}
.bad {
  color: #f54f4e;
}
</style>
