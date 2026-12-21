<script setup lang="ts">
withDefaults(defineProps<{ vertical?: boolean; label?: string; spacing?: number; height?: number }>(), {
  vertical: false,
  spacing: 8,
  height: 16,
});
</script>

<template>
  <span
    v-if="vertical"
    class="ui-div-v"
    role="separator"
    aria-orientation="vertical"
    :style="{ height: height + 'px', margin: `0 ${spacing}px` }"
  />
  <div v-else-if="label" class="ui-div-l" role="separator" :style="{ margin: `${spacing}px 0` }">
    <span class="ln" /><span class="lb">{{ label }}</span><span class="ln" />
  </div>
  <div v-else class="ui-div-h" role="separator" :style="{ margin: `${spacing}px 0` }" />
</template>

<style scoped>
.ui-div-v {
  display: inline-block;
  width: 1px;
  flex: none;
  align-self: center;
  background: var(--border);
}
.ui-div-h {
  height: 1px;
  width: 100%;
  background: var(--border);
}
.ui-div-l {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
}
.ln {
  flex: 1;
  height: 1px;
  background: var(--border);
}
.lb {
  font-size: var(--fs-xs);
  color: var(--subtle-foreground);
  white-space: nowrap;
}
</style>
