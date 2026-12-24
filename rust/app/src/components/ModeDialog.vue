<script setup lang="ts">
// 极简 or 完整, asked once when Tai is opened (lib/mode.ts). It has no way out but a choice; 设置 › 外观 changes it later.
import { computed, ref } from "vue";
import { t } from "../i18n";
import { legacyDialog } from "../lib/legacy";
import { UI_MODES, modeOpen, setMode, type UiMode } from "../lib/mode";
import { fail, onScreen } from "../lib/store";
import { Dialog } from "./ui";

const open = computed(() => modeOpen.value && onScreen.value && !legacyDialog.busy);
const saving = ref(false);
async function choose(m: UiMode) {
  saving.value = true;
  try {
    await setMode(m);
  } catch (e) {
    fail(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Dialog :open="open" :title="t('mode.title')" :description="t('mode.d')" :width="560" :close-on-mask="false" :close-on-esc="false" :show-close="false">
    <div class="two">
      <button v-for="m in UI_MODES" :key="m" type="button" class="m" :disabled="saving" @click="choose(m)">
        <span class="pic" :class="m" aria-hidden="true">
          <template v-if="m === 'simple'">
            <span class="side"><i v-for="n in 4" :key="n" /></span>
            <span class="page">
              <span class="pair"><b v-for="n in 2" :key="n"><u v-for="(w, i) in n === 1 ? [90, 62, 40] : [70, 44, 28]" :key="i" :style="{ width: w + '%' }" /></b></span>
              <span class="grid"><b v-for="n in 8" :key="n" /></span>
            </span>
          </template>
          <template v-else>
            <span class="nav" />
            <span class="bento">
              <b class="bars"><u v-for="(h, i) in [35, 60, 48, 80, 55, 92, 40, 66, 50]" :key="i" :style="{ height: h + '%' }" /></b>
              <b class="lines"><u v-for="(w, i) in [80, 60, 70]" :key="i" :style="{ width: w + '%' }" /></b>
              <b class="heat"><u v-for="n in 28" :key="n" :class="`l${(n * 7) % 5}`" /></b>
              <b class="tree"><u /><u /><u /></b>
              <b class="lines"><u v-for="(w, i) in [90, 66, 48]" :key="i" :style="{ width: w + '%' }" /></b>
              <b class="bars web"><u v-for="(h, i) in [70, 45, 84, 56, 38, 62]" :key="i" :style="{ height: h + '%' }" /></b>
            </span>
          </template>
        </span>
        <strong>{{ t(`mode.${m}`) }}</strong>
        <span class="d">{{ t(`mode.${m}.d`) }}</span>
      </button>
    </div>
  </Dialog>
</template>

<style scoped>
.two {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  padding: 2px;
}
.m {
  display: flex;
  flex-direction: column;
  padding: 10px 10px 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  text-align: left;
  transition: border-color var(--dur-1);
}
.m:hover,
.m:focus-visible {
  border-color: var(--foreground);
}
.m:focus-visible {
  outline: none;
}
strong {
  margin-top: 12px;
  font-size: 13px;
  font-weight: var(--fw-semibold);
}
.d {
  margin-top: 2px;
  font-size: 12px;
  line-height: 17px;
  color: var(--muted-foreground);
}
/* small sketches of the two */
.pic {
  height: 142px;
  display: flex;
  gap: 6px;
  padding: 7px;
  border-radius: 6px;
  background: var(--muted);
}
.pic b {
  display: flex;
  min-width: 0;
  background: var(--card);
  border-radius: 4px;
}
.pic u {
  background: var(--primary);
  border-radius: 1.5px;
}
.side {
  width: 16px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 7px;
  padding-top: 4px;
}
.side i {
  width: 8px;
  height: 8px;
  border-radius: 2px;
  background: var(--input-strong);
}
.side i:first-child {
  background: var(--foreground);
}
.page {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.pair {
  height: 62px;
  display: grid;
  grid-template-columns: 3fr 2fr;
  gap: 6px;
}
.pair b,
.lines {
  flex-direction: column;
  justify-content: center;
  gap: 8px;
  padding: 0 8px;
}
.pair u,
.lines u {
  height: 5px;
}
.pair b:last-child u,
.web u {
  background: var(--web);
}
.grid {
  flex: 1;
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  grid-auto-rows: 1fr;
  gap: 6px;
}
.full {
  flex-direction: column;
}
.nav {
  align-self: center;
  flex: none;
  width: 64px;
  height: 7px;
  border-radius: 3px;
  background: var(--input-strong);
}
.bento {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 5fr 4fr 3fr;
  grid-template-rows: repeat(2, minmax(0, 1fr));
  gap: 5px;
}
.bars {
  align-items: flex-end;
  gap: 2px;
  padding: 6px 6px 5px;
}
.bars u {
  flex: 1;
}
.bento .lines {
  gap: 6px;
  padding: 0 6px;
}
.bento .lines u {
  height: 4px;
  background: var(--input-strong);
}
.bento .heat {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 1.5px;
  padding: 6px;
}
.heat .l0 {
  background: var(--heat-0);
}
.heat .l1 {
  background: var(--heat-1);
}
.heat .l2 {
  background: var(--heat-2);
}
.heat .l3 {
  background: var(--heat-3);
}
.bento .tree {
  display: grid;
  grid-template: 1fr 1fr / 3fr 2fr;
  gap: 2px;
  padding: 6px;
}
.tree u {
  background: var(--web);
}
.tree u:first-child {
  grid-row: span 2;
}
.tree u:last-child {
  opacity: 0.55;
}
</style>
