<script setup lang="ts">
// < 1200 px (design 14 §1.3): two chart cards share one grid cell; the card title is the tab strip
// (active = 600 + 2 px underline, inactive = muted). The chosen tab is remembered per cell (`apps.narrowTabs`).
// Usage: <TabbedCard :labels="['一天里几点用', '常一起用的']" :cell="0"><template #a><RidgeCard …/></template>
//        <template #b><CoUseCard …/></template></TabbedCard>
import { computed, provide, ref } from "vue";
import { loadNarrowTabs, saveNarrowTabs } from "../../lib/catalog";
import { TABBED_KEY } from "./tabbed";

const props = defineProps<{
  /** Tab labels, in slot order (a, b). */
  labels: [string, string];
  /** Which remembered slot of `apps.narrowTabs` this card uses: 0 = top card, 1 = bottom card. */
  cell: 0 | 1;
}>();

const active = ref(loadNarrowTabs()[props.cell]);
function set(i: number) {
  active.value = i ? 1 : 0;
  const v = loadNarrowTabs();
  v[props.cell] = active.value;
  saveNarrowTabs(v);
}
provide(TABBED_KEY, { labels: computed(() => [...props.labels]), active, set });
</script>

<template>
  <div class="tc">
    <slot v-if="active === 0" name="a" />
    <slot v-else name="b" />
  </div>
</template>

<style scoped>
.tc {
  height: 100%;
  min-width: 0;
  min-height: 0;
}
</style>
