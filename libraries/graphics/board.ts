import { gp, instruments, ui, type Box, type Drawing as Draw, type Face, type Hand, type Numbers, type Sets, type Size, type Tools, type Vector2, type Vector4, type View } from "@gemma/core";
import { clamp, memo, rangeOf, vectors } from "@gemma/core/internal.ts";
import { canvas, moved, roundUp, steady as hold, travel, type Look, type Pen } from "@gemma/ui";
import { data, markup, once, type Drawing, type Sheet } from "./drawing.ts";
import { flatten, mapped, type Path } from "./knots.ts";

export const pitch = 22;
export const scaleHeight = 25;

export function squareRule(square: number) {
  if (!(square > 0)) throw "A square needs a size above 0";
}

interface Ruled extends Size { readonly square: number; readonly shown?: number }
export const view = ({ square, shown = square, ...size }: Ruled) => gp.view(size, pitch / shown);
export function around(box: Vector4 | null, size: Size, rim: number) {
  if (!box) return view({ ...size, square: 100 });
  const [left, bottom, right, top] = box;
  return gp.fit([right - left, top - bottom], size, rim, [(left + right) / 2, (bottom + top) / 2]);
}

export interface Scaled<S = number> { readonly config: { readonly square: S }; readonly keep: Face["keep"] }
const largest = memo(() => ({ square: 0 }));
export function steady({ config, keep }: Scaled<number | null>, { square, squares }: { readonly square: number; readonly squares: Numbers }) {
  const last = largest(config), wide = last.square = Math.max(last.square, square), held = keep(wide, old => old >= wide);
  return { squares, square: held, shown: instruments.travel("square", held) };
}

export const limits = ({ width, height }: Size, square: number) => [width, height].map(room => Math.floor(room / pitch - 1) / 2 * square);
function reaches(size: Size, box: Vector4 | null) {
  const rooms = limits(size, 1);
  const need = (reach: (low: number, high: number) => number) => box && Math.max(...rooms.map((room, i) => reach(box[i], box[i + 2]) / room)) || 0;
  const near = need((low, high) => Math.abs(clamp(0, low, high))), whole = need((low, high) => Math.max(-low, high));
  return { near, whole };
}
export function fitted(face: Scaled<number | null>, box: Vector4 | null, size: Size) {
  const { square } = face.config, { near, whole } = reaches(size, box);
  return steady(face, { squares: instruments.ruling(100, near).squares, square: instruments.ruling(square ?? 100, square === null ? whole : near).square });
}
const smallest = 1e-6, biggest = 5e9;
export function scaleFor(chosen: number, least = smallest, most = biggest) {
  const low = roundUp(clamp(least, smallest, biggest)), high = clamp(most, low, biggest);
  const step = roundUp(clamp(chosen, low, biggest)), fresh = step <= high ? step : low;
  const square = hold(fresh, old => old >= fresh && old <= high);
  return { square, shown: travel("square", square), least: low, most: high };
}
export function fitBoard(size: Size, box: Vector4 | null, chosen: number | null) {
  const { near, whole } = reaches(size, box);
  return { ...size, ...scaleFor(chosen ?? Math.max(100, whole), near) };
}

export const kept = (n: number, limit: number, from = 0) => ({ min: Math.min(n, -limit - from), max: Math.max(n, limit - from) });
function shifted(position: Vector2, size: Size, square: number, dx: number, dy: number, move: typeof moved) {
  const most = limits(size, square);
  const slide = (way: number, axis: 0 | 1) => move(position[axis], way, square / pitch, kept(position[axis], most[axis]));
  return [slide(dx, 0), slide(-dy, 1)] as const;
}
export const slide = (position: Vector2, size: Ruled): Sets => ({
  position: ({ dx, dy }) => dx || dy ? shifted(position, size, size.square, dx, dy, moved) : undefined,
});
interface Sliding extends Pick<Hand, "dx" | "dy" | "moved"> { readonly start: { readonly position: Vector2 | null }; readonly data: { readonly square: number } }
export const slid = (size: Size) => ({ start: { position }, dx, dy, moved, data: { square } }: Sliding) => {
  if (!position || !dx && !dy) return {};
  return { position: shifted(position, size, square, dx, dy, moved) };
};

