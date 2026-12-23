/** Pure drawing maths for the editor's objects: no Konva or React here. */
import type {
  Area,
  BoxKind,
  CalloutShape,
  Cap,
  Dash,
  LineShape,
  ShadowDir,
  Shape,
} from "./types";

export interface Pt {
  x: number;
  y: number;
}

/** A line's centre path: straight, or a quadratic Bezier through `control`, as a polyline. */
export function linePath(shape: Pick<LineShape, "points" | "control">): Pt[] {
  const [x0, y0, x1, y1] = shape.points;
  const c = shape.control;
  if (!c)
    return [
      { x: x0, y: y0 },
      { x: x1, y: y1 },
    ];
  // `control` is the point the curve passes through at its middle; the Bezier control point
  // that achieves that is twice as far from the chord.
  const cx = 2 * c.x - (x0 + x1) / 2;
  const cy = 2 * c.y - (y0 + y1) / 2;
  const out: Pt[] = [];
  const steps = 40;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const a = (1 - t) * (1 - t);
    const b = 2 * (1 - t) * t;
    const d = t * t;
    out.push({ x: a * x0 + b * cx + d * x1, y: a * y0 + b * cy + d * y1 });
  }
  return out;
}

const dist = (a: Pt, b: Pt) => Math.hypot(b.x - a.x, b.y - a.y);

export function pathLength(path: Pt[]) {
  let n = 0;
  for (let i = 1; i < path.length; i++) n += dist(path[i - 1], path[i]);
  return n;
}

/** Cuts `fromStart` and `fromEnd` length off a polyline, so caps can sit on its ends. */
export function trimPath(path: Pt[], fromStart: number, fromEnd: number): Pt[] {
  const total = pathLength(path);
  if (total <= fromStart + fromEnd + 0.5) {
    const mid = pointAt(path, Math.min(total, fromStart));
    return [mid, mid];
  }
  const out: Pt[] = [pointAt(path, fromStart)];
  let acc = 0;
  for (let i = 1; i < path.length; i++) {
    acc += dist(path[i - 1], path[i]);
    if (acc > fromStart && acc < total - fromEnd) out.push(path[i]);
  }
  out.push(pointAt(path, total - fromEnd));
  return out;
}

function pointAt(path: Pt[], at: number): Pt {
  let acc = 0;
  for (let i = 1; i < path.length; i++) {
    const seg = dist(path[i - 1], path[i]);
    if (acc + seg >= at) {
      const t = seg ? (at - acc) / seg : 0;
      return {
        x: path[i - 1].x + (path[i].x - path[i - 1].x) * t,
        y: path[i - 1].y + (path[i].y - path[i - 1].y) * t,
      };
    }
    acc += seg;
  }
  return path[path.length - 1];
}

/** Unit direction the path travels at its end (or, with `atStart`, away from its start). */
export function endDirection(path: Pt[], atStart: boolean): Pt {
  const total = pathLength(path);
  const probe = Math.min(total, 6);
  const [tip, back] = atStart
    ? [path[0], pointAt(path, probe)]
    : [path[path.length - 1], pointAt(path, total - probe)];
  const len = dist(back, tip) || 1;
  return { x: (tip.x - back.x) / len, y: (tip.y - back.y) / len };
}

/** How far a cap's shape reaches back along the line from its tip, so the shaft stops there. */
export function capInset(cap: Cap, width: number, size: number) {
  const s = capLength(width, size);
  switch (cap) {
    case "arrow":
      return s * 0.9;
    case "barbed":
      return s * 0.6;
    case "circle":
    case "square":
    case "diamond":
      return 0;
    default:
      return 0;
  }
}

export const capLength = (width: number, size: number) =>
  Math.max(width * 1.2, width * (1 + size * 0.9));

/**
 * Draws a cap at `tip`, pointing along `dir`, into `ctx` as a filled (or for open/tbar,
 * stroked) path. Returns whether it needs a stroke rather than a fill.
 */
