<script setup lang="ts">
// A category mark: its emoji or picture (no plate), or 未分类 = a solid-outline circle filled with the chart hatch. Optional opacity
// (unused categories 55 %).
import { computed, ref, useId, watch } from "vue";
import { iconUrl } from "../../lib/api";
import AppIcon from "../AppIcon.vue";

const props = withDefaults(defineProps<{ id: number; iconFile?: string; name?: string; color?: string; size?: number; op?: number }>(), {
  iconFile: "",
  name: "",
  color: "",
  size: 16,
  op: 1,
});
const pid = `cic-h-${useId()}`;
const src = computed(() => (props.id ? iconUrl(props.iconFile) : ""));
/** A backup of the database alone comes back without the pictures. */
const gone = ref(false);
watch(src, () => (gone.value = false));
</script>

<template>
  <span class="cic" :style="{ width: size + 'px', height: size + 'px', opacity: op < 1 ? op : undefined }" :title="name || undefined">
    <svg v-if="id === 0" :width="size" :height="size" viewBox="0 0 16 16">
      <defs>
        <pattern :id="pid" width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="3" class="hl" />
        </pattern>
      </defs>
      <circle cx="8" cy="8" r="6.4" class="unc-bg" />
      <circle cx="8" cy="8" r="6.4" class="unc" :fill="`url(#${pid})`" />
    </svg>
    <AppIcon v-else-if="src && !gone && !src.startsWith('/emoji/')" :file="iconFile" :name="name" :size="size" :radius="0" @broken="gone = true" />
    <img v-else-if="src && !gone" :src="src" alt="" :width="size" :height="size" draggable="false" />
    <i v-else class="dot" :style="{ background: color || 'var(--chart-uncategorized)' }" />
  </span>
</template>

<style scoped>
.cic {
  flex: none;
  display: inline-grid;
  place-items: center;
  vertical-align: middle;
}
.cic img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.unc-bg {
  fill: var(--card);
}
.unc {
  stroke: var(--cat-hatch, var(--subtle-foreground)); /* CatDefs.vue is only on the category pages */
  stroke-width: 1.2;
}
.hl {
  stroke: var(--cat-hatch, var(--subtle-foreground)); /* CatDefs.vue is only on the category pages */
  stroke-width: 1.2;
}
.dot {
  width: 60%;
  height: 60%;
  border-radius: 50%;
}
</style>
