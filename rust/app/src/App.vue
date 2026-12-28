<script setup lang="ts">
import TopBar from "./components/TopBar.vue";
import ModeDialog from "./components/ModeDialog.vue";
import Overlay from "./components/Overlay.vue";
import LegacyImport from "./components/LegacyImport.vue";
import NewCategoryHost from "./components/NewCategoryHost.vue";
import MergeDialog from "./components/MergeDialog.vue";
import ReminderDialog from "./components/ReminderDialog.vue";
import SortDialog from "./components/SortDialog.vue";
import ResortDialog from "./components/ResortDialog.vue";
import SystemCatsDialog from "./components/SystemCatsDialog.vue";
import AiKeyDialog from "./components/AiKeyDialog.vue";
import UpdateDialog from "./components/UpdateDialog.vue";
import { isTauri } from "./lib/api";
import { mergeReq } from "./lib/mergeApps";
import { simple } from "./lib/mode";
import { watchOldStart } from "./lib/oldStart";
import { reminderReq } from "./lib/reminders";
import { aiKeyReq, resortOpen, sortReq, systemCatsOpen, watchOpen } from "./lib/sorting";
import { watchTitleNotice } from "./lib/titles";
import { updateReq, watchUpdates } from "./lib/update";
import { computed, defineAsyncComponent, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";

// 极简 is a window of its own, with its own navigation, menus and messages.
const Shell = defineAsyncComponent(() => import("./simple/Shell.vue"));
// The page scroller is .content (not the window), so vue-router's scrollBehavior cannot reset it.
// Reset it on a page change, before the new page mounts (Settings then jumps to its #section).
const content = ref<HTMLElement | null>(null);
// One-screen pages (route meta.fit) get no reserved scrollbar gutter: otherwise their right margin is 8 px wider than
// the left one. They still scroll (scrollbar only when needed) if the window is shorter than their minimum height.
const route = useRoute();
if (isTauri) {
  const router = useRouter();
  watchTitleNotice(router);
  void watchOpen(router);
  watchUpdates();
  watchOldStart();
}
const fit = computed(() => !!route.meta.fit);
watch(
  () => route.path,
  () => {
    if (content.value) content.value.scrollTop = 0;
  },
);
</script>

<template>
  <div class="shell">
    <Shell v-if="simple" />
    <template v-else>
      <TopBar />
      <div class="body">
        <main ref="content" class="content" :class="{ fit }">
          <router-view v-slot="{ Component, route }">
            <!-- keyed by path: query-only changes (?p=&d=, ?k=) update the page in place instead of remounting it.
                 No leave transition: it would leave the top bar without the page's title and period controls until it ends.
                 `one`: a page of 极简, on its way out after the mode was changed. -->
            <component :is="Component" v-if="!route.meta.one" :key="route.path" class="page-in" />
          </router-view>
        </main>
      </div>
      <Overlay />
    </template>
    <LegacyImport />
    <ModeDialog v-if="isTauri" />
    <NewCategoryHost />
    <ReminderDialog v-if="reminderReq" />
    <MergeDialog v-if="mergeReq" />
    <SortDialog v-if="sortReq" />
    <ResortDialog v-if="resortOpen" />
    <SystemCatsDialog v-if="systemCatsOpen" />
    <AiKeyDialog v-if="aiKeyReq" />
    <UpdateDialog v-if="updateReq" :key="updateReq.version" />
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.body {
  flex: 1;
  min-height: 0;
  display: flex;
}
.content {
  flex: 1;
  min-width: 0;
  overflow-y: auto;
  overflow-x: hidden;
  scrollbar-gutter: stable;
}
.content.fit {
  scrollbar-gutter: auto;
}
</style>
