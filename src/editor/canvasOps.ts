/**
 * Drawing that reads back what is already on the canvas: blur, pixelate, the magnifier and
 * flattened strokes. Working from the canvas means these cover every object under them, not
 * just the capture, and follow live while they are dragged. Everything goes through
 * `drawImage`, so nothing is copied off the GPU.
 */
import { shadowProps, type Pt } from "./geometry";
import { EMOJI_FONT, type ImageShape } from "./types";

type Ctx = CanvasRenderingContext2D;

function scratch(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingEnabled = true;
  return { canvas, ctx };
}

/** `source` resampled to `width` × `height`, by at most half or double at a time. */
function resample(source: HTMLCanvasElement, width: number, height: number) {
  let from = source;
  const goalW = Math.max(1, Math.round(width));
  const goalH = Math.max(1, Math.round(height));
  const next = (now: number, goal: number) =>
    goal < now
      ? Math.max(goal, Math.ceil(now / 2))
      : Math.min(goal, Math.max(1, now) * 2);
  while (from.width !== goalW || from.height !== goalH) {
    const to = scratch(next(from.width, goalW), next(from.height, goalH));
    to.ctx.drawImage(from, 0, 0, to.canvas.width, to.canvas.height);
    from = to.canvas;
  }
  return from;
}

/** The device pixels an object-space rectangle covers (its transform has no rotation). */
function deviceRect(ctx: Ctx, x: number, y: number, w: number, h: number) {
  const m = ctx.getTransform();
  const x0 = m.a * x + m.e;
  const x1 = m.a * (x + w) + m.e;
  const y0 = m.d * y + m.f;
  const y1 = m.d * (y + h) + m.f;
  return {
    left: Math.min(x0, x1),
    top: Math.min(y0, y1),
    right: Math.max(x0, x1),
    bottom: Math.max(y0, y1),
    scale: Math.abs(m.a) || 1,
  };
}

/**
 * Blurs or pixelates what `ctx` already shows inside `width` × `height` at the origin. The
 * result is opaque wherever the canvas was, right up to the edges, so none of the original
 * shows through. Strength is in image pixels: the export matches the screen at any zoom.
 */
export function obscure(
  ctx: Ctx,
  width: number,
  height: number,
  mode: "blur" | "pixelate",
  intensity: number,
  ellipse: boolean,
) {
  const r = deviceRect(ctx, 0, 0, width, height);
  const cell =
    mode === "pixelate"
      ? Math.max(2, Math.round(intensity * 0.5)) * r.scale
      : 1;
  const inside = {
    left: Math.max(0, Math.floor(r.left)),
    top: Math.max(0, Math.floor(r.top)),
    right: Math.min(ctx.canvas.width, Math.ceil(r.right)),
    bottom: Math.min(ctx.canvas.height, Math.ceil(r.bottom)),
  };
  // Blocks are counted from the object's corner, so they stay put when part is off screen.
  if (mode === "pixelate") {
    const back = (edge: number, start: number) =>
      Math.max(0, start + Math.floor((edge - start) / cell) * cell);
    inside.left = Math.round(back(inside.left, r.left));
    inside.top = Math.round(back(inside.top, r.top));
  }
  const w = inside.right - inside.left;
  const h = inside.bottom - inside.top;
  if (w < 1 || h < 1) return;

  const factor =
    mode === "pixelate" ? cell : Math.max(1, intensity * 0.45 * r.scale);
  // Straight to half size when it ends up smaller anyway: this runs on every redraw.
  const start = factor >= 2 ? 2 : 1;
  const copy = scratch(Math.ceil(w / start), Math.ceil(h / start));
  copy.ctx.drawImage(
    ctx.canvas,
    inside.left,
    inside.top,
    w,
    h,
    0,
    0,
    copy.canvas.width,
    copy.canvas.height,
  );
  const small = resample(copy.canvas, w / factor, h / factor);

  ctx.save();
  ctx.beginPath();
  if (ellipse)
    ctx.ellipse(
      width / 2,
      height / 2,
      width / 2,
      height / 2,
      0,
      0,
      Math.PI * 2,
    );
  else ctx.rect(0, 0, width, height);
  ctx.clip();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  const paint = (image: HTMLCanvasElement) =>
    ctx.drawImage(image, inside.left, inside.top, w, h);
  // The average colour goes down first, in case a smoothed edge isn't fully opaque.
  ctx.imageSmoothingEnabled = true;
  paint(resample(small, 1, 1));
  if (mode === "pixelate") {
    ctx.imageSmoothingEnabled = false;
    // Whole blocks, so the last row and column aren't squeezed.
    ctx.drawImage(small, inside.left, inside.top, w, h);
  } else {
    // The last doubling happens as it is painted.
    paint(factor > 2 ? resample(small, w / 2, h / 2) : small);
  }
  ctx.restore();
}

/**
 * Enlarges the canvas around the middle of a `width` × `height` box at the origin to fill it.
 * Returns false when that part isn't all on the canvas (scrolled off screen).
 */
export function enlarge(ctx: Ctx, width: number, height: number, zoom: number) {
  const w = width / zoom;
  const h = height / zoom;
  const r = deviceRect(ctx, (width - w) / 2, (height - h) / 2, w, h);
  if (
    r.left < 0 ||
    r.top < 0 ||
    r.right > ctx.canvas.width ||
    r.bottom > ctx.canvas.height
  )
    return false;
  const copy = scratch(r.right - r.left, r.bottom - r.top);
  copy.ctx.drawImage(
    ctx.canvas,
    r.left,
    r.top,
    r.right - r.left,
    r.bottom - r.top,
    0,
    0,
    copy.canvas.width,
    copy.canvas.height,
  );
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(copy.canvas, 0, 0, width, height);
  return true;
}

