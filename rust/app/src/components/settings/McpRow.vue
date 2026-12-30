<script setup lang="ts">
// 数据 › 允许 AI 工具查询: the switch, and what to enter in the AI tool while it is on.
import { computed, ref, watch } from "vue";
import { t } from "../../i18n";
import { api, type McpSetup } from "../../lib/api";
import { fail, toast } from "../../lib/store";
import { copyText } from "../../lib/ui";
import { IconButton, Segmented, Switch, type SegOption } from "../ui";
import SettingRow from "./SettingRow.vue";

const on = defineModel<boolean>({ required: true });
const setup = ref<McpSetup>();
const which = ref<keyof McpSetup>("json");
const options = computed<SegOption[]>(() => [
  { value: "json", label: t("set.mcp.json") },
  { value: "claude", label: t("set.mcp.claude") },
  { value: "codex", label: t("set.mcp.codex") },
]);
const text = computed(() => setup.value?.[which.value] ?? "");
watch(
  on,
  async (v) => {
    if (!v || setup.value) return;
    try {
      setup.value = await api.mcpSetup();
    } catch (e) {
      fail(e);
    }
  },
  { immediate: true },
);
const copy = () => copyText(text.value).then(() => toast(t("common.copied")), fail);
</script>

<template>
  <SettingRow icon="terminal" :label="t('set.mcp')" :description="t('set.mcp.d')" :keywords="t('set.mcp.kw')" stack>
    <template #control>
      <Switch v-model="on" size="sm" />
    </template>
    <div v-if="on && setup" class="mcp">
      <Segmented v-model="which" :options="options" size="sm" :aria-label="t('set.mcp.which')" />
      <div class="box">
        <pre class="tnum">{{ text }}</pre>
        <IconButton icon="copy" size="sm" :title="t('common.copy')" @click="copy" />
      </div>
    </div>
  </SettingRow>
</template>

<style scoped>
.mcp {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}
.box {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  width: 100%;
  padding: 8px 8px 8px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--muted);
}
pre {
  flex: 1;
  min-width: 0;
  margin: 0;
  padding: 3px 0;
  font-family: var(--font-mono, ui-monospace, Consolas, monospace);
  font-size: 11.5px;
  line-height: 1.5;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
}
</style>
