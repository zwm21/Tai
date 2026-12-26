// An emoji of Windows as the icon of a category (discussion 374): typed into a box (Win + . opens the list of Windows),
// drawn with the emoji font of this PC and from then on a picture like one of the user's own.
import { onBeforeUnmount, ref, watch } from "vue";
import { fail } from "./store";

const SIZE = 128;
const FONT = '"Segoe UI Emoji"';

/** The first emoji of a text with all that belongs to it (skin colour, families, key caps), or "". */
export function firstEmoji(text: string): string {
  for (const { segment } of new Intl.Segmenter().segment(text)) if (/\p{Extended_Pictographic}|\p{Regional_Indicator}|\u20e3/u.test(segment)) return segment;
  return "";
}

/** Rejects when nothing was drawn. */
export async function emojiPng(emoji: string): Promise<Blob> {
  // some signs are plain text without this
  const e = [...emoji].length === 1 ? emoji + "\ufe0f" : emoji;
  const c = document.createElement("canvas");
  c.width = c.height = SIZE;
  const g = c.getContext("2d", { willReadFrequently: true })!;
  // for the few without colours: readable on light and dark
  g.fillStyle = "#71717a";
  const measure = (px: number) => {
    g.font = `${px}px ${FONT}`;
    const m = g.measureText(e);
    return { left: m.actualBoundingBoxLeft, up: m.actualBoundingBoxAscent, w: m.actualBoundingBoxLeft + m.actualBoundingBoxRight, h: m.actualBoundingBoxAscent + m.actualBoundingBoxDescent };
  };
  const first = measure(100);
  const m = measure(Math.floor((100 * (SIZE - 4)) / Math.max(first.w, first.h, 1)));
  g.fillText(e, (SIZE - m.w) / 2 + m.left, (SIZE - m.h) / 2 + m.up);
  if (!g.getImageData(0, 0, SIZE, SIZE).data.some((v, i) => i % 4 === 3 && v > 0)) throw new Error("no emoji");
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error("no picture"))), "image/png"));
}

/** The text of a box that takes an emoji and empties itself. `bad`: there is something else in it. */
export function useEmojiBox(take: (png: Blob) => unknown) {
  const text = ref("");
  const bad = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  async function look() {
    const e = firstEmoji(text.value);
    const png = e ? await emojiPng(e).catch(() => null) : null;
    if (!png) return void (timer = setTimeout(() => (bad.value = true), 600));
    text.value = "";
    try {
      await take(png);
    } catch (err) {
      fail(err);
    }
  }
  watch(text, (s) => {
    clearTimeout(timer);
    bad.value = false;
    // Not at once: one with a skin colour can come in two pieces.
    if (s.trim()) timer = setTimeout(look, 150);
  });
  onBeforeUnmount(() => clearTimeout(timer));
  return { text, bad };
}
