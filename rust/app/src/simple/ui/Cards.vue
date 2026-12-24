<script setup lang="ts">
// The cards of 更多 (Charts, type Card).
import { computed } from "vue";
import type { Row } from "../data";
import { dur } from "../text";
import Empty from "./Empty.vue";
import Img from "./Img.vue";
import { roundMax, textWidth } from "./measure";
import Wait from "./Wait.vue";

const props = defineProps<{ rows: Row[] | null }>();
const emit = defineEmits<{ open: [Row]; menu: [MouseEvent, Row] }>();
const max = computed(() => roundMax((props.rows ?? []).map((r) => r.value)));
/** A long name gets smaller letters. */
function size(name: string) {
  let s = 14;
  while (s > 8 && textWidth(name, s) > 121) s--;
  return s;
}
const glow = (r: Row) => {
  const s = (r.value / max.value) * 150;
  return { width: `${s}px`, height: `${s}px`, filter: `blur(${s / 3}px)` };
};
</script>

<template>
  <div v-if="!rows" class="o-cards"><Wait v-for="i in 3" :key="i" class="wait" :w="150" :h="150" :radius="12" /></div>
  <Empty v-else-if="!rows.length" />
  <div v-else class="o-cards" data-c="Charts">
    <div v-for="r in rows" :key="r.id" class="card" :title="r.tip || undefined" @click="emit('open', r)" @contextmenu.stop.prevent="emit('menu', $event, r)">
      <div class="in">
        <i :style="glow(r)" />
        <Img class="ic" :file="r.icon" :size="25" :radius="0" fit="contain" />
        <span class="tm">{{ dur(r.value) }}</span>
        <span class="nm o-one" :style="{ fontSize: `${size(r.name)}px` }">{{ r.name }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.o-cards {
  display: flex;
  flex-wrap: wrap;
}
.wait {
  margin: 5px;
}
.card {
  width: 150px;
  height: 150px;
  margin: 5px;
  border: 2px solid transparent;
  border-radius: 13px;
  box-shadow: 0 0 17px rgb(from var(--o-theme) r g b / 0);
  transition: box-shadow 0.3s cubic-bezier(0.65, 0, 0.35, 1), border-color 0.3s cubic-bezier(0.65, 0, 0.35, 1);
}
.card:hover {
  border-color: var(--o-theme);
  box-shadow: 0 0 17px rgb(from var(--o-theme) r g b / 0.3);
}
.in {
  position: relative;
  height: 146px;
  overflow: hidden;
  border-radius: 11px;
  background: var(--o-bg);
}
i {
  position: absolute;
  left: 50%;
  top: 50%;
  translate: -50% -50%;
  background: var(--o-theme);
}
.ic {
  position: absolute;
  inset: 0;
}
.tm {
  position: absolute;
  left: 10px;
  top: 10px;
  padding: 5px;
  border-radius: 5px;
  background: rgb(from var(--o-theme) r g b / 0.7);
  color: #ffffff;
}
.nm {
  position: absolute;
  inset: auto 0 10px;
  text-align: center;
  color: var(--o-on-white);
}
</style>
