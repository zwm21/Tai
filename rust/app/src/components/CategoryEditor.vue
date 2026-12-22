<script setup lang="ts">
// Create / edit dialog for app and web categories (built on ui/Dialog).
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api, emojiIconFile, iconUrl, EMOJI_COUNT, type Category, type WebCategory } from "../lib/api";
import { fail, loadCategories, state, toast } from "../lib/store";
import { confirm } from "../lib/ui";
import { normalizeColor, parseRgb, resolveColor } from "../lib/charts";
import { oklch } from "../lib/palette";
import Icon from "./Icon.vue";
import { Button, Dialog, IconButton, Input, Switch } from "./ui";

const props = defineProps<{ kind: "app" | "web"; value: Category | WebCategory | null }>();
/** `id` = the saved category's id (new or edited); absent after a delete or cancel. */
const emit = defineEmits<{ close: [saved: boolean, id?: number] }>();

/** Fixed hue swatches (stored values, not chrome): 12 saturated OKLCH hues 30° apart (chroma 0.17, never pastel —
 *  design/12 §2) plus a neutral, generated once so a category can keep a stable colour across palette rolls. The
 *  display layer (lib/charts normalizeColor) evens out lightness for both themes. The live palette row (below) is
 *  listed first and is the default for a new category. */
const HUE_NAMES = ["红", "橙", "琥珀", "黄", "青柠", "绿", "青", "湖蓝", "蓝", "靛", "紫", "品红"];
const SWATCHES = [
  ...HUE_NAMES.map((n, i) => ({ c: oklch(0.64, 0.17, 25 + i * 30), n })),
  { c: oklch(0.55, 0.012, 286), n: "锌灰" },
];
/** The 8 chart colours of the current (random) palette, resolved to hex so they can be stored in the DB. */
const toHex = (css: string) => {
  const [r, g, b] = parseRgb(resolveColor(css));
  return "#" + [r, g, b].map((x) => Math.round(x).toString(16).padStart(2, "0")).join("");
};
const paletteSwatches = ref<{ c: string; n: string }[]>([]);
const readPalette = () =>
  (paletteSwatches.value = [1, 2, 3, 4, 5, 6, 7, 8].map((i) => ({ c: toHex(`var(--chart-${i})`), n: `当前配色 ${i}` })));
/** colours already used by the other categories of this kind (web categories must be unique) */
const used = () =>
  new Set(
    (props.kind === "app" ? state.categories : state.webCategories)
      .filter((c) => c.id !== props.value?.id)
      .map((c) => c.color.toLowerCase()),
  );
onMounted(() => {
  readPalette();
  // a new category defaults to the first palette colour no other category uses
  if (!editing) {
    const u = used();
    const pick = paletteSwatches.value.find((s) => !u.has(s.c)) ?? SWATCHES.find((s) => !u.has(s.c));
    if (pick) form.color = pick.c;
  }
  window.addEventListener("tai:palette", readPalette);
});
onBeforeUnmount(() => window.removeEventListener("tai:palette", readPalette));

const v = props.value as Partial<Category> | null;
const editing = !!v?.id;
const form = reactive({
  id: v?.id ?? 0,
  name: v?.name ?? "",
  iconFile: v?.iconFile || emojiIconFile(1 + ((Math.random() * EMOJI_COUNT) | 0)),
  color: v?.color || SWATCHES[(Math.random() * HUE_NAMES.length) | 0].c,
  isDirectoryMatch: v?.isDirectoryMatch ?? false,
  directories: [...(v?.directories ?? [])],
});

const open = ref(true);
const saving = ref(false);
const pickingIcon = ref(false);
const invalid = ref(false);
let saved = false;
let savedId: number | undefined;
let suspended = false;

