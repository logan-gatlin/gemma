import { gp, type Box, type Drawing as Draw, type Handler, type Size, type Vector2, type Vector4, type View } from "@gemma/core";
import { controlling, clamp, loose, rangeOf, stays } from "@gemma/core/internal.ts";
import { canvas, moved, roundUp, steady, travel, type Look, type Pen } from "@gemma/ui";
import { data, lightness, markup, once, type Drawing, type Sheet } from "./drawing.ts";
import { flatten, mapped, type Path } from "./knots.ts";

export const pitch = 22;
export const scaleHeight = 25;

interface Ruled extends Size { readonly square: number; readonly shown?: number }
export const view = ({ square, shown = square, ...size }: Ruled) => gp.view(size, pitch / shown);
export function around(box: Vector4 | null | undefined, size: Size, rim: number) {
  if (!box) return view({ ...size, square: 100 });
  const [left, bottom, right, top] = box;
  return gp.fit([right - left, top - bottom], size, rim, [(left + right) / 2, (bottom + top) / 2]);
}

export const limits = ({ width, height }: Size, square: number) => [width, height].map(room => Math.floor(room / pitch - 1) / 2 * square);
function reaches(size: Size, box: Vector4 | null | undefined) {
  const rooms = limits(size, 1);
  const need = (reach: (low: number, high: number) => number) => box && Math.max(...rooms.map((room, i) => reach(box[i], box[i + 2]) / room)) || 0;
  const near = need((low, high) => Math.abs(clamp(0, low, high))), whole = need((low, high) => Math.max(-low, high));
  return { near, whole };
}
const smallest = 1e-6, biggest = 5e9;
export function scaleFor(chosen: number, least = smallest, most = biggest) {
  const low = roundUp(clamp(least, smallest, biggest)), high = clamp(most, low, biggest);
  const step = roundUp(clamp(chosen, low, biggest)), fresh = step <= high ? step : low;
  const square = steady(fresh, old => old >= fresh && old <= high);
  return { square, shown: travel("square", square), least: low, most: high };
}
export function fitBoard(size: Size, box: Vector4 | null | undefined, chosen: number | null) {
  const { near, whole } = reaches(size, box);
  return { ...size, ...scaleFor(chosen ?? Math.max(100, whole), near) };
}

export const kept = (n: number, limit: number, from = 0) => ({ min: Math.min(n, -limit - from), max: Math.max(n, limit - from) });
export function slide(position: Vector2, size: Ruled): Handler {
  const most = limits(size, size.square);
  const shift = (way: number, axis: 0 | 1) => moved(position[axis], way, size.square / pitch, kept(position[axis], most[axis]));
  return ({ dx, dy }) => ({ position: [shift(dx, 0), shift(-dy, 1)] });
}

