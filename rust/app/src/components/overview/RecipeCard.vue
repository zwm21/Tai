<script setup lang="ts">
// A card of the user's own: its title, its days, and the chart of its recipe. `bare` = only the chart (previews).
import { computed, shallowRef, watch } from "vue";
import { t as tx } from "../../i18n";
import { dataGen } from "../../lib/api";
import { fail, state } from "../../lib/store";
import { openMenu } from "../../lib/ui";
import { Skeleton } from "../ui";
import BCard from "./BCard.vue";
import type { CRange } from "./data";
import Fill from "./Fill.vue";
import { autoTitle, cook, fitting, isAvg, mend, RANGES, rangeName, recordsGen, type Recipe, type Result } from "./recipe";
import RecipeChart from "./RecipeChart.vue";

const props = defineProps<{ recipe: Recipe; page: CRange; bare?: boolean }>();
const emit = defineEmits<{ open: [to: string]; change: [r: Recipe] }>();

/** Recipe and result belong together: the old chart stays until the new one is ready. */
const shown = shallowRef<{ recipe: Recipe; result: Result } | null>(null);
let ticket = 0;
watch(
  [() => JSON.stringify(props.recipe), () => props.page, recordsGen, dataGen, () => state.categories, () => state.webCategories, () => state.dark],
  async () => {
    const t = ++ticket;
    const recipe = fitting(props.recipe, props.page.elapsed.length);
    try {
      const result = await cook(recipe, props.page);
      if (t === ticket) shown.value = { recipe, result };
    } catch (e) {
      if (t === ticket && !props.bare) fail(e);
    }
  },
  { immediate: true },
);
const title = computed(() => {
  void shown.value; // the names of the chosen apps come with the records
  return props.recipe.title || autoTitle(props.recipe);
});
const days = computed(() => (props.recipe.range === "page" ? "" : rangeName(props.recipe.range)));
function pickDays(e: MouseEvent) {
  openMenu(e, RANGES.map((x) => ({ label: rangeName(x), checked: x === props.recipe.range, run: () => emit("change", mend({ ...props.recipe, range: x }, props.page.elapsed.length)) })));
}
</script>

<template>
  <Fill v-if="bare" v-slot="{ w, h }">
    <RecipeChart v-if="shown" :recipe="shown.recipe" :result="shown.result" :w="w" :h="h" />
  </Fill>
  <BCard v-else :title="title">
    <template v-if="isAvg(recipe)" #meta><span class="sub">{{ tx("bd.avg") }}</span></template>
    <template v-if="days" #right><button type="button" class="days" @click="pickDays">{{ days }}</button></template>
    <Skeleton v-if="!shown" height="100%" :radius="6" />
    <Fill v-else v-slot="{ w, h }">
      <RecipeChart :recipe="shown.recipe" :result="shown.result" :w="w" :h="h" @open="(to: string) => emit('open', to)" />
    </Fill>
  </BCard>
</template>

<style scoped>
.sub {
  font-size: 11px;
  color: var(--muted-foreground);
}
.days {
  all: unset;
  margin-right: -5px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 18px;
  color: var(--muted-foreground);
  white-space: nowrap;
  cursor: pointer;
}
.days:hover {
  color: var(--foreground);
  background: var(--muted);
}
.days:focus-visible {
  outline: 2px solid var(--ring);
}
</style>
