/** Compresses pictures to PNG off the main thread. See `encodePng`. */
const scope = self as unknown as {
  onmessage: (e: MessageEvent<{ id: number; bitmap: ImageBitmap }>) => void;
  postMessage: (message: PngReply, transfer?: Transferable[]) => void;
};

export interface PngReply {
  id: number;
  /** Missing when it failed. */
  png?: ArrayBuffer;
}

scope.onmessage = async ({ data: { id, bitmap } }) => {
  try {
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    canvas.getContext("2d")!.drawImage(bitmap, 0, 0);
    bitmap.close();
    const blob = await canvas.convertToBlob({ type: "image/png" });
    const png = await blob.arrayBuffer();
    scope.postMessage({ id, png }, [png]);
  } catch {
    scope.postMessage({ id });
  }
};
