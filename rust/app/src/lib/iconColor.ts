// Per-item colour from the item's icon (design/13 §3, shared contract (c)).
//
//   iconColor(file)            → Promise<hex | null>  dominant saturated colour of the icon (null = achromatic / unreadable)
//   useIconColor(file, fb)     → Ref<string>          reactive; the fallback until the icon colour is known
//   itemColor(file, cat, rank) → string               sync best-known: icon colour → black/white icon → var(--chart-ink)
//                                                     → category colour (unless 未分类) → var(--chart-n) by rank.
//                                                     Reactive: re-renders once resolved.
// A black / white / grey icon (T3 Code, GitHub, X, Apple, OpenAI…) has no colour of its own: it is drawn in the neutral
// ink (--chart-ink: zinc-700 light / zinc-300 dark), never in a borrowed palette slot — a mono icon next to a logo-red
// bar reads as "wrong colour" (owner, 2026-12-16: "t3app取色为什么是这个颜色？").
//
// Extraction: the icon (lib/api iconUrl → http://taiicon.localhost/…, loaded with crossOrigin="anonymous") is drawn on a
// 32×32 canvas; transparent, near-white, near-black and grey pixels are ignored; the remaining pixels vote by hue
// (24 bins, weight = chroma × alpha) and the winning bin's chroma-weighted OKLab mean is the colour. Too few coloured
// pixels → null (a black/white icon has no colour of its own; the caller falls back).
// Readability: L is clamped into 0.58–0.74 and C into 0.09–0.19 (gamut-mapped by chroma reduction), a band that reads
// as a bar / tile / dot on white cards AND on the zinc-950 dark cards, so one colour serves both themes.
// Cache: localStorage 'tai.iconColor.v1' = { [iconFile]: "#rrggbb" | "" } ("" = decoded, no colour). Load failures
// (e.g. the icon protocol without a CORS header) are NOT persisted, only remembered for this session.
import { computed, reactive, ref, unref, type MaybeRef, type Ref } from "vue";
import { iconUrl } from "./api";
import { normalizeColor } from "./charts";

const STORE_KEY = "tai.iconColor.v1";
const SIZE = 32;
const L_BAND: [number, number] = [0.58, 0.74];
const C_BAND: [number, number] = [0.09, 0.19];

/** Resolved colours (reactive, so itemColor / useIconColor readers re-render). "" = no colour of its own. */
const known = reactive(new Map<string, string>());
const inflight = new Map<string, Promise<string | null>>();
const failed = new Set<string>();
/** Bumped when an icon fails to load (itemColor readers then switch to the letter colour). */
const failedTick = ref(0);

// ------------------------------------------------------------------ persistence
let loaded = false;
function loadCache() {
  if (loaded) return;
  loaded = true;
  try {
    const raw = JSON.parse(localStorage.getItem(STORE_KEY) ?? "null");
    if (raw && typeof raw === "object")
      for (const [k, v] of Object.entries(raw)) if (typeof v === "string" && (v === "" || /^#[0-9a-f]{6}$/i.test(v))) known.set(k, v);
  } catch {
    /* corrupt / unavailable: start empty */
  }
}
// eager: never fill the reactive map for the first time from inside a computed / render
loadCache();
let saveTimer: ReturnType<typeof setTimeout> | undefined;
function saveCache() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    try {
      localStorage.setItem(STORE_KEY, JSON.stringify(Object.fromEntries(known)));
    } catch {
      /* quota / private mode */
    }
  }, 300);
}

