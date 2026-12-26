<script setup lang="ts">
import { ref } from "vue";
import { t } from "../../i18n";
import { api, EMOJI_COUNT, emojiIconFile } from "../../lib/api";
import { useEmojiBox } from "../../lib/emoji";
import { squarePng } from "../../lib/picture";
import { fail } from "../../lib/store";
import { say } from "../msg";
import Box from "./Box.vue";
import Btn from "./Btn.vue";
import Img from "./Img.vue";
import Pop from "./Pop.vue";
import Scroll from "./Scroll.vue";

const file = defineModel<string>({ required: true });
const open = ref(false);
const box = ref<HTMLElement>();
const more = ref<HTMLInputElement>();
const icons = Array.from({ length: EMOJI_COUNT }, (_, i) => emojiIconFile(i + 1));
function pick(f: string) {
  file.value = f;
  open.value = false;
}
const { text, bad } = useEmojiBox(async (png) => pick(await api.saveCategoryIcon(png)));
async function read(e: Event) {
  const el = e.target as HTMLInputElement;
  const f = el.files?.[0];
  el.value = "";
  if (!f) return;
  open.value = false;
  if (f.size > 1024 * 1024) return say(t("simple.icon.tooBig"), "error", "ImportantBadge12");
  try {
    file.value = await api.saveCategoryIcon(await squarePng(f));
  } catch (err) {
    fail(err);
  }
}
</script>

<template>
  <button ref="box" type="button" class="o-icon" data-c="IconSelect" :aria-label="t('simple.icon.pick')" @click="open = !open">
    <Img :file="file" :size="30" />
    <Pop v-model:open="open" :at="box" :dx="2.6" :dy="-1.5" grey>
      <div class="in">
        <span class="tt">{{ t("simple.icon.pick") }}</span>
        <Scroll class="sc">
          <div class="all">
            <button v-for="f in icons" :key="f" type="button" :class="{ on: f === file }" @click="pick(f)"><Img :file="f" :size="25" /></button>
          </div>
        </Scroll>
        <Box v-model="text" class="type" :placeholder="t('catEdit.emoji')" :error="bad ? t('catEdit.emojiNone') : ''" />
        <Btn class="own" icon="Photo" :width="120" @click="more?.click()">{{ t("simple.icon.own") }}</Btn>
        <input ref="more" type="file" accept="image/png,image/jpeg" hidden @change="read" />
      </div>
    </Pop>
  </button>
</template>

<style scoped>
.t1 .o-icon {
  display: grid;
  place-items: center;
  width: 80px;
  height: 80px;
  border: 2px solid #f7f8fa;
  border-radius: 11px;
}
.t1 .o-icon:hover {
  background: var(--o-hover);
}
.in {
  display: flex;
  flex-direction: column;
  width: 273px;
  max-height: 344px;
  padding: 10px;
}
.tt {
  color: var(--o-default);
}
.sc {
  flex: 1;
}
.all {
  display: flex;
  flex-wrap: wrap;
  margin-top: 10px;
}
.t1 .all button {
  display: grid;
  place-items: center;
  width: 35px;
  height: 35px;
  border: 2px solid transparent;
  border-radius: 6px;
  background: transparent padding-box;
}
.t1 .all button:hover {
  background-color: var(--o-hover);
}
.t1 .all .on {
  background-color: var(--o-theme);
}
.all button > * {
  transform: scale(0.7);
  transition: transform 0.3s linear;
}
.all .on > * {
  transform: none;
}
.type {
  flex: none;
  margin: 8px 0;
}
.own {
  align-self: flex-end;
}
</style>
