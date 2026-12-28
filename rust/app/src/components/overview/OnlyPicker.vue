<script setup lang="ts">
// 只看: the categories, apps or websites a card counts. Nothing chosen = all.
import { computed, ref, watch } from "vue";
import { t as tx } from "../../i18n";
import { fail } from "../../lib/store";
import AppIcon from "../AppIcon.vue";
import Icon from "../Icon.vue";
import { Checkbox, Popover, SearchInput } from "../ui";
import { choices, datumName, isWeb, keyOf, type Choice, type Datum } from "./recipe";

const props = defineProps<{ datum: Datum; end: string }>();
const emit = defineEmits<{ change: [d: Partial<Datum>] }>();
const open = ref(false);
const q = ref("");
const all = ref<{ cats: Choice[]; items: Choice[] } | null>(null);
const web = computed(() => isWeb(props.datum.m));
const some = computed(() => !!(props.datum.cats?.length || props.datum.items?.length));
const label = computed(() => (some.value ? datumName(props.datum) : tx("common.all")));
watch([open, web], async ([o]) => {
  if (!o) return;
  q.value = "";
  try {
    all.value = await choices(web.value, props.end);
  } catch (e) {
    fail(e);
  }
});
const groups = computed(() => {
  const k = q.value.trim().toLowerCase();
  const has = (l: Choice[]) => (k ? l.filter((x) => x.name.toLowerCase().includes(k)) : l);
  // chosen, but not used for a year or no longer there
  const more = (key: "cats" | "items", l: Choice[]) => [...(props.datum[key] ?? []).filter((x) => !l.some((c) => same(key, c.key, x))).map((x): Choice => ({ key: x, name: x, icon: key === "items" ? "" : undefined })), ...l];
  return all.value ? ([["cats", has(more("cats", all.value.cats))], ["items", has(more("items", all.value.items)).slice(0, 200)]] as const) : [];
});
/** The name of a program can come in other letters. */
const same = (key: "cats" | "items", a: string, b: string) => (key === "cats" ? a === b : keyOf(a) === keyOf(b));
const isOn = (key: "cats" | "items", id: string) => !!props.datum[key]?.some((x) => same(key, x, id));
function toggle(key: "cats" | "items", id: string) {
  const now = props.datum[key] ?? [];
  const next = isOn(key, id) ? now.filter((x) => !same(key, x, id)) : [...now, id];
  emit("change", { [key]: next.length ? next : undefined });
}
</script>

<template>
  <Popover v-model:open="open" align="end" :width="240" padding="sm">
    <template #trigger="{ toggle: show }">
      <button type="button" class="tr" :class="{ some }" @click="show"><span class="truncate">{{ label }}</span><Icon name="down" :size="12" /></button>
    </template>
    <div class="op">
      <SearchInput v-model="q" size="sm" />
      <div class="ls">
        <button v-if="some && !q" type="button" class="all" @click="emit('change', { cats: undefined, items: undefined })">{{ tx("common.all") }}</button>
        <template v-for="[key, list] in groups" :key="key">
          <div v-if="list.length" class="hd">{{ tx(key === "cats" ? "common.category" : web ? "common.site" : "common.app") }}</div>
          <Checkbox v-for="x in list" :key="x.key" class="it" :model-value="isOn(key, x.key)" @change="toggle(key, x.key)">
            <span class="nm"><AppIcon v-if="x.icon !== undefined" :file="x.icon || undefined" :name="x.name" :size="14" :radius="3" /><i v-else :style="{ background: x.color }" /><span class="truncate">{{ x.name }}</span></span>
          </Checkbox>
        </template>
      </div>
    </div>
  </Popover>
</template>

<style scoped>
.tr {
  display: flex;
  align-items: center;
  gap: 4px;
  width: 100%;
  min-width: 0;
  height: 28px;
  padding: 0 8px;
  box-sizing: border-box;
  border: 1px solid var(--input);
  border-radius: 6px;
  font-size: 12px;
  color: var(--muted-foreground);
}
.tr > span {
  flex: 1;
  text-align: left;
}
.tr.some {
  color: var(--foreground);
}
.tr:hover {
  border-color: var(--input-strong);
}
.tr:focus-visible {
  outline: 2px solid var(--ring);
}
.op {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.ls {
  max-height: 300px;
  overflow: hidden auto;
}
.hd {
  padding: 8px 4px 3px;
  font-size: 11px;
  color: var(--muted-foreground);
}
.all {
  padding: 4px;
  font-size: 12px;
  color: var(--primary-text);
}
.it {
  display: flex;
  height: 26px;
  padding: 0 4px;
  border-radius: 5px;
  font-size: 12px;
}
.it:hover {
  background: var(--muted);
}
.it :deep(.lb) {
  flex: 1;
  min-width: 0;
}
.nm {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
i {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 3px;
}
</style>