// ------------------------------------------------------------------ colour maths (OKLab)
const toLin = (c: number) => {
  const x = c / 255;
  return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
};
const fromLin = (x: number) => {
  const v = x <= 0.0031308 ? 12.92 * x : 1.055 * Math.max(0, x) ** (1 / 2.4) - 0.055;
  return Math.round(Math.max(0, Math.min(1, v)) * 255);
};
function rgbToLab(r: number, g: number, b: number): [number, number, number] {
  const R = toLin(r), G = toLin(g), B = toLin(b);
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
function labToLinear(L: number, a: number, b: number): [number, number, number] {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}
const inGamut = ([r, g, b]: [number, number, number]) => r >= -1e-4 && r <= 1.0001 && g >= -1e-4 && g <= 1.0001 && b >= -1e-4 && b <= 1.0001;

/** OKLCH (h in radians) → hex, L/C clamped into the readable band, chroma reduced into sRGB. */
function bandHex(L: number, C: number, h: number): string {
  L = Math.min(L_BAND[1], Math.max(L_BAND[0], L));
  C = Math.min(C_BAND[1], Math.max(C_BAND[0], C));
  let lin = labToLinear(L, C * Math.cos(h), C * Math.sin(h));
  while (C > 0.02 && !inGamut(lin)) {
    C -= 0.005;
    lin = labToLinear(L, C * Math.cos(h), C * Math.sin(h));
  }
  return "#" + lin.map((x) => fromLin(x).toString(16).padStart(2, "0")).join("");
}

/** Dominant saturated colour of RGBA pixels, or null when the image has (almost) no colour of its own. */
export function dominantColor(px: Uint8ClampedArray): string | null {
  const BINS = 24;
  const w = new Float64Array(BINS);
  const sL = new Float64Array(BINS);
  const sA = new Float64Array(BINS);
  const sB = new Float64Array(BINS);
  let opaque = 0;
  let colored = 0;
  for (let i = 0; i < px.length; i += 4) {
    const alpha = px[i + 3] / 255;
    if (alpha < 0.5) continue;
    opaque++;
    const [L, a, b] = rgbToLab(px[i], px[i + 1], px[i + 2]);
    const C = Math.hypot(a, b);
    if (L > 0.95 || L < 0.2 || C < 0.045) continue; // near white / near black / grey
    colored++;
    const h = Math.atan2(b, a);
    const k = Math.floor(((h + Math.PI) / (2 * Math.PI)) * BINS) % BINS;
    const wt = C * alpha;
    w[k] += wt;
    sL[k] += L * wt;
    sA[k] += a * wt;
    sB[k] += b * wt;
  }
  if (!opaque || colored < Math.max(3, opaque * 0.04)) return null;
  // winning hue = best bin plus its two neighbours (a hue split across a bin edge still wins)
  let best = 0;
  let bestW = -1;
  for (let k = 0; k < BINS; k++) {
    const s = w[k] + 0.5 * (w[(k + 1) % BINS] + w[(k + BINS - 1) % BINS]);
    if (s > bestW) {
      bestW = s;
      best = k;
    }
  }
  let W = 0, L = 0, A = 0, B = 0;
  for (const k of [best - 1, best, best + 1]) {
    const j = (k + BINS) % BINS;
    W += w[j];
    L += sL[j];
    A += sA[j];
    B += sB[j];
  }
  if (W <= 0) return null;
  L /= W;
  A /= W;
  B /= W;
  return bandHex(L, Math.hypot(A, B), Math.atan2(B, A));
}

// ------------------------------------------------------------------ extraction
function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous"; // the taiicon protocol must answer with Access-Control-Allow-Origin
    img.decoding = "async";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("icon load failed"));
    img.src = src;
  });
}

async function extract(file: string): Promise<string | null> {
  const src = iconUrl(file);
  if (!src) return null;
  const img = await loadImage(src);
  if (!img.naturalWidth || !img.naturalHeight) throw new Error("empty icon"); // AppIcon shows the letter avatar
  const c = document.createElement("canvas");
  c.width = c.height = SIZE;
  const g = c.getContext("2d", { willReadFrequently: true });
  if (!g) return null;
  g.drawImage(img, 0, 0, SIZE, SIZE);
  return dominantColor(g.getImageData(0, 0, SIZE, SIZE).data); // throws SecurityError when tainted
}

