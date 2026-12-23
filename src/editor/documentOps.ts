/** Edits to the list of objects as a whole: no React, canvas or DOM here. */
import { shapeBounds } from "./geometry";
import type { Area, Shape } from "./types";

export type Order = "front" | "forward" | "backward" | "back";

/** Moves the picked objects through the stack (later in the list is nearer the front). */
export function reorder(shapes: Shape[], ids: string[], order: Order) {
  const picked = new Set(ids);
  const mine = shapes.filter((s) => picked.has(s.id));
  const rest = shapes.filter((s) => !picked.has(s.id));
  if (order === "front") return [...rest, ...mine];
  if (order === "back") return [...mine, ...rest];
  const out = [...shapes];
  const swap = (i: number, j: number) => {
    if (!picked.has(out[i].id) || picked.has(out[j].id)) return;
    [out[i], out[j]] = [out[j], out[i]];
  };
  if (order === "forward")
    for (let i = out.length - 2; i >= 0; i--) swap(i, i + 1);
  else for (let i = 1; i < out.length; i++) swap(i, i - 1);
  return out;
}

/**
 * Removes objects. Steps that counted on from a removed one move down a number, so the
 * sequence has no gap; a sequence that was started again at 1 is left alone.
 */
export function removeShapes(shapes: Shape[], ids: string[]) {
  let out = shapes;
  for (const id of ids) {
    const at = out.findIndex((s) => s.id === id);
    if (at < 0) continue;
    const gone = out[at];
    out = out.filter((_, i) => i !== at);
    if (gone.type !== "step") continue;
    const { sequence, n } = gone;
    // Another step with the same number means the removed one left no gap.
    if (
      out.some((s) => s.type === "step" && s.sequence === sequence && s.n === n)
    )
      continue;
    let next = n + 1;
    const lower = new Set<string>();
    for (;;) {
      const following = out.filter(
        (s) => s.type === "step" && s.sequence === sequence && s.n === next,
      );
      if (!following.length) break;
      for (const s of following) lower.add(s.id);
      next++;
    }
    out = out.map((s) =>
      s.type === "step" && lower.has(s.id) ? { ...s, n: s.n - 1 } : s,
    );
  }
  return out;
}

/** Copies of the picked objects, `offset` pixels down and to the right of them. */
export function copiesOf(
  shapes: Shape[],
  ids: string[],
  dx: number,
  dy: number,
  newId: () => string,
): Shape[] {
  const picked = new Set(ids);
  return shapes
    .filter((s) => picked.has(s.id))
    .map((s) => ({ ...s, id: newId(), x: s.x + dx, y: s.y + dy }));
}

/** Where a coordinate ends up when [from, to) is cut out and what follows moves back `shift`. */
const cutAt = (v: number, from: number, to: number, shift: number) =>
  v <= from ? v : v >= to ? v - shift : from;

/** The crop after a cut out, still framing the same part of the image. */
export function cutCrop(
  crop: Area | null,
  vertical: boolean,
  from: number,
  to: number,
  shift: number,
): Area | null {
  if (!crop) return null;
  const start = vertical ? crop.x : crop.y;
  const end = start + (vertical ? crop.width : crop.height);
  const a = cutAt(start, from, to, shift);
  const size = cutAt(end, from, to, shift) - a;
  if (size < 1) return null;
  return vertical
    ? { ...crop, x: a, width: size }
    : { ...crop, y: a, height: size };
}

/**
 * Objects after a cut out: those past the cut move back with the image, and those that were
 * wholly inside it go with it.
 */
export function cutShapes(
  shapes: Shape[],
  vertical: boolean,
  from: number,
  to: number,
  shift: number,
) {
  const out: Shape[] = [];
  for (const s of shapes) {
    const b = shapeBounds(s);
    const start = vertical ? b.x : b.y;
    const size = vertical ? b.width : b.height;
    if (start >= from && start + size <= to) continue;
    if (start + size / 2 < (from + to) / 2) out.push(s);
    else
      out.push(vertical ? { ...s, x: s.x - shift } : { ...s, y: s.y - shift });
  }
  return out;
}
