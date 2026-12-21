<script setup lang="ts">
// Card shell of the 4 Apps-page charts (design 14 §1.4): header 44 px (13/600 title + one 11 px muted legend line +
// optional right control), a body that sizes the chart (ResizeObserver, exposed as `w`/`h` slot props), footer 24 px
// with one plain sentence. No own scroll. Inside a <TabbedCard> the title becomes the tab strip (§1.3).
import { computed, inject, onBeforeUnmount, ref } from "vue";
import { hideTip } from "../../lib/charts";
import { useSize } from "../overview/useSize";
import { TABBED_KEY } from "./tabbed";

const props = defineProps<{
  title: string;
  /** One muted legend line under the title (ellipsis). */
  desc?: string;
  /** Footer sentence (ellipsis; full text in the native tooltip). */
  foot?: string;
  /** Dim the body while a reload is in flight (the previous drawing stays). */
  busy?: boolean;
}>();

const tabs = inject(TABBED_KEY, null);
const body = ref<HTMLElement>();
const { w, h } = useSize(body);
const ready = computed(() => w.value > 0 && h.value > 0);
// the chart tooltip is one global element: a card that goes away (route change, tab switch) must not leave it showing
onBeforeUnmount(hideTip);
/** body size, for cards whose header depends on the drawing room (e.g. the swarm's auto-fold) */
defineExpose({ w, h });
</script>

<template>
  <section class="cs" :class="{ tabbed: !!tabs }">
    <header class="cs-h">
      <div class="cs-t">
        <h3 v-if="!tabs">{{ props.title }}</h3>
        <div v-else class="cs-tabs" role="tablist">
          <button
            v-for="(l, i) in tabs.labels.value"
            :key="i"
            type="button"
            role="tab"
            :aria-selected="tabs.active.value === i"
            :class="{ on: tabs.active.value === i }"
            @click="tabs.set(i)"
          >
            {{ l }}
          </button>
        </div>
        <p v-if="desc" class="cs-d" :title="desc">{{ desc }}</p>
      </div>
      <div v-if="$slots.right" class="cs-r"><slot name="right" /></div>
    </header>
    <div ref="body" class="cs-b" :class="{ busy }">
      <slot v-if="ready" :w="w" :h="h" />
    </div>
    <footer class="cs-f" :title="foot">{{ foot }}</footer>
  </section>
</template>

<style scoped>
.cs {
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: relative;
  background: var(--card);
  color: var(--card-foreground);
  border: 1px solid var(--card-border);
  border-radius: 8px;
  box-shadow: var(--shadow-card);
}
.cs-h {
  flex: none;
  height: 44px;
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px 0;
  box-sizing: border-box;
  min-width: 0;
}
.cs-t {
  flex: 1;
  min-width: 0;
}
h3 {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 17px;
  white-space: nowrap;
}
.cs-d {
  margin: 1px 0 0;
  font-size: 11px;
  line-height: 14px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cs-tabs {
  display: flex;
  gap: 14px;
  height: 17px;
}
.cs-tabs button {
  position: relative;
  font-size: 13px;
  line-height: 17px;
  font-weight: 500;
  color: var(--muted-foreground);
  white-space: nowrap;
  transition: color var(--dur-1);
}
.cs-tabs button:hover {
  color: var(--foreground);
}
.cs-tabs button.on {
  color: var(--foreground);
  font-weight: 600;
}
.cs-tabs button.on::after {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  bottom: -2px;
  height: 2px;
  border-radius: 1px;
  background: var(--foreground);
}
.cs-r {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}
.cs-b {
  flex: 1;
  min-height: 0;
  min-width: 0;
  margin: 0 12px;
  position: relative;
  transition: opacity 160ms;
}
.cs-b.busy {
  opacity: 0.6;
}
.cs-f {
  flex: none;
  height: 24px;
  line-height: 24px;
  padding: 0 12px 2px;
  font-size: 11.5px;
  color: var(--muted-foreground);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
