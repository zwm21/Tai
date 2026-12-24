<script setup lang="ts">
// The tab bar of 1.x: words in equal columns with a small arrow that slides to the chosen one.
import { nextTick, onMounted, ref, watch } from "vue";
import { lang } from "../../i18n";
import Ico from "./Ico.vue";

const props = defineProps<{ items: string[]; width: number }>();
const value = defineModel<number>({ required: true });
const row = ref<HTMLElement>();
const at = ref({ x: 0, w: 0 });
const ready = ref(false);
async function read() {
  await nextTick();
  const list = row.value?.children;
  const el = list?.[value.value] as HTMLElement | undefined;
  const last = list?.[props.items.length - 1] as HTMLElement | undefined;
  if (el && last) at.value = { x: el.offsetLeft, w: last.offsetWidth };
}
onMounted(async () => {
  await read();
  requestAnimationFrame(() => (ready.value = true));
});
watch([value, () => props.items, lang], read);
</script>

<template>
  <div class="o-tabs" data-c="Tabbar" role="tablist">
    <div ref="row" class="words" :style="{ minWidth: `${width}px`, gridTemplateColumns: `repeat(${items.length}, minmax(max-content, 1fr))` }">
      <button v-for="(s, i) in items" :key="i" type="button" role="tab" :aria-selected="i === value" :class="{ on: i === value }" @click="value = i">{{ s }}</button>
    </div>
    <span class="car" :class="{ ready }" :style="{ width: `${at.w}px`, transform: `translateX(${at.x}px)` }"><Ico n="CaretUpSolid8" :size="10" /></span>
  </div>
</template>

<style scoped>
.o-tabs {
  position: relative;
  flex: none;
  width: max-content;
  height: 50px;
}
.words {
  display: grid;
  align-items: end;
  height: 30px;
}
.t1 button {
  margin-right: 10px;
  font-size: 16px;
  text-align: center;
  white-space: nowrap;
  color: #cccccc;
  cursor: pointer;
  transition: color 0.3s linear;
}
.t1 button.on {
  color: var(--o-theme);
  transition: color 0.1s linear;
}
.car {
  position: absolute;
  left: 0;
  bottom: 0;
  display: grid;
  place-items: center;
  height: 18px;
  color: var(--o-theme);
}
.car.ready {
  transition: transform 0.1s linear;
}
</style>
