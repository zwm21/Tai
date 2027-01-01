<script setup lang="ts">
// 设置 › 行为 › 外部任务计时接口 (#464): 开关、服务状态、活跃并行任务会话展示与一键复制接入配置。
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { t, tn } from "../../i18n";
import { api, isTauri, type ActiveTask, type AppInfo, type TaskSetup } from "../../lib/api";
import { fail, toast } from "../../lib/store";
import { dur } from "../../lib/time";
import { copyText } from "../../lib/ui";
import { Button, IconButton, Segmented, Switch, type SegOption } from "../ui";
import SettingRow from "./SettingRow.vue";

const props = defineProps<{ info: AppInfo | null; busy?: boolean }>();
const emit = defineEmits<{ refresh: [] }>();
const on = defineModel<boolean>({ required: true });

const setup = ref<TaskSetup>();
const which = ref<keyof TaskSetup>("claude");
const tasks = ref<ActiveTask[]>([]);

const options = computed<SegOption<keyof TaskSetup>[]>(() => [
  { value: "claude", label: t("set.task.claude") },
  { value: "codex", label: t("set.task.codex") },
  { value: "cli", label: t("set.task.cli") },
  { value: "http", label: t("set.task.http") },
]);

const port = computed(() => props.info?.taskPort ?? 8909);
const endpoint = computed(() => `${"127.0.0.1"}:${port.value}/api/v1/task`);
const text = computed(() => setup.value?.[which.value] ?? "");
const hint = computed(() => t(`set.task.hint.${which.value}`));

async function loadSetup() {
  try {
    setup.value = await api.taskApiSetup();
  } catch (e) {
    fail(e);
  }
}

async function loadTasks() {
  if (!on.value) {
    tasks.value = [];
    return;
  }
  try {
    tasks.value = await api.activeTasks();
  } catch {
    // 后台刷新无需打扰用户
  }
}

let pollTimer: number | undefined;
function syncPolling() {
  clearInterval(pollTimer);
  pollTimer = undefined;
  if (on.value && tasks.value.length > 0) {
    pollTimer = window.setInterval(() => void loadTasks(), 5000);
  }
}

watch(tasks, syncPolling);
watch(
  [on, port],
  ([v]) => {
    if (!v) {
      tasks.value = [];
      syncPolling();
      return;
    }
    void loadSetup();
    void loadTasks();
  },
  { immediate: true },
);

let unlisten: UnlistenFn | undefined;
onMounted(async () => {
  if (isTauri) {
    unlisten = await listen("tai://tasks", () => void loadTasks());
  }
});
onBeforeUnmount(() => {
  unlisten?.();
  clearInterval(pollTimer);
});

const copy = () => copyText(text.value).then(() => toast(t("common.copied")), fail);
</script>

<template>
  <SettingRow
    icon="terminal"
    :tone="on && info && !info.taskServerRunning && !info.sandbox ? 'danger' : 'neutral'"
    :label="t('set.task')"
    :description="t('set.task.d')"
    :keywords="t('set.task.kw')"
    :stack="on"
  >
    <template #control>
      <Button
        v-if="on && info && !info.taskServerRunning && !info.sandbox"
        size="sm"
        variant="ghost"
        icon="refresh"
        :loading="busy"
        @click="emit('refresh')"
      >
        {{ t("set.srv.refresh") }}
      </Button>
      <Switch v-model="on" size="sm" />
    </template>

    <div v-if="on" class="task-panel">
      <div class="srv-line">
        <span v-if="!info" class="stt muted"><span class="sd idle" />{{ t("set.srv.checking") }}</span>
        <span v-else-if="info.taskServerRunning" class="stt ok">
          <span class="sd" />{{ t("set.srv.on") }} · <span class="mono">{{ endpoint }}</span>
        </span>
        <span v-else-if="info.sandbox" class="stt muted"><span class="sd idle" />{{ t("set.srv.testLong") }}</span>
        <span v-else-if="info.taskError === 'inUse'" class="stt bad"><span class="sd" />{{ t("set.task.inUse", { port }) }}</span>
        <span v-else-if="info.taskError === 'reserved'" class="stt bad"><span class="sd" />{{ t("set.task.reserved", { port }) }}</span>
        <span v-else class="stt bad"><span class="sd" />{{ t("set.srv.other") }}</span>

        <span v-if="tasks.length" class="live-count tnum">{{ tn("set.task.live", tasks.length) }}</span>
      </div>

      <div v-if="tasks.length" class="task-list">
        <div v-for="tk in tasks" :key="`${tk.app}:${tk.id}`" class="task-chip">
          <span class="tk-dot" :class="tk.status" />
          <span class="tk-app">{{ tk.app }}</span>
          <span class="tk-id mono">{{ tk.id }}</span>
          <span class="tk-state">{{ t(tk.status === "working" ? "set.task.working" : "set.task.paused") }}</span>
          <span class="tk-dur tnum">{{ dur(tk.activeSeconds) }}</span>
        </div>
      </div>

      <template v-if="setup">
        <div class="bar">
          <Segmented v-model="which" :options="options" size="sm" :aria-label="t('set.task.which')" />
        </div>
        <p class="hint">{{ hint }}</p>
        <div class="box">
          <pre class="tnum">{{ text }}</pre>
          <IconButton icon="copy" size="sm" :title="t('common.copy')" @click="copy" />
        </div>
      </template>
    </div>
  </SettingRow>
</template>

<style scoped>
.task-panel {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
  width: 100%;
}
.srv-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  font-size: 11.5px;
}
.stt {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.stt.ok {
  color: var(--success);
}
.stt.bad {
  color: var(--destructive);
}
.stt.muted {
  color: var(--muted-foreground);
}
.sd {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}
.sd.idle {
  opacity: 0.6;
}
.live-count {
  font-size: 11px;
  font-weight: 500;
  color: var(--foreground);
}
.task-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  width: 100%;
}
.task-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--muted);
  font-size: 11px;
}
.tk-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--success);
}
.tk-dot.paused {
  background: var(--warning);
}
.tk-app {
  font-weight: 600;
  color: var(--foreground);
}
.tk-id {
  color: var(--muted-foreground);
}
.tk-state {
  color: var(--muted-foreground);
}
.tk-dur {
  font-weight: 500;
  color: var(--foreground);
}
.bar {
  display: flex;
  align-items: center;
  gap: 8px;
}
.hint {
  margin: 0;
  font-size: 11px;
  line-height: 1.45;
  color: var(--muted-foreground);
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
  max-height: 210px;
  overflow-y: auto;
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