interface FlatShadow {
  shadowEnabled?: boolean;
  shadowOpacity?: number;
  shadowBlur?: number;
  shadowOffsetX?: number;
  shadowOffsetY?: number;
}

/**
 * Draws several overlapping parts as if they were one: a see-through arrow has no darker patch
 * where its head meets its shaft, and the two cast a single shadow. Canvas shadows ignore the
 * transform, so they are scaled here to look the same at every zoom and in the export.
 *
 * `around` are points the parts lie near, and `reach` how far beyond them they can go.
 */
export function drawFlat(
  ctx: Ctx,
  around: Pt[],
  reach: number,
  shadow: FlatShadow,
  paint: (ctx: Ctx) => void,
) {
  if (!shadow.shadowEnabled && ctx.globalAlpha >= 1) {
    paint(ctx);
    return;
  }
  const m = ctx.getTransform();
  const scale = Math.hypot(m.a, m.b) || 1;
  const xs = around.map((p) => m.a * p.x + m.c * p.y + m.e);
  const ys = around.map((p) => m.b * p.x + m.d * p.y + m.f);
  const pad = (reach + 32) * scale + 2;
  // Reduced one by one: a long pen stroke has too many points to spread into Math.min.
  const min = (v: number[]) => v.reduce((a, b) => Math.min(a, b), Infinity);
  const max = (v: number[]) => v.reduce((a, b) => Math.max(a, b), -Infinity);
  const left = Math.max(-pad, Math.floor(min(xs) - pad));
  const top = Math.max(-pad, Math.floor(min(ys) - pad));
  const right = Math.min(ctx.canvas.width + pad, Math.ceil(max(xs) + pad));
  const bottom = Math.min(ctx.canvas.height + pad, Math.ceil(max(ys) + pad));
  if (right <= left || bottom <= top) return;
  const x = Math.floor(left);
  const y = Math.floor(top);
  const layer = scratch(right - x, bottom - y);
  layer.ctx.setTransform(m.a, m.b, m.c, m.d, m.e - x, m.f - y);
  paint(layer.ctx);
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (shadow.shadowEnabled) {
    ctx.shadowColor = `rgba(0,0,0,${shadow.shadowOpacity ?? 1})`;
    ctx.shadowBlur = (shadow.shadowBlur ?? 0) * scale;
    ctx.shadowOffsetX = (shadow.shadowOffsetX ?? 0) * scale;
    ctx.shadowOffsetY = (shadow.shadowOffsetY ?? 0) * scale;
  }
  ctx.drawImage(layer.canvas, x, y);
  ctx.restore();
}

/** How bright an area of `image` is on average, 0–1; transparent parts count as white. */
export function brightness(
  image: CanvasImageSource,
  area: { x: number; y: number; width: number; height: number },
) {
  const { ctx } = scratch(8, 8);
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, 8, 8);
  ctx.drawImage(
    image,
    area.x,
    area.y,
    Math.max(1, area.width),
    Math.max(1, area.height),
    0,
    0,
    8,
    8,
  );
  const d = ctx.getImageData(0, 0, 8, 8).data;
  let sum = 0;
  for (let i = 0; i < d.length; i += 4)
    sum += d[i] * 0.299 + d[i + 1] * 0.587 + d[i + 2] * 0.114;
  return sum / (64 * 255);
}

/** Paints an image object into a picture the way the editor shows it. */
export function drawImageShape(canvas: HTMLCanvasElement, shape: ImageShape) {
  const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
  const { image, width, height, rotation = 0 } = shape;
  // An untouched copy lands on whole pixels, so it stays as sharp as it was.
  const exact =
    !rotation &&
    Math.abs(width - image.width) < 0.01 &&
    Math.abs(height - image.height) < 0.01;
  ctx.save();
  ctx.imageSmoothingQuality = "high";
  ctx.translate(
    exact ? Math.round(shape.x) : shape.x,
    exact ? Math.round(shape.y) : shape.y,
  );
  ctx.rotate((rotation * Math.PI) / 180);
  ctx.globalAlpha = shape.opacity ?? 1;
  const shadow = shadowProps(shape.shadow, 8);
  if (shadow.shadowEnabled) {
    ctx.shadowColor = `rgba(0,0,0,${shadow.shadowOpacity})`;
    ctx.shadowBlur = shadow.shadowBlur!;
    ctx.shadowOffsetX = shadow.shadowOffsetX!;
    ctx.shadowOffsetY = shadow.shadowOffsetY!;
  }
  ctx.drawImage(image, 0, 0, width, height);
  ctx.restore();
}

/** Draws an emoji as large as fits the box, centred on what it paints. */
export function drawStamp(
  ctx: Ctx,
  glyph: string,
  width: number,
  height: number,
) {
  const at = 100;
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.font = `${at}px ${EMOJI_FONT}`;
  const m = ctx.measureText(glyph);
  const w = m.actualBoundingBoxLeft + m.actualBoundingBoxRight;
  const h = m.actualBoundingBoxAscent + m.actualBoundingBoxDescent;
  if (!w || !h) return;
  const scale = Math.min(width / w, height / h) * 0.96;
  ctx.font = `${at * scale}px ${EMOJI_FONT}`;
  ctx.fillStyle = "#000";
  ctx.fillText(
    glyph,
    width / 2 -
      ((m.actualBoundingBoxRight - m.actualBoundingBoxLeft) / 2) * scale,
    height / 2 +
      ((m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2) * scale,
  );
}
