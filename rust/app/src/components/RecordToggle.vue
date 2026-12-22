<script setup lang="ts">
// Top-bar recording switch (design/13 §4; owner: "录制用户应该可以点击来启动或者停止录制"). It reads as a control,
// not a status pill: [state dot + word] then a small action glyph that says what a click does —
//   recording (tracking / idle / away / locked): dot (green breathing while tracking) + "记录中" + ■ stop glyph;
//   paused: hollow dot + "已停止" + ▶ start glyph, tinted so it's obvious recording is off.
// Hover swaps the word for the action ("停止记录" / "开始记录"). Click → api.setPaused(!paused); the returned status is
// applied at once; the tai://status event / 3s poll keep it in sync with the tray item 暂停记录 / 继续记录.
import { computed, ref } from "vue";
import { api, isTauri } from "../lib/api";
import { fail, state } from "../lib/store";
import { Tooltip } from "./ui";

const st = computed(() => state.status.state);
const paused = computed(() => st.value === "paused");
const proc = computed(() => state.status.process ?? "");
const WORD: Record<string, string> = { tracking: "记录中", idle: "记录中", away: "记录中", locked: "记录中", paused: "已停止", error: "出错了" };
const word = computed(() => WORD[st.value] ?? "记录中");
const action = computed(() => (paused.value ? "开始记录" : "停止记录"));
const hover = ref(false);
const tip = computed(() => {
  switch (st.value) {
    case "paused":
      return "记录已停止 · 点击开始记录";
    case "tracking":
      return `${proc.value ? `正在记录：${proc.value}` : "正在记录"} · 点击停止记录`;
    case "away":
      return "正在记录（你离开了，暂不计时）· 点击停止记录";
    case "error":
      return "记录出错，正在自动重试 · 可在 设置 › 关于 复制诊断信息";
    case "locked":
      return "正在记录（屏幕已锁定，暂不计时）· 点击停止记录";
    default:
      return "正在记录（没有前台活动）· 点击停止记录";
  }
});

const busy = ref(false);
async function toggle() {
  if (busy.value || !isTauri) return;
  busy.value = true;
  try {
    state.status = await api.setPaused(!paused.value);
  } catch (e) {
    fail(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Tooltip :content="tip" placement="bottom" class="rt-tip">
    <button
      type="button"
      class="rt"
      :class="st"
      role="switch"
      :aria-checked="!paused"
      :aria-label="action"
      :disabled="busy"
      @click="toggle"
      @mouseenter="hover = true"
      @mouseleave="hover = false"
    >
      <span class="sdot" />
      <span class="txt">{{ hover ? action : word }}</span>
      <span class="act" aria-hidden="true">
        <svg v-if="paused" width="8" height="8" viewBox="0 0 8 8"><path d="M1.5 0.8v6.4L7.2 4z" fill="currentColor" /></svg>
        <span v-else class="stop" />
      </span>
    </button>
  </Tooltip>
</template>

<style scoped>
.rt-tip {
  min-width: 0;
  flex-shrink: 1;
  max-width: 220px;
}
.rt {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  max-width: 100%;
  height: 24px;
  padding: 0 9px 0 8px;
  border-radius: var(--radius-md);
  background: transparent;
  box-shadow: inset 0 0 0 1px var(--border);
  font-size: var(--fs-sm);
  font-weight: var(--fw-medium);
  line-height: 1;
  color: var(--muted-foreground);
  cursor: pointer;
  transition: background var(--dur-1), color var(--dur-1), box-shadow var(--dur-1);
}
.rt:hover {
  background: var(--hover);
  color: var(--foreground);
}
.rt:disabled {
  cursor: progress;
}
.txt {
  min-width: 2.6em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sdot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex: none;
  background: var(--success);
}
.tracking .sdot {
  animation: rt-breathe 2.4s var(--ease-in-out) infinite alternate;
}
.rt.paused .sdot {
  background: transparent;
  box-shadow: inset 0 0 0 1.5px var(--muted-foreground);
}
/* error: red like the 设置 status dots, so a green dot never sits next to 出错了 */
.rt.error .sdot {
  background: var(--destructive);
}
.rt.error {
  color: var(--destructive);
}
/* the action glyph: what a click does */
.act {
  flex: none;
  display: inline-grid;
  place-items: center;
  width: 16px;
  height: 16px;
  margin-right: -4px;
  border-radius: 4px;
  background: var(--muted);
  color: var(--foreground);
  transition: background var(--dur-1), color var(--dur-1);
}
.stop {
  width: 7px;
  height: 7px;
  border-radius: 1.5px;
  background: currentColor;
}
.rt:hover .act {
  background: var(--foreground);
  color: var(--background);
}
.rt.paused {
  color: var(--foreground);
  box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--primary) 55%, var(--border));
}
.rt.paused .act {
  background: var(--primary);
  color: var(--primary-foreground, #fff);
}
@keyframes rt-breathe {
  from {
    opacity: 1;
  }
  to {
    opacity: 0.45;
  }
}
@media (prefers-reduced-motion: reduce) {
  .tracking .sdot {
    animation: none;
  }
}
</style>
