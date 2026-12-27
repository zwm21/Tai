<script setup lang="ts">
// One link group row: the name is plain text that turns into an input on click; enter/blur commits a valid trimmed
// name, a bad name or Esc goes back to the stored one.
import { computed, ref, watch } from "vue";
import { t, tn } from "../../i18n";
import type { Link } from "../../lib/api";
import { chartVar } from "../../lib/charts";
import { IconButton, Input } from "../ui";
import StringList from "../StringList.vue";
import SettingRow from "./SettingRow.vue";

const props = defineProps<{ link: Link; index: number; links: Link[] }>();
const emit = defineEmits<{ remove: [] }>();

const editing = ref(false);
const name = ref(props.link.Name);
watch(
  () => props.link.Name,
  (n) => (name.value = n),
);
const taken = (trimmed: string) => props.links.some((l, j) => j !== props.index && l.Name.trim() === trimmed);
const bad = computed(() => {
  const trimmed = name.value.trim();
  if (!trimmed) return t("set.links.nameEmpty");
  return taken(trimmed) ? t("set.links.nameTaken") : "";
});
function startEdit() {
  name.value = props.link.Name;
  editing.value = true;
}
/** A valid trimmed name is written back; otherwise the box returns to the stored name. */
function commit() {
  if (!editing.value) return;
  const trimmed = name.value.trim();
  if (trimmed && !taken(trimmed)) props.link.Name = name.value = trimmed;
  else name.value = props.link.Name;
  editing.value = false;
}
function cancel() {
  if (!editing.value) return;
  name.value = props.link.Name;
  editing.value = false;
}
function state(l: Link): { text: string; cls: string } {
  const n = l.ProcessList.length;
  if (n >= 2) return { text: tn("set.links.active", n), cls: "ok" };
  if (n === 1) return { text: t("set.links.one"), cls: "warn" };
  return { text: t("set.links.zero"), cls: "warn" };
}
</script>

<template>
  <SettingRow icon="link" :keywords="`${t('set.links.kw')} ${link.Name} ${link.ProcessList.join(' ')}`" stack>
    <template #label>
      <i class="gsq" :style="{ background: chartVar(index) }" />
      <template v-if="editing">
        <Input
          v-model="name"
          size="sm"
          class="name"
          :maxlength="20"
          :invalid="!!bad"
          :placeholder="t('set.links.name')"
          autofocus
          select-on-focus
          @enter="commit"
          @blur="commit"
          @escape="cancel"
        />
        <span v-if="bad" class="err">{{ bad }}</span>
      </template>
      <button v-else type="button" class="nm" :title="t('common.edit')" @click="startEdit">
        <span class="truncate" :class="{ none: !link.Name.trim() }">{{ link.Name.trim() || t("set.links.name") }}</span>
      </button>
    </template>
    <template #control>
      <span class="st tnum" :class="state(link).cls">{{ state(link).text }}</span>
      <IconButton icon="trash" :title="t('set.links.delete')" size="sm" danger @click="emit('remove')" />
    </template>
    <StringList v-model="link.ProcessList" :placeholder="t('set.links.placeholder')" :regex="false" :empty-text="t('set.links.empty')" :max-height="88" />
  </SettingRow>
</template>

<style scoped>
.gsq {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 3px;
  transition: background-color 200ms;
}
.nm {
  display: inline-flex;
  align-items: center;
  min-width: 0;
  max-width: 100%;
  height: var(--h-sm);
  padding: 0 6px;
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  font: inherit;
  font-weight: normal;
  color: var(--foreground);
  cursor: pointer;
  transition: background var(--dur-1);
}
.none {
  color: var(--subtle-foreground);
}
.nm:hover {
  background: var(--hover);
}
.nm:active {
  background: var(--hover-strong);
}
.nm:focus-visible {
  outline: 2px solid var(--ring);
  outline-offset: 0;
}
.name {
  width: 168px;
  font-weight: var(--fw-semibold);
}
.err {
  font-size: var(--fs-xs);
  color: var(--destructive);
  white-space: nowrap;
}
.st {
  font-size: 12px;
  white-space: nowrap;
  color: var(--muted-foreground);
}
.st.warn {
  color: var(--warning);
}
</style>
