// 设置 › 外观 › 圆角. Every corner in the app is its design radius × one scale: `--corner` on <html>, 1 at the default
// size. Style sheets need nothing for it: vite.config.ts multiplies each px radius they contain. Corners made in code go
// through cornerCss() (inline styles), cornerPx() (the same as a number) or corner() (canvas and SVG, which only draw arcs).
// Circles and pills keep their shape: they are written as 50% / var(--radius-full).
import { ref } from "vue";

/** General.CornerSize = radius of a card in px. */
export const CORNER = { min: 0, max: 16, default: 8 };
/** Radii up to 3px sit on things of about 8px (legend squares, thin bars): much more and a square is a circle. */
const SMALL = 3;
const SMALL_MAX = 1.5; // same number as --corner-s in style.css
/** Chromium's squircle (superellipse exponent 4; round is 2) looks squarer at the same radius. Radius factor that
 *  matches a round corner's size: curve overlap 1.745, corner area 1.718, diagonal cut 1.841. Linear, so 0 stays 0. */
const SQUIRCLE_SCALE = 1.75;

const arc = ref(1);
const scale = ref(1);

const scaled = (px: number, by: number) => px * (px <= SMALL ? Math.min(by, SMALL_MAX) : by);
/** A radius of `px` in the design, at the size the user picked. Reactive. */
export const corner = (px: number): number => scaled(px, arc.value);
/** The same for an element of the page, which has the shape the user picked. */
export const cornerPx = (px: number): number => scaled(px, scale.value);
/** The same as CSS; `small` for icons, which would lose their own corners. */
export const cornerCss = (px: number, small = px <= SMALL): string => `calc(${px}px * var(${small ? "--corner-s" : "--corner"}))`;

/** Older WebView2 runtimes only draw round corners. */
export const canSquircle = typeof CSS !== "undefined" && CSS.supports("corner-shape", "squircle");

export function applyCorners(g?: { CornerSize: number; IsSquircle: boolean }) {
  const size = Math.min(CORNER.max, Math.max(CORNER.min, g?.CornerSize ?? CORNER.default));
  const squircle = canSquircle && !!g?.IsSquircle;
  arc.value = size / CORNER.default;
  scale.value = arc.value * (squircle ? SQUIRCLE_SCALE : 1);
  const root = document.documentElement;
  root.classList.toggle("squircle", squircle);
  if (scale.value === 1) root.style.removeProperty("--corner");
  else root.style.setProperty("--corner", String(scale.value));
  // Small fixed-height controls cap at h/2 early in squircle (see --corner-sm in style.css). Keep the plain squircle
  // scale up to size 8, then ease to scale 2 (round's factor at max) and shape from squircle to round over 8..max.
  if (!squircle) {
    root.style.removeProperty("--corner-sm");
    root.style.removeProperty("--corner-sm-shape");
    return;
  }
  if (size <= CORNER.default) {
    root.style.setProperty("--corner-sm", String(scale.value));
    root.style.setProperty("--corner-sm-shape", "squircle");
  } else {
    const t = (size - CORNER.default) / (CORNER.max - CORNER.default);
    root.style.setProperty("--corner-sm", String(SQUIRCLE_SCALE + (CORNER.max / CORNER.default - SQUIRCLE_SCALE) * t));
    root.style.setProperty("--corner-sm-shape", t >= 1 ? "round" : `superellipse(${2 - t})`);
  }
}