export function capPath(
  ctx: CanvasRenderingContext2D | Path2D,
  cap: Cap,
  tip: Pt,
  dir: Pt,
  width: number,
  size: number,
): "fill" | "stroke" | null {
  const len = capLength(width, size);
  const half = len * 0.55;
  const nx = -dir.y;
  const ny = dir.x;
  const back = (d: number, side = 0) => ({
    x: tip.x - dir.x * d + nx * side,
    y: tip.y - dir.y * d + ny * side,
  });
  const poly = (pts: Pt[]) => {
    ctx.moveTo(pts[0].x, pts[0].y);
    for (const p of pts.slice(1)) ctx.lineTo(p.x, p.y);
    ctx.closePath();
  };
  switch (cap) {
    case "arrow":
      poly([tip, back(len, half), back(len, -half)]);
      return "fill";
    case "barbed":
      poly([tip, back(len, half), back(len * 0.62), back(len, -half)]);
      return "fill";
    case "open": {
      const a = back(len, half);
      const b = back(len, -half);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(tip.x, tip.y);
      ctx.lineTo(b.x, b.y);
      return "stroke";
    }
    case "circle": {
      const r = Math.max(width, len * 0.42);
      const c = back(0);
      ctx.moveTo(c.x + r, c.y);
      ctx.arc(c.x, c.y, r, 0, Math.PI * 2);
      return "fill";
    }
    case "square": {
      const r = Math.max(width, len * 0.4);
      poly([back(-r, r), back(r, r), back(r, -r), back(-r, -r)]);
      return "fill";
    }
    case "diamond": {
      const r = Math.max(width * 1.2, len * 0.5);
      poly([back(-r), back(0, r), back(r), back(0, -r)]);
      return "fill";
    }
    case "tbar": {
      const r = Math.max(width * 1.5, len * 0.5);
      const a = back(0, r);
      const b = back(0, -r);
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      return "stroke";
    }
    default:
      return null;
  }
}

/** Canvas dash pattern for a line of `width`, given its cap style. */
export function dashArray(dash: Dash, width: number, round: boolean): number[] {
  const w = Math.max(1, width);
  const gap = round ? w * 2.2 : w * 1.2;
  const dot = round ? 0.001 : w;
  const long = round ? w * 2 : w * 3;
  switch (dash) {
    case "dash":
      return [long, gap];
    case "dot":
      return [dot, gap];
    case "dashdot":
      return [long, gap, dot, gap];
    case "dashdotdot":
      return [long, gap, dot, gap, dot, gap];
    default:
      return [];
  }
}

const SHADOW_DIR: Record<ShadowDir, [number, number]> = {
  tl: [-1, -1],
  t: [0, -1],
  tr: [1, -1],
  l: [-1, 0],
  center: [0, 0],
  r: [1, 0],
  bl: [-1, 1],
  b: [0, 1],
  br: [1, 1],
};

/** Konva props for a drop shadow in direction `dir`, sized to the object. */
export function shadowProps(dir: ShadowDir | null | undefined, size: number) {
  if (!dir) return { shadowEnabled: false };
  const [dx, dy] = SHADOW_DIR[dir];
  const offset = Math.max(2, Math.min(12, size * 0.35));
  return {
    shadowEnabled: true,
    shadowColor: "#000000",
    shadowOpacity: dir === "center" ? 0.55 : 0.4,
    shadowBlur: Math.max(4, Math.min(18, size * 0.8)),
    shadowOffsetX: dx * offset,
    shadowOffsetY: dy * offset,
  };
}

/** Outline of a Shape-tool object of the given size, as polygon points (except rect/ellipse). */
export function boxPolygon(kind: BoxKind, w: number, h: number): Pt[] {
  switch (kind) {
    case "triangle":
      return [
        { x: w / 2, y: 0 },
        { x: w, y: h },
        { x: 0, y: h },
      ];
    case "diamond":
      return [
        { x: w / 2, y: 0 },
        { x: w, y: h / 2 },
        { x: w / 2, y: h },
        { x: 0, y: h / 2 },
      ];
    case "hexagon":
      return [
        { x: w * 0.25, y: 0 },
        { x: w * 0.75, y: 0 },
        { x: w, y: h / 2 },
        { x: w * 0.75, y: h },
        { x: w * 0.25, y: h },
        { x: 0, y: h / 2 },
      ];
    case "star": {
      const pts: Pt[] = [];
      for (let i = 0; i < 10; i++) {
        const a = -Math.PI / 2 + (i * Math.PI) / 5;
        const r = i % 2 ? 0.42 : 1;
        pts.push({
          x: w / 2 + Math.cos(a) * (w / 2) * r,
          y: h / 2 + Math.sin(a) * (h / 2) * r * 1.05 + h * 0.03,
        });
      }
      return pts;
    }
    default:
      return [
        { x: 0, y: 0 },
        { x: w, y: 0 },
        { x: w, y: h },
        { x: 0, y: h },
      ];
  }
}

