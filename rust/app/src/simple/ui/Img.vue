<script setup lang="ts">
// The icon of an app, a website or a category. Without a file: the default icon of 1.x.
import { ref, watch } from "vue";
import { iconUrl } from "../../lib/api";

const props = withDefaults(defineProps<{ file?: string | null; size?: number; radius?: number; fit?: "fill" | "contain" }>(), { size: 16, radius: 5, fit: "fill" });
const NONE = "/default-icon.png";
const src = ref(NONE);
watch(
  () => props.file,
  (f) => (src.value = f?.startsWith("/") ? f : iconUrl(f) || NONE),
  { immediate: true },
);
const failed = () => {
  if (src.value !== NONE) src.value = NONE;
};
</script>

<template>
  <span class="o-img"><img :src="src" alt="" draggable="false" :style="{ width: `${size}px`, height: `${size}px`, borderRadius: `${radius}px`, objectFit: fit }" @error="failed" /></span>
</template>

<style scoped>
.o-img {
  display: inline-grid;
  place-items: center;
  flex: none;
  min-width: 18px;
  min-height: 18px;
}
img {
  display: block;
}
</style>
