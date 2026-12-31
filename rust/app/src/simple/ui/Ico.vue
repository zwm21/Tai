<script setup lang="ts">
import { computed } from "vue";
import { isMac } from "../../lib/api";
import { glyph, type IconName } from "../icons";

const props = withDefaults(defineProps<{ n: IconName; size?: number }>(), { size: 16 });
const g = computed(() => glyph(props.n));

/** macOS 无 Windows 的 Segoe MDL2 Assets 图标字体：为 1.x 风格提供 24x24 矢量回退路径。 */
const MAC_SVG: Partial<Record<IconName, string>> = {
  Accept: "M20 6 9 17l-5-5",
  Apps: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  ArrowDown8: "M12 5v14M19 12l-7 7-7-7",
  ArrowUp8: "M12 19V5M5 12l7-7 7 7",
  Back: "M19 12H5M12 19l-7-7 7-7",
  CalculatorAddition: "M12 5v14M5 12h14",
  Calendar: "M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM16 2v4M8 2v4M3 10h18",
  CalendarSolid: "M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM16 2v4M8 2v4M3 10h18",
  CaretDownSolid8: "m7 10 5 5 5-5z",
  CaretUpSolid8: "m7 14 5-5 5 5z",
  ChevronDown: "m6 9 6 6 6-6",
  ChevronDownMed: "m6 9 6 6 6-6",
  ChevronLeft: "m15 18-6-6 6-6",
  ChevronRight: "m9 18 6-6-6-6",
  ChevronRightMed: "m9 18 6-6-6-6",
  ChevronUp: "m18 15-6-6-6 6",
  ChromeClose: "M6 6l12 12M18 6 6 18",
  ChromeMaximize: "M5 5h14v14H5z",
  ChromeMinimize: "M5 12h14",
  ChromeRestore: "M8 8V5h11v11h-3M5 8h11v11H5z",
  DateTimeMirrored: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 6v6l4 2",
  Delete: "M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6M10 11v6M14 11v6",
  EndPoint: "m12 2 10 5-10 5L2 7zM2 17l10 5 10-5M2 12l10 5 10-5",
  EndPointSolid: "m12 2 10 5-10 5L2 7zM2 17l10 5 10-5M2 12l10 5 10-5",
  Error: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM15 9l-6 6M9 9l6 6",
  FourBars: "M4 20V10M10 20V4M16 20v-7M22 20H2",
  Home: "M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z",
  HomeSolid: "M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z",
  ImportantBadge12: "M12 9v4M12 17h.01M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z",
  IncidentTriangle: "M12 9v4M12 17h.01M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z",
  Info: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 16v-4M12 8h.01",
  More: "M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM19 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM5 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2z",
  OEM: "M4 5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1zM4 9h16",
  Photo: "M3 3h18v18H3zM9 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM21 15l-5-5L5 21",
  Remove: "M5 12h14",
  ReportDocument: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M16 13H8M16 17H8",
  ScreenTime: "M3 4h18v12H3zM8 20h8M12 16v4",
  SetlockScreen: "M3 12a9 9 0 0 1 15-6.7L21 8M21 3v5h-5M21 12a9 9 0 0 1-15 6.7L3 16M3 21v-5h5",
  Settings:
    "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
  Share: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12",
  StatusCircleBlock: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM4.9 4.9l14.2 14.2",
  StockUp: "M22 7 13.5 15.5 8.5 10.5 2 17M16 7h6v6",
  Stopwatch: "M10 2h4M12 14l3-3M12 22a8 8 0 1 0 0-16 8 8 0 0 0 0 16z",
  SubtractBold: "M5 12h14",
  WebSearch: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM2 12h20",
  Website: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM2 12h20M12 2a15 15 0 0 1 0 20M12 2a15 15 0 0 0 0 20",
  ZeroBars: "M4 20h16",
};
const macPath = computed(() => (isMac ? MAC_SVG[props.n] : undefined));
</script>

<template>
  <i class="o-ic" :style="{ fontSize: `${size}px` }" aria-hidden="true">
    <!-- drawn: the handle points to the left in 1.x, but to the right in the font of Windows 11 -->
    <svg v-if="n === 'Search'" width="1em" height="1em" viewBox="0 0 200 200"><path class="search" d="M71 129 18 181M182 81a62.5 62.5 0 1 1-125 0a62.5 62.5 0 1 1 125 0Z" /></svg>
    <svg v-else-if="macPath" width="1em" height="1em" viewBox="0 0 24 24"><path class="mac" :d="macPath" /></svg>
    <template v-else>{{ g }}</template>
  </i>
</template>

<style scoped>
path {
  fill: none;
  stroke: currentcolor;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.search {
  stroke-width: 12.5;
}
.mac {
  stroke-width: 1.85;
}
</style>
