<script setup lang="ts">
// What 让 AI 判断 does while it runs, and afterwards to read again: left what is asked at the moment, or what the model
// thinks; right what came out, the newest first. The state is in lib/lookUp.ts.
import { computed, nextTick, ref, watch } from "vue";
import { t } from "../i18n";
import { lookedUp, type Find, type Lane } from "../lib/lookUp";
import AppIcon from "./AppIcon.vue";
import VirtualList from "./categories/VirtualList.vue";
import Icon from "./Icon.vue";
import ItemHint from "./ItemHint.vue";

/** `deciding`: the categories are asked for at the moment. */
defineProps<{ running: boolean; deciding: boolean }>();
const { lanes, finds, cost, thoughts, written, thinks, closed } = lookedUp;

const ROW = 44;
const list = computed(() => [...finds.value].reverse());
const none = computed(() => finds.value.filter((f) => !f.what).length);
const keyOf = (f: Find) => `${f.item.kind}${f.item.id}`;

const ICONS = { ask: "clock", open: "globe", write: "edit", wait: "clock" } as const;
/** An address without what nobody reads. */
const short = (url: string) => {
  try {
    const u = new URL(url);
    return decodeURI(u.host.replace(/^www\./, "") + (u.pathname === "/" ? "" : u.pathname));
  } catch {
    return url;
  }
};
const does = (l: Lane) => t(`sort.ai.does.${l.does}`, { x: short(l.url) });
/** Paragraphs; a heading stands in **. */
const said = computed(() =>
  thoughts.value
    .split(/\n{2,}/)
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => ({ isHead: /^\*\*[^*]+\*\*$/.test(p), text: p.replace(/\*\*/g, "") })),
);

// Who has scrolled reads: what they see stays where it is.
const feed = ref<{ $el?: unknown } | null>(null);
watch(list, async (now, old) => {
  const el = feed.value?.$el as HTMLElement | undefined;
  if (!el || el.scrollTop < ROW) return;
  const at = Math.floor(el.scrollTop / ROW);
  const places = new Map(now.map((f, i) => [f, i]));
  // One that is told again has gone to the top.
  const n = old.findIndex((f, i) => i >= at && places.has(f));
  if (n < 0) return;
  const top = el.scrollTop + (places.get(old[n])! - n) * ROW;
  await nextTick();
  el.scrollTop = top;
});
const mind = ref<HTMLElement>();
watch(
  thoughts,
  async () => {
    const el = mind.value;
    if (!el || el.scrollHeight - el.scrollTop - el.clientHeight > 40) return;
    await nextTick();
    el.scrollTop = el.scrollHeight;
  },
  { flush: "pre" },
);
</script>

