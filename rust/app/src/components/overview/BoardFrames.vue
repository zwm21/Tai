<script setup lang="ts">
// Over the cards of the overview: the borders between them, to pull on, and while the panel is open a frame on each card
// (click = edit, drag = move) with 复制 and 删除.
import { computed } from "vue";
import { t } from "../../i18n";
import Icon from "../Icon.vue";
import type { Board } from "./board";

const props = defineProps<{ board: Board; name: (id: string) => string }>();
const b = props.board;
const SIDES = [["l", -1, 0], ["r", 1, 0], ["t", 0, -1], ["b", 0, 1], ["tl", -1, -1], ["tr", 1, -1], ["bl", -1, 1], ["br", 1, 1]] as const;
const open = computed(() => !!b.panel.value);
const picked = computed(() => (b.panel.value && b.panel.value !== "add" ? b.panel.value.id : null));
let down = { x: 0, y: 0 };
function press(e: PointerEvent, id: string) {
  down = { x: e.clientX, y: e.clientY };
  b.move(e, id);
}
function pick(e: MouseEvent, id: string) {
  if (Math.hypot(e.clientX - down.x, e.clientY - down.y) < 4) b.panel.value = b.recipeOf(id) ? { id } : "add";
}
</script>

<template>
  <template v-for="k in b.places.value" :key="k.id">
    <div
      v-if="open"
      class="fr"
      :class="{ on: picked === k.id, held: b.held.value === k.id }"
      :style="b.css(k)"
      :data-frame="k.id"
      tabindex="0"
      role="group"
      :aria-label="name(k.id)"
      @pointerdown="press($event, k.id)"
      @click="pick($event, k.id)"
      @keydown.self="b.key($event, k.id)"
    >
      <span class="ct" @pointerdown.stop @click.stop>
        <button v-if="b.recipeOf(k.id)" type="button" :title="t('common.copy')" @click="b.copy(k.id)"><Icon name="copy" :size="12" /></button>
        <button type="button" :title="t('common.delete')" @click="b.del(k.id)"><Icon name="close" :size="13" /></button>
      </span>
    </div>
    <div class="ed" :class="{ show: open && !b.ghost.value, held: !b.ghost.value && b.held.value === k.id }" :style="b.css(k)">
      <span v-for="[s, dx, dy] in SIDES" :key="s" :class="s" @pointerdown="b.pull($event, k.id, dx, dy)" />
    </div>
  </template>
  <div v-if="b.target.value" class="to" :style="b.css(b.target.value)" />
  <Teleport to="body">
    <div v-if="b.ghost.value" class="bd-ghost" :style="{ left: b.ghost.value.x + 'px', top: b.ghost.value.y + 'px' }">{{ b.ghost.value.name }}</div>
  </Teleport>
</template>

<style scoped>
.fr {
  position: absolute;
  z-index: 2;
  box-sizing: border-box;
  border: 1px solid transparent;
  border-radius: 8px;
  cursor: grab;
  touch-action: none;
  outline: none;
}
.fr:hover,
.fr:focus-visible {
  border-color: var(--input-strong);
}
.fr.on {
  border-color: var(--primary);
}
.fr.held {
  background: color-mix(in oklab, var(--background) 60%, transparent);
}
.ct {
  position: absolute;
  top: 8px;
  right: 8px;
  display: flex;
  gap: 4px;
  opacity: 0;
}
.fr:hover .ct,
.fr:focus-within .ct,
.fr.on .ct {
  opacity: 1;
}
.ct button {
  width: 22px;
  height: 22px;
  box-sizing: border-box;
  display: grid;
  place-items: center;
  border: 1px solid var(--input-strong);
  border-radius: 6px;
  background: var(--card);
  color: var(--muted-foreground);
}
.ct button:hover {
  color: var(--foreground);
  border-color: var(--foreground);
}
.ct button:focus-visible {
  outline: 2px solid var(--ring);
}

/* the borders: 8px between the cards and 2px of each card */
.ed {
  position: absolute;
  z-index: 3;
  pointer-events: none;
}
.ed span {
  position: absolute;
  pointer-events: auto;
  touch-action: none;
}
.l,
.r {
  top: 8px;
  bottom: 8px;
  width: 12px;
  cursor: col-resize;
}
.l { left: -10px; }
.r { right: -10px; }
.t,
.b {
  left: 8px;
  right: 8px;
  height: 12px;
  cursor: row-resize;
}
.t { top: -10px; }
.b { bottom: -10px; }
.tl,
.tr,
.bl,
.br {
  width: 18px;
  height: 18px;
}
.tl { left: -10px; top: -10px; cursor: nwse-resize; }
.br { right: -10px; bottom: -10px; cursor: nwse-resize; }
.tr { right: -10px; top: -10px; cursor: nesw-resize; }
.bl { left: -10px; bottom: -10px; cursor: nesw-resize; }
/* a short bar in the middle of a border */
.l::after,
.r::after,
.t::after,
.b::after {
  content: "";
  position: absolute;
  inset: 0;
  margin: auto;
  width: 3px;
  height: min(28px, 60%);
  border-radius: 2px;
  background: var(--input-strong);
  opacity: 0;
}
.t::after,
.b::after {
  width: min(28px, 60%);
  height: 3px;
}
.show .r::after,
.show .b::after {
  opacity: 1;
}
.ed span:hover::after,
.ed.held span::after {
  opacity: 1;
  background: var(--primary);
}
.to {
  position: absolute;
  z-index: 4;
  box-sizing: border-box;
  border: 1.5px solid var(--primary);
  border-radius: 8px;
  background: color-mix(in oklab, var(--primary) 14%, transparent);
  pointer-events: none;
  transition: left 0.1s, top 0.1s, width 0.1s, height 0.1s;
}
</style>

<style>
.bd-ghost {
  position: fixed;
  z-index: 200;
  max-width: 220px;
  padding: 6px 10px;
  transform: translate(10px, 10px);
  border: 1px solid var(--primary);
  border-radius: 8px;
  background: var(--card);
  color: var(--foreground);
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  box-shadow: 0 8px 24px rgb(0 0 0 / 0.16);
  pointer-events: none;
}
</style>