const isPreset = computed(() => [...SWATCHES, ...paletteSwatches.value].some((s) => s.c === form.color.toLowerCase()));
/** what the rest of the app will display (DB colour through lib/charts normalizeColor) */
const shown = computed(() => (/^#[0-9a-f]{6}$/i.test(form.color) ? normalizeColor(form.color) : form.color));
const noun = props.kind === "app" ? "应用" : "网站";
const title = editing ? "编辑分类" : "新建分类";
const description = editing ? undefined : `新建一个${noun}分类，之后可在分类中添加${noun}`;

function onClosed() {
  if (suspended) return;
  // let the leave transition play before the parent unmounts us
  setTimeout(() => emit("close", saved, savedId), 140);
}

function pickEmoji(i: number) {
  form.iconFile = emojiIconFile(i);
  pickingIcon.value = false;
}

async function addDir() {
  try {
    const d = await openDialog({ directory: true, multiple: false, title: "选择要匹配的目录" });
    if (typeof d === "string" && d && !form.directories.includes(d)) form.directories.push(d);
  } catch (e) {
    fail(e);
  }
}

async function save() {
  const name = form.name.trim();
  if (!name) {
    invalid.value = true;
    toast("请输入分类名称", "error");
    return;
  }
  saving.value = true;
  try {
    if (props.kind === "app") {
      savedId = await api.saveCategory({
        id: form.id,
        name,
        iconFile: form.iconFile,
        color: form.color,
        isDirectoryMatch: form.isDirectoryMatch,
        directories: form.directories,
      });
    } else {
      savedId = await api.saveWebCategory({ id: form.id, name, iconFile: form.iconFile, color: form.color });
    }
    await loadCategories();
    toast(editing ? "已保存" : `已创建分类「${name}」`);
    saved = true;
    open.value = false;
  } catch (e) {
    fail(e);
  } finally {
    saving.value = false;
  }
}

async function remove() {
  // The imperative confirm dialog is mounted before us and would render underneath; hide ourselves meanwhile.
  suspended = true;
  open.value = false;
  const ok = await confirm("删除分类", `确定删除「${v?.name ?? form.name}」吗？其中的${noun}将变为未分类。`, { ok: "删除", danger: true });
  if (!ok) {
    open.value = true;
    await nextTick();
    suspended = false;
    return;
  }
  suspended = false;
  try {
    savedId = undefined;
    if (props.kind === "app") await api.deleteCategory(form.id);
    else await api.deleteWebCategory(form.id);
    await loadCategories();
    toast("已删除");
    saved = true;
  } catch (e) {
    fail(e);
  }
  onClosed();
}
</script>

<template>
  <Dialog v-model:open="open" :title="title" :description="description" :width="400" :busy="saving" @close="onClosed">
    <div class="form">
      <!-- name + icon -->
      <div class="fr">
        <label class="fl">名称</label>
        <div class="fc row-6">
          <button
            type="button"
            class="emo-btn"
            :class="{ on: pickingIcon }"
            :style="{ '--c': shown }"
            title="选择图标"
            @click="pickingIcon = !pickingIcon"
          >
            <img v-if="iconUrl(form.iconFile)" :src="iconUrl(form.iconFile)" alt="" />
            <Icon v-else name="tag" :size="14" />
            <i class="csq" />
          </button>
          <Input
            v-model="form.name"
            class="grow"
            placeholder="例如：开发、娱乐、学习"
            :maxlength="20"
            :invalid="invalid"
            autofocus
            @update:model-value="invalid = false"
            @enter="save"
          >
            <template #suffix><span class="cnt tnum">{{ form.name.length }}/20</span></template>
          </Input>
        </div>
      </div>

      <!-- emoji grid (inline: a Popover would render under the dialog mask) -->
      <Transition name="grid">
        <div v-if="pickingIcon" class="emojis" role="listbox" aria-label="图标">
          <button
            v-for="i in EMOJI_COUNT"
            :key="i"
            type="button"
            class="em"
            :class="{ on: form.iconFile === emojiIconFile(i) }"
            :aria-selected="form.iconFile === emojiIconFile(i)"
            @click="pickEmoji(i)"
          >
            <img :src="`/emoji/${i}.png`" alt="" loading="lazy" />
          </button>
        </div>
      </Transition>

      <!-- colour -->
      <div class="fr top">
        <label class="fl">颜色</label>
        <div class="fc">
          <div v-if="paletteSwatches.length" class="swatches">
            <span class="pl">当前配色</span>
            <button
              v-for="s in paletteSwatches"
              :key="s.n"
              type="button"
              class="sw"
              :class="{ on: form.color.toLowerCase() === s.c }"
              :style="{ background: s.c }"
              :title="s.n"
              @click="form.color = s.c"
            />
          </div>
          <div class="swatches more">
            <span class="pl">更多</span>
            <button
              v-for="s in SWATCHES"
              :key="s.c"
              type="button"
              class="sw"
              :class="{ on: form.color.toLowerCase() === s.c }"
              :style="{ background: s.c }"
              :title="s.n"
              @click="form.color = s.c"
            />
            <label class="sw custom" :class="{ on: !isPreset }" :style="!isPreset ? { background: shown } : undefined" title="自定义颜色">
              <Icon v-if="isPreset" name="plus" :size="10" :stroke="2.5" />
              <input v-model="form.color" type="color" />
            </label>
          </div>
        </div>
      </div>

      <!-- directory match (apps only) -->
      <template v-if="kind === 'app'">
        <div class="fr">
          <label class="fl">目录匹配</label>
          <div class="fc row">
            <span class="hint">新应用位于以下目录时自动归入此分类</span>
            <Switch v-model="form.isDirectoryMatch" size="sm" class="ml-auto" />
          </div>
        </div>
        <div v-if="form.isDirectoryMatch" class="dirs">
          <div v-for="(d, i) in form.directories" :key="d" class="dir">
            <Icon name="folder" :size="12" class="dic" />
            <span class="mono truncate" :title="d">{{ d }}</span>
            <IconButton icon="x" size="sm" title="移除" danger @click="form.directories.splice(i, 1)" />
          </div>
          <div v-if="!form.directories.length" class="dempty">还没有目录</div>
          <Button size="sm" icon="folderopen" class="add-dir" @click="addDir">添加目录</Button>
        </div>
      </template>
    </div>

    <template #footer>
      <Button v-if="editing" variant="ghost" icon="trash" class="del" :disabled="saving" @click="remove">删除</Button>
      <Button :disabled="saving" @click="open = false">取消</Button>
      <Button variant="primary" :loading="saving" @click="save">{{ editing ? "保存" : "创建" }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.fr {
  display: flex;
  align-items: center;
  min-height: 36px;
  gap: 10px;
}
.fl {
  width: 56px;
  flex: none;
  font-size: 12px;
  font-weight: 500;
  color: var(--foreground);
}
.fc {
  flex: 1;
  min-width: 0;
}
.grow {
  flex: 1;
  min-width: 0;
}
.cnt {
  font-size: var(--fs-xs);
  color: var(--subtle-foreground);
  margin-left: 6px;
}
.emo-btn {
  position: relative;
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: 6px;
  display: grid;
  place-items: center;
  border: 1px solid var(--input);
  background: var(--card);
  transition: border-color var(--dur-1), background var(--dur-1);
}
.emo-btn:hover {
  background: var(--muted);
}
.emo-btn.on {
  border-color: var(--foreground);
}
/* the chosen colour: a small square in the corner */
.csq {
  position: absolute;
  right: -3px;
  bottom: -3px;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  background: var(--c);
  box-shadow: 0 0 0 2px var(--card);
}
.emo-btn img {
  width: 16px;
  height: 16px;
}
.emojis {
  display: grid;
  grid-template-columns: repeat(11, 28px);
  justify-content: space-between;
  gap: 2px;
  padding: 6px;
  margin-left: 66px;
  border-radius: 8px;
  border: 1px solid var(--border);
  background: var(--muted);
  overflow: hidden;
}
.em {
  width: 28px;
  height: 28px;
  border-radius: var(--radius-sm);
  display: grid;
  place-items: center;
  transition: background var(--dur-1);
}
.em:hover {
  background: var(--hover-strong);
}
.em.on {
  background: var(--card);
  outline: 1px solid var(--foreground);
  outline-offset: -1px;
}
.em img {
  width: 18px;
  height: 18px;
}
.grid-enter-active,
.grid-leave-active {
  transition: opacity var(--dur-3) var(--ease-out);
}
.grid-enter-from,
.grid-leave-to {
  opacity: 0;
}
@media (max-width: 460px) {
  .emojis {
    margin-left: 0;
  }
}
.fr.top {
  align-items: flex-start;
  padding-top: 6px;
}
.fr.top .fl {
  line-height: 18px;
}
.swatches {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}
.swatches.more {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
}
.pl {
  width: 48px;
  flex: none;
  font-size: 12px;
  color: var(--muted-foreground);
}
.sw {
  position: relative;
  width: 18px;
  height: 18px;
  border-radius: 4px;
  flex: none;
  cursor: pointer;
  outline: 1.5px solid transparent;
  outline-offset: 2px;
  transition: outline-color var(--dur-1), opacity var(--dur-1);
}
.sw:hover {
  opacity: 0.85;
}
.sw.on {
  outline-color: var(--foreground);
}
/* custom colour: neutral dashed swatch */
.sw.custom {
  display: grid;
  place-items: center;
  overflow: hidden;
  color: var(--muted-foreground);
  background: var(--muted);
  border: 1px dashed var(--input-strong, var(--border));
}
.sw.custom.on {
  border-style: solid;
  border-color: transparent;
}
.sw.custom input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  cursor: pointer;
}
.hint {
  font-size: 12px;
  color: var(--muted-foreground);
}
.dirs {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-left: 66px;
  align-items: stretch;
}
.dir {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 2px 0 8px;
  border-radius: 6px;
  border: 1px solid var(--border);
  font-size: var(--fs-xs);
  min-width: 0;
}
.dir .truncate {
  flex: 1;
}
.dic {
  color: var(--muted-foreground);
  flex: none;
}
.dempty {
  font-size: var(--fs-xs);
  color: var(--subtle-foreground);
  padding: 2px 0;
}
.add-dir {
  align-self: flex-start;
  margin-top: 2px;
}
.del {
  margin-right: auto;
  color: var(--destructive);
}
.del:hover {
  background: var(--destructive-soft);
  color: var(--destructive);
}
</style>