/** Dominant saturated colour of an icon (readable in light and dark), or null. Cached by icon path. */
export function iconColor(iconFile: string | null | undefined): Promise<string | null> {
  if (!iconFile) return Promise.resolve(null);
  loadCache();
  const hit = known.get(iconFile);
  if (hit !== undefined) return Promise.resolve(hit || null);
  if (failed.has(iconFile)) return Promise.resolve(null);
  let p = inflight.get(iconFile);
  if (!p) {
    p = extract(iconFile).then(
      (hex) => {
        known.set(iconFile, hex ?? "");
        saveCache();
        return hex;
      },
      () => {
        failed.add(iconFile); // not persisted: a later build may serve the icon readable
        failedTick.value++;
        return null;
      },
    );
    p.finally(() => inflight.delete(iconFile));
    inflight.set(iconFile, p);
  }
  return p;
}

/** Synchronous lookup (reactive): the icon colour when already known, else undefined; starts resolving it. */
function peek(iconFile: string | null | undefined): string | undefined {
  if (!iconFile) return undefined;
  loadCache();
  const hit = known.get(iconFile);
  if (hit === undefined && !failed.has(iconFile) && !inflight.has(iconFile)) void iconColor(iconFile);
  return hit || undefined;
}

/** Neutral ink for black / white / grey icons (no colour of their own). */
export const MONO = "var(--chart-ink)";
/** True once the icon is known to be achromatic (decoded, no saturated colour). */
export function isMono(iconFile: string | null | undefined): boolean {
  return !!iconFile && known.get(iconFile) === "";
}

/** Reactive icon colour: `fallback` until the icon colour is known; the neutral ink when the icon is black/white. */
export function useIconColor(fileRef: MaybeRef<string | null | undefined>, fallback: MaybeRef<string>): Readonly<Ref<string>> {
  return computed(() => {
    const f = unref(fileRef);
    return peek(f) ?? (isMono(f) ? MONO : unref(fallback));
  });
}

const UNCATEGORIZED = new Set(["#a1a1aa", "#71717a", "var(--chart-uncategorized)"]);
/** True when `c` is a real category colour (not empty / the 未分类 grey). */
function isCategoryColor(c: string | null | undefined): c is string {
  if (!c) return false;
  return !UNCATEGORIZED.has(c.trim().toLowerCase());
}

/** Hue (0–359) of the letter avatar AppIcon draws for `name` when an item has no (readable) icon. */
export function letterHue(name: string): number {
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}
/** The letter avatar's colour: bars / cells of an icon-less item match the avatar next to them. */
export const letterColor = (name: string) => `oklch(0.6 0.14 ${letterHue(name)})`;
/** True when the item shows a letter avatar: no icon file, or the icon failed to load. */
export function isLetterIcon(iconFile: string | null | undefined): boolean {
  return !iconFile || failed.has(iconFile);
}

/** Best-known colour for an app / site, synchronously (reactive): cached icon colour → black/white icon ink → the
 *  letter avatar's colour when there is no readable icon and `name` (the name given to AppIcon) is passed → category
 *  colour (unless 未分类; contrast-normalised) → `var(--chart-n)` by rank. Starts resolving the icon colour. */
export function itemColor(iconFile: string | null | undefined, categoryColor: string | null | undefined, rankIndex: number, name?: string): string {
  const ic = peek(iconFile);
  if (ic) return ic;
  if (isMono(iconFile)) return MONO;
  if (name) {
    void failedTick.value; // re-render when an icon turns out broken
    if (isLetterIcon(iconFile)) return letterColor(name);
  }
  if (isCategoryColor(categoryColor)) return normalizeColor(categoryColor);
  const n = Number.isFinite(rankIndex) ? Math.abs(Math.trunc(rankIndex)) : 0;
  return `var(--chart-${(n % 8) + 1})`;
}

/** Forget every cached icon colour (e.g. after the extraction rules change). */
export function clearIconColors() {
  known.clear();
  failed.clear();
  try {
    localStorage.removeItem(STORE_KEY);
  } catch {
    /* ignore */
  }
}
