<script setup lang="ts">
// One app or website as in Tai 1.x: icon, name, and under it a bar with the time behind it.
import { computed } from "vue";
import { t } from "../i18n";
import type { CatalogItem } from "../lib/catalog";
import { catInfos, codeTitle } from "../lib/categories";
import { itemColor } from "../lib/iconColor";
import { dur } from "../lib/time";
import AppIcon from "../components/AppIcon.vue";
import { avatarName } from "../components/web/webUtil";

const props = defineProps<{
  item: CatalogItem;
  seconds: number;
  /** The time of a full bar. */
  max: number;
  /** Show the category, and whether the item is ignored. */
  tags?: boolean;
}>();
const emit = defineEmits<{ open: []; menu: [ev: MouseEvent] }>();

const letter = computed(() => (props.item.site ? avatarName(props.item.key) : props.item.name));
const cat = computed(() => catInfos(props.item.site ? "site" : "app").find((c) => c.id === props.item.categoryId) ?? null);
const color = computed(() => itemColor(props.item.iconFile, cat.value?.id ? cat.value.color : "", props.item.id, letter.value));
const width = computed(() => `calc((100% - 96px) * ${props.max > 0 ? Math.min(1, props.seconds / props.max) : 0})`);
</script>

<template>
  <button type="button" class="row" :title="item.sub ? `${item.name}\n${item.sub}` : item.name" @click="emit('open')" @contextmenu.prevent="codeTitle(item.id) === null && emit('menu', $event)">
    <AppIcon :file="item.iconFile || undefined" :name="letter" :size="28" />
    <span class="b">
      <span class="n">
        <span class="nm truncate">{{ item.name }}</span>
        <template v-if="tags">
          <span v-if="cat?.id" class="tag"><i :style="{ background: cat.color }" />{{ cat.name }}</span>
          <span v-if="item.ignored" class="tag">{{ t("apps.ignored") }}</span>
        </template>
      </span>
      <span class="m">
        <i :style="{ width, background: color }" />
        <span class="tnum">{{ dur(seconds) }}</span>
      </span>
    </span>
  </button>
</template>

<style scoped>
.row {
  width: 100%;
  height: 48px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 10px;
  border-radius: 6px;
  text-align: left;
}
.row:hover {
  background: var(--hover);
}
.row:focus-visible {
  outline-offset: -2px;
}
.b {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.n {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.nm {
  font-size: 13px;
  line-height: 18px;
}
.tag {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 17px;
  padding: 0 6px;
  border-radius: 4px;
  background: var(--muted);
  font-size: 10.5px;
  color: var(--muted-foreground);
}
.tag i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}
.m {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 14px;
  font-size: 11.5px;
  color: var(--muted-foreground);
  white-space: nowrap;
}
.m i {
  flex: none;
  min-width: 4px;
  height: 6px;
  border-radius: 3px;
  transition: width var(--dur-3) var(--ease-out);
}
</style>