interface Surface { readonly draw: Draw }
export const blank = ({ draw }: Surface, { width, height }: Size) => draw.rect(0, 0, width, height, { fill: gp.linear("#f7f3e4", "#ebe6d2") });
export function paper(p: Surface, { width, height }: Size) {
  blank(p, { width, height });
  let grid = "";
  for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height}`;
  for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
  p.draw.path(grid, { stroke: "#5f97a83d", strokeWidth: 0.8, round: true });
  p.draw.path(`M${width / 2} 1V${height}M1 ${height / 2}H${width - 1}`, { stroke: "#5c6f7680", strokeWidth: 1, round: true });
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

export function outline({ draw }: Surface, path: Path | null, { matrix }: Pick<View, "matrix">, size: Size, color: string, { trace = false }: { readonly trace?: boolean } = {}) {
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

export function pin({ draw, line, bead }: Pick<Tools, "draw" | "line" | "bead">, [x, y]: Vector2, { r = 6.5, locked = false, cross = false, dot = instruments.ivory }: { readonly r?: number; readonly locked?: boolean; readonly cross?: boolean; readonly dot?: string } = {}) {
  const ink = bead(x, y, r, locked), color = locked ? ink : dot;
  if (cross) {
    line(x - r * 0.5, y, x + r * 0.5, y, color, 1.5);
    line(x, y - r * 0.5, x, y + r * 0.5, color, 1.5);
  } else draw.circle(x, y, r * 0.33, { fill: color });
}

interface Handle extends Pick<Look, "onDrag" | "onPress" | "onRightPress" | "cursor" | "id"> {
  readonly cross?: boolean; readonly dot?: Look["color"]; readonly r?: number;
}
export function handle(p: Pen, [x, y]: Vector2, { r = 6.5, cross, dot = "bright", ...hand }: Handle) {
  p.circle(x, y, r, { fill: "handle", cursor: hand.onDrag ? "grab" : undefined, ...hand });
  if (cross) p.path(`M${x - r / 2} ${y}h${r}M${x} ${y - r / 2}v${r}`, { stroke: dot, width: 1.5 });
  else p.circle(x, y, r * 0.33, dot);
}

export function apart(places: readonly Vector2[]) {
  const gaps = places.slice(1).map(([x, y], i) => Math.hypot(x - places[i][0], y - places[i][1])).sort((a, b) => a - b);
  return gaps[gaps.length >> 1] ?? Infinity;
}

export function hub({ draw }: Surface, [x, y]: Vector2, color: string) {
  draw.circle(x, y, 3.4, { fill: "#0b1013b0" });
  draw.circle(x, y, 2.4, { fill: color });
}

export function arrow({ draw }: Surface, from: Vector2, to: Vector2, color: string, weight = 2.4) {
  const { minus, plus, unit } = vectors, way = minus(to, from), length = Math.hypot(...way), ahead = unit(way);
  if (!ahead || length < 1) return;
  const [x, y] = ahead, head = Math.min(8, length), at = (back: number, aside: number) => plus(to, [x * back - y * aside, y * back + x * aside], -head);
  draw.line(...from, ...at(0.7, 0), { color, width: weight, round: true });
  draw.path(gp.trail([to, at(1, 0.5), at(1, -0.5)], true), { fill: color });
}

export function slats() {
  const steel = gp.canvas(({ draw, width, height }) => {
    for (let i = 0; i < 3; i++) draw.rect(0, i * height / 3, width, height / 3 - 0.8, { fill: gp.linear("#f2f5f3", "#97a3a7") });
  }, { width: 100, height: 22 }).size("auto").absolute().inset(3);
  return gp.div().sizeFull().relative().rounded(4).bg("#202628").child(steel);
}

function ruler({ draw }: Surface, width: number, height: number, square: number) {
  const color = instruments.mint, marks = Math.floor((width / 2 - 38) / pitch);
  draw.rect(0, height, width, scaleHeight, { fill: "#39454a", shadow: { y: -1, blur: 2, color: "#0b101360" } });
  draw.rect(0, height + 1, width, scaleHeight - 1, { fill: gp.linear("#101a1e", "#243537") });
  for (let i = -marks; i <= marks; i++) draw.path(`M${width / 2 + i * pitch} ${height + 2}v${i % 2 ? 4 : 7}`, { stroke: color, strokeWidth: 1, round: true });
  for (const i of [-2, 0, 2]) draw.text(instruments.markText(i * square), width / 2 + i * pitch, height + 20, { color, size: 11, align: "middle", bold: true });
}

type Paint = (p: Tools) => void;
interface Board extends Size {
  readonly square?: number; readonly squares?: Numbers; readonly sheet?: (p: Tools, size: Size) => void; readonly picture?: Box | null; readonly note?: string | false | null; readonly fault?: string | null;
}
export function board({ width, height, square, squares = instruments.squares, sheet = paper, picture, note, fault = note ? instruments.faultOf() : null }: Board, paint: Paint, parts: readonly Box[] = []) {
  const ruled = square !== undefined, tall = height + (ruled ? scaleHeight : 0);
  const layer = (paint: Paint) => instruments.face(width, tall, paint).absolute().inset(0);
  const front = layer(p => {
    const { draw } = p;
    if (fault) instruments.complain(p, fault, width, height);
    else if (note) {
      const wide = 13 * instruments.measure(note) + 16;
      draw.rect((width - wide) / 2, height / 2 - 10, wide, 20, { radius: 2, fill: instruments.paper });
      p.note(note, { y: height / 2, color: instruments.legend });
    } else paint(p);
    if (!ruled) return p.lip(0, 0, width, height, { ends: 5 });
    p.lip(0, 0, width, height + 1, { ends: 5 });
    ruler(p, width, height, square);
  });
  const frame = framed(width, tall, layer(p => sheet(p, { width, height })), picture, front);
  return ui.fixed(width, tall, frame
    .children(fault ? [] : parts)
    .children(ruled ? instruments.zoomKeys(square, squares).map((key, i) =>
      instruments.key(key, 26, 21).absolute()[i ? "right" : "left"](5).top(height + 2).size(26, 21)) : []));
}

interface Plot extends Size {
  readonly square?: number; readonly least?: number; readonly most?: number;
  readonly sheet?: (p: Surface, size: Size) => void; readonly picture?: Box | null; readonly lines?: (p: Surface) => void;
}
function zoom(p: Pen, x: number, closer: boolean, onPress: Sets | false) {
  p.rect(x, 2, 26, 21, { fill: "key", onPress }, () => {
    const u = x + 11.5, v = 10.3;
    p.path(`M${u + 4} ${v + 4}l4 3.6`, { stroke: "bright", width: 2.4 });
    p.path(gp.oval([u, v], 5.6), { fill: "#ffffff90", stroke: "bright", width: 1.4 });
    p.path(`M${u - 2.6} ${v}h5.2` + (closer ? `M${u} ${v - 2.6}v5.2` : ""), { stroke: "bright", width: 1.4 });
  });
}
export function plot({ width, height, square, least = smallest, most = biggest, sheet = paper, picture, lines }: Plot, paint?: (p: Pen) => void) {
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
  if (square !== undefined) front.child(canvas(width, scaleHeight, p => {
    const out = roundUp(square * 1.5), into = roundUp(square / 2.5);
    zoom(p, 5, false, out <= most && { square: out });
    zoom(p, width - 31, true, into >= least && { square: into });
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
