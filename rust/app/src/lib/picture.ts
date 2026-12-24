// A picture file of the user as the icon of a category: a square PNG, small enough for every place it is shown in.
const SIZE = 128;

/** Rejects for a file that is no picture. */
export async function squarePng(file: Blob): Promise<Blob> {
  const img = new Image();
  img.src = await new Promise<string>((ok, no) => {
    const r = new FileReader();
    r.onload = () => ok(r.result as string);
    r.onerror = () => no(r.error);
    r.readAsDataURL(file);
  });
  await img.decode();
  // an SVG may come without a size
  const [w, h] = [img.naturalWidth || SIZE, img.naturalHeight || SIZE];
  const k = Math.min(SIZE / w, SIZE / h);
  const c = document.createElement("canvas");
  c.width = c.height = SIZE;
  const g = c.getContext("2d")!;
  g.imageSmoothingQuality = "high";
  g.drawImage(img, (SIZE - w * k) / 2, (SIZE - h * k) / 2, w * k, h * k);
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error("no picture"))), "image/png"));
}