/** Callout bodies with a pointer built into their outline (the rest get a line arrow). */
export const POINTER_BODIES = new Set<CalloutShape["body"]>([
  "speech",
  "speechRound",
  "cloud",
]);

/**
 * Traces a callout's body (and, for speech/cloud bodies, its pointer) into `ctx`.
 * Coordinates are relative to the callout's top-left.
 */
export function calloutPath(
  ctx: CanvasRenderingContext2D | Path2D,
  shape: Pick<CalloutShape, "body" | "width" | "height" | "tail">,
) {
  const { width: w, height: h, tail } = shape;
  switch (shape.body) {
    case "oval":
      ctx.moveTo(w, h / 2);
      ctx.ellipse(w / 2, h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
      return;
    case "rounded":
    case "speechRound": {
      const r = Math.min(h / 2, w / 2, Math.max(8, h * 0.35));
      roundRect(ctx, w, h, r, shape.body === "speechRound" ? tail : null);
      return;
    }
    case "speech":
      roundRect(ctx, w, h, Math.min(4, w / 2, h / 2), tail);
      return;
    case "cloud":
      cloud(ctx, w, h);
      if (tail) {
        // Thought bubbles: shrinking puffs out towards the tail.
        const cx = w / 2;
        const cy = h / 2;
        for (const [t, r] of [
          [0.62, 0.075],
          [0.8, 0.05],
          [0.94, 0.03],
        ]) {
          const px = cx + (tail.x - cx) * t;
          const py = cy + (tail.y - cy) * t;
          const rr = Math.max(3, Math.min(w, h) * r);
          ctx.moveTo(px + rr, py);
          ctx.arc(px, py, rr, 0, Math.PI * 2);
        }
      }
      return;
    case "arrowRight":
    case "arrowLeft": {
      const head = Math.min(w * 0.35, h * 0.6);
      const inset = h * 0.18;
      const pts: Pt[] =
        shape.body === "arrowRight"
          ? [
              { x: 0, y: inset },
              { x: w - head, y: inset },
              { x: w - head, y: 0 },
              { x: w, y: h / 2 },
              { x: w - head, y: h },
              { x: w - head, y: h - inset },
              { x: 0, y: h - inset },
            ]
          : [
              { x: w, y: inset },
              { x: head, y: inset },
              { x: head, y: 0 },
              { x: 0, y: h / 2 },
              { x: head, y: h },
              { x: head, y: h - inset },
              { x: w, y: h - inset },
            ];
      ctx.moveTo(pts[0].x, pts[0].y);
      for (const p of pts.slice(1)) ctx.lineTo(p.x, p.y);
      ctx.closePath();
      return;
    }
    default:
      ctx.rect(0, 0, w, h);
  }
}

/** Rounded rectangle, with a wedge out to `tail` merged into its outline when given. */
function roundRect(
  ctx: CanvasRenderingContext2D | Path2D,
  w: number,
  h: number,
  r: number,
  tail: Pt | null,
) {
  const inside = tail && tail.x > 0 && tail.x < w && tail.y > 0 && tail.y < h;
  if (!tail || inside) {
    ctx.moveTo(r, 0);
    ctx.arcTo(w, 0, w, h, r);
    ctx.arcTo(w, h, 0, h, r);
    ctx.arcTo(0, h, 0, 0, r);
    ctx.arcTo(0, 0, w, 0, r);
    ctx.closePath();
    return;
  }
  // The wedge leaves from the edge facing the tail, a fifth of that edge wide.
  const cx = w / 2;
  const cy = h / 2;
  const dx = (tail.x - cx) / w;
  const dy = (tail.y - cy) / h;
  const side: "t" | "b" | "l" | "r" =
    Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? "r" : "l") : dy > 0 ? "b" : "t";
  const base = side === "t" || side === "b" ? w : h;
  const half = Math.max(6, base * 0.1);
  const at =
    side === "t" || side === "b"
      ? clampNum(tail.x, r + half, w - r - half)
      : clampNum(tail.y, r + half, h - r - half);
  ctx.moveTo(r, 0);
  if (side === "t") {
    ctx.lineTo(at - half, 0);
    ctx.lineTo(tail.x, tail.y);
    ctx.lineTo(at + half, 0);
  }
  ctx.arcTo(w, 0, w, h, r);
  if (side === "r") {
    ctx.lineTo(w, at - half);
    ctx.lineTo(tail.x, tail.y);
    ctx.lineTo(w, at + half);
  }
  ctx.arcTo(w, h, 0, h, r);
  if (side === "b") {
    ctx.lineTo(at + half, h);
    ctx.lineTo(tail.x, tail.y);
    ctx.lineTo(at - half, h);
  }
  ctx.arcTo(0, h, 0, 0, r);
  if (side === "l") {
    ctx.lineTo(0, at + half);
    ctx.lineTo(tail.x, tail.y);
    ctx.lineTo(0, at - half);
  }
  ctx.arcTo(0, 0, w, 0, r);
  ctx.closePath();
}

