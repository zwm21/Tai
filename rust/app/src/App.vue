<script setup lang="ts">
import TopBar from "./components/TopBar.vue";
import Overlay from "./components/Overlay.vue";
import LegacyImport from "./components/LegacyImport.vue";
import NewCategoryHost from "./components/NewCategoryHost.vue";
import { computed, ref } from "vue";
import { useRoute } from "vue-router";

// The page scroller is .content (not the window), so vue-router's scrollBehavior cannot reset it.
// Reset it once the old page has left, before the new one mounts (Settings then jumps to its #section).
const content = ref<HTMLElement | null>(null);
// One-screen pages (route meta.fit) get no reserved scrollbar gutter: otherwise their right margin is 8 px wider than
// the left one. They still scroll (scrollbar only when needed) if the window is shorter than their minimum height.
const route = useRoute();
const fit = computed(() => !!route.meta.fit);
function resetScroll() {
  if (content.value) content.value.scrollTop = 0;
}
</script>

<template>
  <div class="shell">
    <TopBar />
    <main ref="content" class="content" :class="{ fit }">
      <router-view v-slot="{ Component, route }">
        <Transition name="fade" mode="out-in" @after-leave="resetScroll">
          <!-- keyed by path: query-only changes (?p=&d=, ?k=) update the page in place instead of remounting it -->
          <component :is="Component" :key="route.path" />
        </Transition>
      </router-view>
    </main>
    <Overlay />
    <LegacyImport />
    <NewCategoryHost />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.content {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  scrollbar-gutter: stable;
}
.content.fit {
  scrollbar-gutter: auto;
}
</style>
