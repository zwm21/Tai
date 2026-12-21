<script setup lang="ts">
// Settings row icon (12-dense-varied §2/§3): 22px rounded square. Inside a section with an accent (SettingSection
// `accent`, a palette var) it is a soft tint of that colour with a deepened glyph, so every card carries colour and a
// palette roll re-themes it live; otherwise the neutral zinc outline square. Destructive rows keep the destructive tint.
import { computed, inject } from "vue";
import Icon from "../Icon.vue";
import { TILE_TONES, accentTile, type TileTone } from "./tones";
import { ACCENT_KEY } from "./context";

const props = withDefaults(defineProps<{ icon: string; tone?: TileTone; size?: number; accent?: string }>(), {
  tone: "neutral",
  size: 22,
});
const sectionAccent = inject(ACCENT_KEY, undefined);
const t = computed(() => {
  if (props.tone === "danger") return TILE_TONES.danger;
  const a = props.accent ?? sectionAccent?.();
  return a ? accentTile(a) : TILE_TONES.neutral;
});
</script>

<template>
  <span
    class="it"
    :style="{ width: size + 'px', height: size + 'px', background: t.bg, color: t.fg, borderColor: t.bd }"
    aria-hidden="true"
  >
    <Icon :name="icon" :size="Math.min(13, Math.round(size * 0.6))" :stroke="1.9" />
  </span>
</template>

<style scoped>
.it {
  flex: none;
  display: inline-grid;
  place-items: center;
  border: 1px solid;
  border-radius: 6px;
  transition: color 200ms, background-color 200ms;
}
</style>