<template>
  <div class="work">
    <section class="side">
      <h4>
        {{ t(thinks ? "sort.ai.does.thoughts" : "sort.ai.does.now") }}
        <span v-if="cost" class="n">{{ cost }}</span>
      </h4>
      <div v-if="thinks" ref="mind" class="mind" tabindex="0">
        <template v-for="(p, i) in said" :key="i">
          <b v-if="p.isHead">{{ p.text }}</b>
          <p v-else>{{ p.text }}</p>
        </template>
        <p v-if="!said.length" class="mute">{{ closed ? t("sort.ai.does.closed") : running ? t("sort.ai.does.thinking") : t("sort.ai.does.noThoughts") }}</p>
      </div>
      <p v-else-if="!lanes.some(Boolean)" class="mute rest">{{ t(!running ? "sort.ai.does.over" : deciding ? "sort.ai.at.decide" : "sort.ai.does.start") }}</p>
      <div v-else class="lanes">
        <div v-for="(l, i) in lanes" :key="i" class="lane">
          <template v-if="l">
            <span class="do" :title="l.url">
              <Icon :name="ICONS[l.does]" :size="13" />
              <span class="truncate">{{ does(l) }}</span>
            </span>
            <span class="of">
              <AppIcon v-for="x in l.items" :key="`${x.kind}${x.id}`" :file="x.iconFile" :name="x.name" :size="16" :radius="x.kind === 'site' ? 8 : 4" outline :title="x.name" />
            </span>
          </template>
        </div>
      </div>
    </section>
    <section class="out">
      <template v-if="written.length">
        <h4>{{ t("sort.ai.does.ideas") }}</h4>
        <ul class="ideas">
          <li v-for="(w, i) in written" :key="i">
            <span class="em">{{ w.emoji }}</span>
            <b>{{ w.name || "…" }}</b>
            <span class="why" :title="w.why">{{ w.why }}</span>
          </li>
        </ul>
      </template>
      <h4>
        {{ t("sort.ai.does.found") }}
        <span v-if="finds.length" class="n">{{ t("sort.ai.does.count", { a: finds.length - none, b: none }) }}</span>
      </h4>
      <VirtualList ref="feed" class="feed" :items="list" :row-height="ROW" :item-key="keyOf">
        <template #default="{ item: f }">
          <div class="find" :class="{ none: !f.what }">
            <ItemHint :item="f.item" :more="[f.what]">
              <AppIcon :file="f.item.iconFile" :name="f.item.name" :size="20" :radius="f.item.kind === 'site' ? 10 : 4" outline />
              <span class="tx">
                <span class="nm truncate">{{ f.item.name }}</span>
                <span class="wt truncate">{{ f.what || t("sort.ai.does.nothing") }}</span>
              </span>
            </ItemHint>
          </div>
        </template>
      </VirtualList>
    </section>
  </div>
</template>

<style scoped>
.work {
  display: grid;
  grid-template-columns: 300px minmax(0, 1fr);
  height: 100%;
}
.side,
.out {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.side {
  border-right: 1px solid var(--border);
}
h4 {
  flex: none;
  display: flex;
  align-items: center;
  height: 36px;
  margin: 0;
  padding: 0 12px;
  font-size: var(--fs-base);
  font-weight: 500;
}
.n {
  margin-left: auto;
  font-size: 11px;
  font-weight: 400;
  color: var(--muted-foreground);
  font-variant-numeric: tabular-nums;
}
.lanes {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 12px;
}
.lane {
  box-sizing: border-box;
  height: 50px;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 5px;
  border-top: 1px solid var(--border-soft);
}
.do {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  line-height: 16px;
}
.do > :first-child {
  flex: none;
  color: var(--muted-foreground);
}
.of {
  display: flex;
  gap: 5px;
  height: 16px;
  padding-left: 19px;
}
.mind {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 0 12px 12px;
  line-height: 1.6;
  user-select: text;
}
.mind b {
  display: block;
  margin-top: 8px;
  font-weight: 600;
}
.mind > b:first-child {
  margin-top: 0;
}
.mind p {
  margin: 0 0 6px;
  overflow-wrap: anywhere;
  white-space: pre-line;
}
.mute {
  color: var(--muted-foreground);
}
.rest {
  margin: 0;
  padding: 0 12px;
}
.ideas {
  flex: 0 1 auto;
  max-height: 50%;
  overflow-y: auto;
  margin: 0;
  padding: 0 12px 8px;
  list-style: none;
  border-bottom: 1px solid var(--border-soft);
}
.ideas li {
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  column-gap: 8px;
  padding: 3px 0;
  user-select: text;
}
.ideas b {
  font-weight: 500;
}
.why {
  grid-column: 2;
  font-size: 11px;
  color: var(--muted-foreground);
}
.feed {
  flex: 1;
  min-height: 0;
}
.find {
  height: 44px;
  display: flex;
  align-items: center;
  padding: 0 12px;
  border-top: 1px solid var(--border-soft);
}
.tx {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.nm {
  font-weight: 500;
}
.wt {
  font-size: 11px;
  color: var(--muted-foreground);
}
.find.none .nm {
  font-weight: 400;
  color: var(--muted-foreground);
}
</style>