function cloud(ctx: CanvasRenderingContext2D | Path2D, w: number, h: number) {
  // Puffs around an ellipse.
  const n = 10;
  const rx = w / 2;
  const ry = h / 2;
  const pts: Pt[] = [];
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2;
    pts.push({
      x: rx + Math.cos(a) * rx * 0.86,
      y: ry + Math.sin(a) * ry * 0.8,
    });
  }
  ctx.moveTo(pts[0].x, pts[0].y);
  for (let i = 0; i < n; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % n];
    const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    const ox = mid.x - rx;
    const oy = mid.y - ry;
    const len = Math.hypot(ox / rx, oy / ry) || 1;
    ctx.quadraticCurveTo(
      rx + (ox / len) * 1.18,
      ry + (oy / len) * 1.18,
      b.x,
      b.y,
    );
  }
  ctx.closePath();
}

const clampNum = (v: number, lo: number, hi: number) =>
  hi < lo ? (lo + hi) / 2 : Math.min(hi, Math.max(lo, v));

/** Where a callout's line arrow leaves its body: the edge point facing the tail. */
export function calloutAnchor(
  shape: Pick<CalloutShape, "width" | "height" | "tail">,
): Pt {
  const { width: w, height: h, tail } = shape;
  const c = { x: w / 2, y: h / 2 };
  if (!tail) return c;
  const dx = tail.x - c.x;
  const dy = tail.y - c.y;
  if (!dx && !dy) return c;
  const t = Math.min(
    dx ? w / 2 / Math.abs(dx) : Infinity,
    dy ? h / 2 / Math.abs(dy) : Infinity,
  );
  return { x: c.x + dx * t, y: c.y + dy * t };
}

/** Points of a step badge's outline when it has a point. */
export function stepPointer(size: number, angleDeg: number): Pt[] {
  const r = size / 2;
  const a = (angleDeg * Math.PI) / 180;
  const tip = { x: Math.cos(a) * r * 1.55, y: Math.sin(a) * r * 1.55 };
  const spread = 0.5;
  return [
    { x: Math.cos(a - spread) * r, y: Math.sin(a - spread) * r },
    tip,
    { x: Math.cos(a + spread) * r, y: Math.sin(a + spread) * r },
  ];
}

/** Collects every point a path visits (control points too), for a generous bounding box. */
class BoundsRecorder {
  x0 = Infinity;
  y0 = Infinity;
  x1 = -Infinity;
  y1 = -Infinity;
  add(x: number, y: number, r = 0) {
    this.x0 = Math.min(this.x0, x - r);
    this.y0 = Math.min(this.y0, y - r);
    this.x1 = Math.max(this.x1, x + r);
    this.y1 = Math.max(this.y1, y + r);
  }
  moveTo(x: number, y: number) {
    this.add(x, y);
  }
  lineTo(x: number, y: number) {
    this.add(x, y);
  }
  quadraticCurveTo(cx: number, cy: number, x: number, y: number) {
    this.add(cx, cy);
    this.add(x, y);
  }
  bezierCurveTo(
    ax: number,
    ay: number,
    bx: number,
    by: number,
    x: number,
    y: number,
  ) {
    this.add(ax, ay);
    this.add(bx, by);
    this.add(x, y);
  }
  arcTo(ax: number, ay: number, bx: number, by: number) {
    this.add(ax, ay);
    this.add(bx, by);
  }
  arc(x: number, y: number, r: number) {
    this.add(x, y, r);
  }
  ellipse(x: number, y: number, rx: number, ry: number) {
    this.add(x - rx, y - ry);
    this.add(x + rx, y + ry);
  }
  rect(x: number, y: number, w: number, h: number) {
    this.add(x, y);
    this.add(x + w, y + h);
  }
  closePath() {}
}

