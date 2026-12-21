<script setup lang="ts">
// Tai brand mark, the "打点纸带" (ticker tape) logo from design/logo/mark.svg.
// Like a ticker timer in a physics lab: it punches one dot on the tape per tick, and the red head is the
// moment being recorded now. One master drawing is scaled to every size (app icon, favicon, UI); there are
// no simplified small-size variants. Gradient ids get a per-instance prefix, so several marks on one page
// don't share gradients.
import { computed } from "vue";
import raw from "../../design/logo/mark.svg?raw";
import rawPaused from "../../design/logo/mark-paused.svg?raw";

const props = withDefaults(defineProps<{ size?: number; paused?: boolean }>(), { size: 24, paused: false });

const uid = `lm-${Math.random().toString(36).slice(2, 7)}-`;

const html = computed(() =>
  (props.paused ? rawPaused : raw)
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<title>[\s\S]*?<\/title>/, "")
    .replace(/tt-/g, uid)
    .replace("<svg ", `<svg width="${props.size}" height="${props.size}" aria-hidden="true" `),
);
</script>

<template>
  <span class="logo-mark" :style="{ width: size + 'px', height: size + 'px' }" v-html="html" />
</template>

<style scoped>
.logo-mark {
  display: block;
  flex: none;
  line-height: 0;
}
.logo-mark :deep(svg) {
  display: block;
}
</style>
