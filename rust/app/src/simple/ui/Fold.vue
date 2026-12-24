<script setup lang="ts">
import { ref } from "vue";
import Ico from "./Ico.vue";

defineProps<{ title: string }>();
const open = ref(true);
</script>

<template>
  <div class="o-fold" :class="{ open }">
    <button type="button" class="hd" :aria-expanded="open" @click="open = !open">
      <span class="tt">{{ title }}</span>
      <span class="ar"><Ico n="ChevronDownMed" :size="12" /></span>
    </button>
    <div class="cl" :inert="!open"><div class="in"><slot /></div></div>
  </div>
</template>

<style scoped>
.t1 .hd {
  display: flex;
  align-items: center;
  width: 100%;
  padding: 15px;
  border: 1px solid var(--o-panel-line);
  border-radius: 6px;
  background: var(--o-fold);
}
.open .hd {
  border-radius: 6px 6px 0 0;
}
.tt {
  flex: 1;
  min-width: 0;
  margin: 4px;
  font-size: 14px;
  overflow-wrap: anywhere;
}
.ar {
  display: grid;
  place-items: center;
  width: 35px;
  height: 35px;
  margin: 0 2.5px;
  border-radius: 4px;
}
.ar:hover {
  background: var(--o-hover);
}
.ar > * {
  transition: transform 0.2s linear;
}
.open .ar > * {
  transform: rotate(180deg);
}
.cl {
  display: grid;
  grid-template-rows: 0fr;
  overflow: hidden;
  transition: grid-template-rows 0.25s cubic-bezier(0.33, 1, 0.68, 1);
}
/* visible once it is open: the message of a box may stand out below */
.open .cl {
  grid-template-rows: 1fr;
  overflow: visible;
  transition: grid-template-rows 0.25s cubic-bezier(0.33, 1, 0.68, 1), overflow 0s 0.3s allow-discrete;
}
.in {
  min-height: 0;
  transform: translateY(-100%);
  transition: transform 0.3s cubic-bezier(0.33, 1, 0.68, 1);
}
.open .in {
  transform: none;
}
.in {
  border: 1px solid var(--o-panel-line);
  border-top: 0;
  border-radius: 0 0 6px 6px;
  background: var(--o-fold-in);
}
</style>
