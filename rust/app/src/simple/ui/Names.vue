<script setup lang="ts">
// A plain list of texts (BaseList): a click chooses one.
import { nextTick, onMounted, ref } from "vue";
import Scroll from "./Scroll.vue";

const props = defineProps<{ items: readonly (string | number)[]; hideBar?: boolean; label?: string }>();
const value = defineModel<string | number | null>({ default: null });
const emit = defineEmits<{ menu: [MouseEvent, string | number] }>();
const scroll = ref<InstanceType<typeof Scroll>>();
onMounted(async () => {
  await nextTick();
  const i = value.value === null ? -1 : props.items.indexOf(value.value);
  const v = scroll.value?.view;
  if (i > 0 && v) v.scrollTop = 10 + i * 45 - (v.clientHeight - 35) / 2;
});
function right(e: MouseEvent, s: string | number) {
  value.value = s;
  emit("menu", e, s);
}
</script>

<template>
  <Scroll ref="scroll" class="o-names" :class="{ hideBar }" role="listbox" :aria-label="label">
    <div v-for="s in items" :key="s" class="it" role="option" :aria-selected="s === value" :class="{ on: s === value }" @mousedown="value = s" @contextmenu.stop.prevent="right($event, s)">{{ s }}</div>
  </Scroll>
</template>

<style scoped>
.it {
  height: 35px;
  margin-top: 10px;
  padding: 0 10px;
  border-radius: 4px;
  background: var(--o-item);
  box-shadow: 1.4px 1.4px 5px rgb(204 204 204 / 0.05);
  line-height: 35px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  transition: background 0.18s linear;
}
.it:hover {
  background: var(--o-item-hover);
}
.it.on {
  background: var(--o-theme);
  color: #ffffff;
}
.hideBar .it {
  padding: 0;
}
.hideBar :deep(.o-track) {
  display: none;
}
</style>