/** Records a line and its end caps, as `drawStroke` draws them. */
function recordStroke(
  rec: BoundsRecorder,
  path: Pt[],
  width: number,
  caps: [Cap, number, Cap, number],
) {
  const [startCap, startSize, endCap, endSize] = caps;
  for (const p of path) rec.add(p.x, p.y, width / 2);
  if (path.length < 2) return;
  const ctx = rec as unknown as Path2D;
  capPath(ctx, startCap, path[0], endDirection(path, true), width, startSize);
  capPath(
    ctx,
    endCap,
    path[path.length - 1],
    endDirection(path, false),
    width,
    endSize,
  );
}

/**
 * Where an object draws, in image pixels (shadows aside): its outline, stroke, arrowheads,
 * callout tail and step point, turned by its rotation.
 */
export function shapeBounds(shape: Shape): {
  x: number;
  y: number;
  width: number;
  height: number;
} {
  const rec = new BoundsRecorder();
  let pad = 0;
  switch (shape.type) {
    case "arrow":
    case "line":
      recordStroke(rec, linePath(shape), shape.strokeWidth, [
        shape.startCap,
        shape.startSize,
        shape.endCap,
        shape.endSize,
      ]);
      break;
    case "pen":
      for (let i = 0; i + 1 < shape.points.length; i += 2)
        rec.add(shape.points[i], shape.points[i + 1]);
      pad = shape.strokeWidth;
      break;
    case "step": {
      const r = shape.size / 2;
      rec.add(0, 0, r);
      if (shape.style === "circlePoint" || shape.style === "squarePoint")
        for (const p of stepPointer(shape.size, shape.pointAngle ?? 135))
          rec.add(p.x, p.y);
      break;
    }
    case "callout": {
      const pointer = POINTER_BODIES.has(shape.body);
      calloutPath(rec as unknown as Path2D, {
        ...shape,
        tail: pointer ? shape.tail : null,
      });
      pad = shape.outline !== null ? shape.strokeWidth / 2 : 0;
      if (!pointer && shape.tail)
        recordStroke(
          rec,
          [calloutAnchor(shape), shape.tail],
          shape.arrowWidth,
          ["none", 3, shape.arrowCap, 3],
        );
      break;
    }
    default:
      rec.rect(0, 0, shape.width, shape.height);
      if (shape.type === "shape" && shape.outline !== null)
        pad = shape.strokeWidth / 2;
      else if (shape.type === "text" && shape.outline !== null)
        pad = shape.outlineWidth;
      else if (shape.type === "magnify") pad = shape.strokeWidth / 2;
  }
  if (!Number.isFinite(rec.x0))
    return { x: shape.x, y: shape.y, width: 0, height: 0 };
  const a = ((shape.rotation ?? 0) * Math.PI) / 180;
  const cos = Math.cos(a);
  const sin = Math.sin(a);
  const out = new BoundsRecorder();
  for (const [x, y] of [
    [rec.x0 - pad, rec.y0 - pad],
    [rec.x1 + pad, rec.y0 - pad],
    [rec.x1 + pad, rec.y1 + pad],
    [rec.x0 - pad, rec.y1 + pad],
  ])
    out.add(shape.x + x * cos - y * sin, shape.y + x * sin + y * cos);
  return {
    x: out.x0,
    y: out.y0,
    width: out.x1 - out.x0,
    height: out.y1 - out.y0,
  };
}

