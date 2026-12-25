/**
 * Canvas to PNG bytes. `canvas.toBlob` waits for the page to be idle, up to a second each
 * time, and a big picture then blocks the window, so a worker does it. `toBlob` remains for
 * a WebView without `OffscreenCanvas`.
 */
import type { PngReply } from "./pngWorker";

let worker: Worker | null | undefined;
let lastId = 0;
/** The worker is known to work. */
let answered = false;
/** Time for its first picture, in ms: generous, as a big one takes seconds. */
const START_WITHIN = 10_000;
const waiting = new Map<number, (png: ArrayBuffer | undefined) => void>();

function pngWorker() {
  if (worker !== undefined) return worker;
  if (typeof OffscreenCanvas === "undefined") return (worker = null);
  worker = new Worker(new URL("./pngWorker.ts", import.meta.url), {
    type: "module",
  });
  worker.onmessage = ({ data }: MessageEvent<PngReply>) => {
    answered = true;
    waiting.get(data.id)?.(data.png);
    waiting.delete(data.id);
  };
  worker.onerror = giveUp;
  return worker;
}

/** Back to `toBlob` for good. */
function giveUp() {
  worker?.terminate();
  worker = null;
  for (const done of waiting.values()) done(undefined);
  waiting.clear();
}

async function inWorker(canvas: HTMLCanvasElement) {
  const target = pngWorker();
  if (!target) return undefined;
  const bitmap = await createImageBitmap(canvas);
  return new Promise<ArrayBuffer | undefined>((done) => {
    const id = ++lastId;
    waiting.set(id, done);
    // A worker that never started may not report it. Saving must not hang on that.
    if (!answered) setTimeout(() => !answered && giveUp(), START_WITHIN);
    target.postMessage({ id, bitmap }, [bitmap]);
  });
}

export async function encodePng(canvas: HTMLCanvasElement) {
  const png = await inWorker(canvas).catch(() => undefined);
  if (png) return png;
  const blob = await new Promise<Blob | null>((r) =>
    canvas.toBlob(r, "image/png"),
  );
  if (!blob) throw new Error("Export failed");
  return blob.arrayBuffer();
}