interface Surface { readonly draw: Draw }
export const toneFor = (drawing: Drawing | null | undefined) => travel("tone", stays("tone", drawing ? lightness(drawing) : 0, 0.64, 0.72) ? 1 : 0);
export const sheen = (tone: number) => gp.blend("#f7f3e4", "#5b7278", tone);
export const blank = ({ draw }: Surface, { width, height }: Size, tone = 0) => draw.rect(0, 0, width, height, { fill: gp.linear(sheen(tone), gp.blend("#ebe6d2", "#4a6067", tone)) });
export function paper(p: Surface, { width, height }: Size, tone = 0) {
  blank(p, { width, height }, tone);
  let grid = "";
  for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height}`;
  for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
  p.draw.path(grid, { stroke: gp.fade(gp.blend("#5f97a8", "#cfe8ee", tone), 0.24), strokeWidth: 0.8, round: true });
  p.draw.path(`M${width / 2} 1V${height}M1 ${height / 2}H${width - 1}`, { stroke: gp.fade(gp.blend("#5c6f76", "#dcebee", tone), 0.5), strokeWidth: 1, round: true });
}

export function cooled(p: Pen, { width, height }: Size, ...ports: readonly string[]) {
  const opacity = 1 - Math.max(...ports.map(port => loose(port)));
  if (opacity) p.rect(0, 0, width, height, { fill: "glass", opacity });
  return opacity;
}

export const glass = ({ draw }: Surface, { width, height }: Size) => draw.checks(0, 0, width, height, pitch);

export function picture(drawings: readonly Drawing[], { width, height }: Size, options?: Omit<Sheet, keyof Size>) {
  const images = drawings.map(drawing => gp.svg(`<svg viewBox="0 0 ${width} ${height}">` +
    `${markup(drawing, { width, height, ...options })}</svg>`, { width, height }));
  return gp.div().absolute().left(1).top(1).size(width - 2, height - 1).overflowHidden()
    .children(images.map(image => image.absolute().left(-1).top(-1)));
}

const rim = 30;
export function clip(points: readonly Vector2[], { width, height }: Size, closed = false) {
  let lines = [points];
  for (const [axis, sign, limit] of [[0, -1, rim], [0, 1, width + rim], [1, -1, rim], [1, 1, height + rim]]) {
    lines = lines.flatMap(line => {
      const pieces: Vector2[][] = closed ? [[]] : [], inside = (p: Vector2) => limit - sign * p[axis];
      let open = closed;
      const add = (p: Vector2) => {
        if (open) pieces[pieces.length - 1].push(p);
        else pieces.push([p]), open = true;
      };
      line.forEach((p, i) => {
        const q = i ? line[i - 1] : closed ? line.at(-1) : null, d = inside(p), e = q ? inside(q) : 0;
        if (q && d * e < 0) {
          const t = e / (e - d);
          add([q[0] + (p[0] - q[0]) * t, q[1] + (p[1] - q[1]) * t]);
        }
        if (d < 0) open = closed;
        else add(p);
      });
      return pieces;
    });
  }
  return lines.filter(line => line.length > 1);
}

export function outline({ draw }: Surface, path: Path | null | undefined, { matrix }: Pick<View, "matrix">, size: Size, color: string, { trace = false }: { readonly trace?: boolean } = {}) {
  if (!path?.contours.length) return;
  const shown = mapped(path, matrix), knots = shown.contours.flatMap(contour => contour.knots);
  const fill = { fill: gp.blend(color, "#000000", 0.2) + "2e", nonzero: true };
  const stroke = trace ? { stroke: "#8a979b", strokeWidth: 1.3, round: true }
    : { stroke: gp.blend(color, "#000000", 0.5), strokeWidth: 2.2, round: true };
  if (knots.length < 2000 && knots.every(knot => knot.every(n => Math.abs(n) < 1e5))) {
    const closed = { contours: trace ? [] : shown.contours.filter(contour => contour.closed) };
    if (closed.contours.length) draw.path(data(closed), fill);
    return draw.path(data(shown), stroke);
  }
  const lines = flatten(shown, 0.2).flatMap(({ closed, points }) => {
    const kept = [];
    let last, left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
    for (const p of points) {
      const [x, y] = p;
      if (last && !(Math.hypot(x - last[0], y - last[1]) > 0.5)) continue;
      kept.push(last = p);
      left = Math.min(left, x), right = Math.max(right, x), top = Math.min(top, y), bottom = Math.max(bottom, y);
    }
    if (right < -rim || left > size.width + rim || bottom < -rim || top > size.height + rim) return [];
    const whole = left >= -rim && right <= size.width + rim && top >= -rim && bottom <= size.height + rim;
    return { closed, whole, points: closed && kept.length > 1 ? [...kept, kept[0]] : kept };
  });
  const cut = ({ whole, points }: { readonly whole: boolean; readonly points: readonly Vector2[] }, closed: boolean) => !whole ? clip(points, size, closed) : points.length > 1 ? [points] : [];
  const areas = trace ? [] : lines.filter(line => line.closed).flatMap(({ whole, points }) => cut({ whole, points: points.slice(1) }, true));
  if (areas.length && areas.reduce((sum, line) => sum + line.length + 1, 0) < 8000) draw.path(areas.map(line => gp.trail(line, true)).join(""), fill);
  for (const shape of lines) for (const line of cut(shape, false))
    for (let i = 0; i < line.length - 1; i += 4000) draw.path(gp.trail(line.slice(i, i + 4001)), stroke);
}

interface Handle extends Pick<Look, "onDrag" | "onPress" | "onRightPress" | "cursor" | "id" | "opacity"> {
  readonly port?: string | readonly string[]; readonly cross?: boolean; readonly dot?: Look["color"]; readonly r?: number; readonly hitRadius?: number;
}
export function gripLook(hitRadius: number, look: Look, hitCenter?: Vector2) {
  return { fill: "handle", cursor: "grab", ...look, hitRadius, hitCenter } as const;
}
export function handle(p: Pen, [x, y]: Vector2, { r = 6.5, hitRadius = 11, port, cross, dot = "bright", ...hand }: Handle) {
  const keys = typeof port === "string" ? [port] : port ?? Object.keys(hand.onDrag || {});
  if (port && typeof hand.onDrag === "function") hand.onDrag = controlling(keys, hand.onDrag);
  p.circle(x, y, r, gripLook(hitRadius, hand));
  const opacity = (hand.opacity ?? 1) * loose(...keys);
  if (cross) p.path(`M${x - r / 2} ${y}h${r}M${x} ${y - r / 2}v${r}`, { stroke: dot, width: 1.5, opacity });
  else p.circle(x, y, r * 0.33, { fill: dot, opacity });
}

export function traced(p: Pen, d: string, opacity: number) {
  if (!opacity) return;
  p.path(d, { stroke: "#0b101390", width: 3.6, opacity });
  p.path(d, { stroke: "cable", width: 1.8, opacity });
}
export function chosen(p: Pen, at: Vector2, r: number, width: number, port: string, ink = "hand") {
  const free = loose(port);
  p.circle(...at, r, { stroke: ink, width, opacity: free });
  if (free < 1) p.circle(...at, 6, { stroke: "cable", width: 1.2, opacity: 1 - free });
}

export function apart(places: readonly Vector2[]) {
  const gaps = places.slice(1).map(([x, y], i) => Math.hypot(x - places[i][0], y - places[i][1])).sort((a, b) => a - b);
  return gaps[gaps.length >> 1] ?? Infinity;
}

const magnitudes: readonly (readonly [number, string])[] = [[1e9, "G"], [1e6, "M"], [1e3, "k"]];
function markText(n: number) {
  const [size, unit] = magnitudes.find(([size]) => Math.abs(n) >= size) ?? [1, ""];
  const text = n && Math.abs(n) < 0.01 ? n.toExponential() : String(Number((n / size).toPrecision(12)));
  return text.replace("-", "−") + unit;
}

function ruler({ draw }: Surface, width: number, height: number, square: number) {
  const color = "#78edcb", marks = Math.floor((width / 2 - 38) / pitch);
  draw.rect(0, height, width, scaleHeight, { fill: "#39454a", shadow: { y: -1, blur: 2, color: "#0b101360" } });
  draw.rect(0, height + 1, width, scaleHeight - 1, { fill: gp.linear("#101a1e", "#243537") });
  for (let i = -marks; i <= marks; i++) draw.path(`M${width / 2 + i * pitch} ${height + 2}v${i % 2 ? 4 : 7}`, { stroke: color, strokeWidth: 1, round: true });
  for (const i of [-2, 0, 2]) draw.text(markText(i * square), width / 2 + i * pitch, height + 20, { color, size: 11, align: "middle", bold: true });
}

interface Plot extends Size {
  readonly zoomTo?: (square: number) => void;
  readonly square?: number; readonly least?: number; readonly most?: number;
  readonly sheet?: (p: Surface, size: Size) => void; readonly picture?: Box | null; readonly lines?: (p: Surface) => void;
}
function zoom(p: Pen, x: number, closer: boolean, onPress: Handler | false) {
  p.rect(x, 2, 26, 21, { fill: "key", onPress }, () => {
    const u = x + 11.5, v = 10.3;
    p.path(`M${u + 4} ${v + 4}l4 3.6`, { stroke: "bright", width: 2.4 });
    p.path(gp.oval([u, v], 5.6), { fill: "#ffffff90", stroke: "bright", width: 1.4 });
    p.path(`M${u - 2.6} ${v}h5.2` + (closer ? `M${u} ${v - 2.6}v5.2` : ""), { stroke: "bright", width: 1.4 });
  });
}
export function plot({ width, height, square, zoomTo, least = smallest, most = biggest, sheet = paper, picture, lines }: Plot, paint?: (p: Pen) => void) {
  const size = { width, height }, tall = height + (square === undefined ? 0 : scaleHeight);
  const layer = (paint: (p: Surface) => void) => gp.canvas(paint, size).absolute().top(0).left(0).size(width, height);
  const back = layer(p => {
    sheet(p, size);
    if (!picture) lines?.(p);
  });
  const front = gp.div().absolute().inset(0);
  if (picture && lines) front.child(layer(lines));
  if (paint) front.child(gp.div().absolute().top(0).left(0).size(width, height).overflowHidden().child(canvas(width, height, paint)));
  front.child(gp.canvas(p => {
    const { draw } = p, length = square === undefined ? height - 2 : height - 1;
    draw.rect(1, 1, width - 2, 9, { radius: 2, fill: gp.linear("#060b0db0", "#060b0d00") });
    draw.rect(1, 1, 5, length, { fill: gp.linear("#060b0dc0", "#060b0d00", 90) });
    draw.rect(width - 6, 1, 5, length, { fill: gp.linear("#060b0d00", "#060b0dc0", 90) });
    if (square !== undefined) ruler(p, width, height, square);
  }, { width, height: tall }).absolute().inset(0));
  if (square !== undefined && zoomTo) front.child(canvas(width, scaleHeight, p => {
    let current = square;
    const change = (by: number) => {
      const next = () => roundUp(current * by);
      const fits = () => next() >= least && next() <= most;
      return fits() && (() => { if (fits()) zoomTo(current = next()); });
    };
    zoom(p, 5, false, change(1.5));
    zoom(p, width - 31, true, change(1 / 2.5));
  }).absolute().left(0).top(height));
  return framed(width, tall, back, picture, front).size(width, tall);
}

function framed(width: number, height: number, back: Box, image: Box | null | undefined, front: Box) {
  const layers = gp.div().absolute().inset(-1).child(back).children(image ? [image] : []).child(front);
  const edge = gp.canvas(({ draw }) => draw.rect(0, 0, width, height, { radius: 3, stroke: "#39454a", strokeWidth: 1.4 }), { width, height });
  return gp.div().sizeFull().relative().child(gp.div().absolute().inset(1).overflowHidden().child(layers)).child(edge.absolute().inset(0));
}

const reach = once(({ knots }) => [0, 1].map(axis => rangeOf(knots.map(knot => knot[axis]))));

export function hairline({ draw }: Surface, path: Path, { matrix }: Pick<View, "matrix">, { width, height }: Size, { stroke = "#1a202366", ...paint }: { readonly stroke?: string; readonly fill?: string } = {}) {
  const [a, , , d, e, f] = matrix, contours = path.contours.filter(contour => {
    const [[left, right], [bottom, top]] = reach(contour), x = [a * left + e, a * right + e], y = [d * top + f, d * bottom + f];
    return [[...x, width], [...y, height]].every(([low, high, size]) => low < size && high > 0 && high - low < 1e5);
  });
  if (!contours.length || contours.reduce((sum, { knots }) => sum + knots.length, 0) >= 2000) return;
  draw.path(data(mapped({ contours }, matrix)), { stroke, strokeWidth: 0.7, round: true, nonzero: true, ...paint });
}