/** Drops points that stray less than `tolerance` from the line through their neighbours. */
export function simplifyPoints(points: number[], tolerance: number): number[] {
  const n = points.length / 2;
  if (n < 3) return points;
  const keep = new Uint8Array(n);
  keep[0] = keep[n - 1] = 1;
  const stack: [number, number][] = [[0, n - 1]];
  while (stack.length) {
    const [a, b] = stack.pop()!;
    const ax = points[a * 2];
    const ay = points[a * 2 + 1];
    const dx = points[b * 2] - ax;
    const dy = points[b * 2 + 1] - ay;
    const len2 = dx * dx + dy * dy;
    let far = -1;
    let most = tolerance;
    for (let i = a + 1; i < b; i++) {
      const px = points[i * 2] - ax;
      const py = points[i * 2 + 1] - ay;
      const t = len2 ? clampNum((px * dx + py * dy) / len2, 0, 1) : 0;
      const d = Math.hypot(px - t * dx, py - t * dy);
      if (d > most) {
        most = d;
        far = i;
      }
    }
    if (far < 0) continue;
    keep[far] = 1;
    stack.push([a, far], [far, b]);
  }
  return points.filter((_, i) => keep[i >> 1]);
}

/** Evens out hand jitter by averaging each point with its neighbours; the ends stay put. */
export function steadyPoints(points: number[], passes = 2): number[] {
  let from = points;
  for (let pass = 0; pass < passes; pass++) {
    const to = [...from];
    for (let i = 2; i < from.length - 2; i++)
      to[i] = (from[i - 2] + 2 * from[i] + from[i + 2]) / 4;
    from = to;
  }
  return from;
}

/** The largest area of proportion `ratio` (width / height) that fits in `area`, centred. */
export function fitRatio(area: Area, ratio: number): Area {
  const width = Math.min(area.width, area.height * ratio);
  const height = width / ratio;
  return {
    x: area.x + (area.width - width) / 2,
    y: area.y + (area.height - height) / 2,
    width,
    height,
  };
}

/** Where a box of this size goes so that it stays inside `area`, as near as possible to (x, y). */
export function keepInside(
  x: number,
  y: number,
  width: number,
  height: number,
  area: Area,
): Pt {
  return {
    x: Math.max(area.x, Math.min(x, area.x + area.width - width)),
    y: Math.max(area.y, Math.min(y, area.y + area.height - height)),
  };
}

/** How far to nudge a dragged box so an edge or its middle lines up with another's. */
export function snapBox(box: Area, others: Area[], within: number) {
  const axis = (start: number, size: number, starts: [number, number][]) => {
    let best: { by: number; at: number } | null = null;
    for (const [s, length] of starts)
      for (const target of [s, s + length / 2, s + length])
        for (const own of [start, start + size / 2, start + size]) {
          const by = target - own;
          if (
            Math.abs(by) <= within &&
            (!best || Math.abs(by) < Math.abs(best.by))
          )
            best = { by, at: target };
        }
    return best;
  };
  return {
    x: axis(
      box.x,
      box.width,
      others.map((o) => [o.x, o.width]),
    ),
    y: axis(
      box.y,
      box.height,
      others.map((o) => [o.y, o.height]),
    ),
  };
}

export const contains = (a: Area, p: Pt) =>
  p.x >= a.x && p.x < a.x + a.width && p.y >= a.y && p.y < a.y + a.height;

export const overlaps = (a: Area, b: Area) =>
  a.x < b.x + b.width &&
  b.x < a.x + a.width &&
  a.y < b.y + b.height &&
  b.y < a.y + a.height;

/** Whether a round brush of this radius, drawn through `points`, reaches the box. */
export function strokeTouches(points: number[], radius: number, box: Area) {
  const grown = {
    x: box.x - radius,
    y: box.y - radius,
    width: box.width + 2 * radius,
    height: box.height + 2 * radius,
  };
  for (let i = 0; i + 1 < points.length; i += 2) {
    const from = { x: points[i], y: points[i + 1] };
    if (contains(grown, from)) return true;
    if (i + 3 >= points.length) break;
    // A fast stroke can cross the box between two points.
    const dx = points[i + 2] - from.x;
    const dy = points[i + 3] - from.y;
    const steps = Math.ceil(Math.hypot(dx, dy) / 4);
    for (let n = 1; n < steps; n++)
      if (
        contains(grown, {
          x: from.x + (dx * n) / steps,
          y: from.y + (dy * n) / steps,
        })
      )
        return true;
  }
  return false;
}
