import { dense, type Color, type Gappy, type Vector2 } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { gathered, mapped, type Drawing, type Gradient, type Layer, type Paint } from "./drawing.ts";
import type { Path } from "./knots.ts";
import { between, match } from "./morphing.ts";
import { together } from "./outlines.ts";
import type { Piece } from "./pieces.ts";
import { colorAt } from "./stops.ts";

type Shape = Path | Drawing | readonly Piece[];
type Stroke = NonNullable<Layer["stroke"]>;
interface Sheet { layer: Layer; path: Path; id: string }
interface Artwork { path: Path; drawing?: Drawing; sheets: Sheet[] }
const empty: Path = { contours: [] };

function clean(path: Gappy<Path>): Path {
  const good = (c: typeof path.contours[number]) => !!c?.knots.length;
  return dense(path.contours.every(good) ? path : { contours: path.contours.filter(good) });
}

function picture(value: Gappy<Drawing>): Drawing {
  const layers: Layer[] = [];
  for (const layer of value.layers) {
    if (!layer?.path) continue;
    const path = "contours" in layer.path ? clean(layer.path) : layer.path.flatMap(part => {
      if (!part?.path) return [];
      const path = clean(part.path);
      return path.contours.length ? [path === part.path ? part : { ...part, path }] : [];
    });
    if (!("contours" in path ? path.contours.length : path.length)) continue;
    layers.push(dense(path === layer.path ? layer : { ...layer, path }));
  }
  return layers.length === value.layers.length && layers.every((layer, i) => layer === value.layers[i]) ? value as Drawing : { layers };
}

export const artwork = memo((value: Gappy<Shape>): Artwork => {
  if ("contours" in value) {
    const path = clean(value);
    return { path, sheets: [{ id: "0", layer: { path, fill: [0, 0, 0, 1] }, path }] };
  }
  const sheets: Sheet[] = [];
  function add(drawing: Drawing, key = "") {
    drawing.layers.forEach((layer, i) => sheets.push({ layer, path: gathered(layer.path), id: key + i }));
  }
  if ("layers" in value) add(picture(value));
  else for (const piece of value) if (piece) {
    const [x, y] = piece.position;
    add(mapped(picture(piece.drawing), [1, 0, 0, 1, x, y]), piece.id + "/");
  }
  return { path: together(sheets.map(sheet => sheet.path)), drawing: { layers: sheets.map(sheet => sheet.layer) }, sheets };
});

const blend = (a: number, b: number, t: number) => a + (b - a) * t;
const location = (a: Vector2, b: Vector2, t: number): Vector2 => [blend(a[0], b[0], t), blend(a[1], b[1], t)];
const color = (a: Color, b: Color, t: number): Color => [blend(a[0], b[0], t), blend(a[1], b[1], t), blend(a[2], b[2], t), blend(a[3], b[3], t)];
const clear = ([r, g, b]: Color): Color => [r, g, b, 0];
const gradient = (paint?: Paint): paint is Gradient => !!paint && "gradient" in paint;

function paint(a: Paint | undefined, b: Paint | undefined, t: number): Paint | undefined {
  if (!gradient(a) && !gradient(b)) return a || b ? color(a ?? clear(b!), b ?? clear(a!), t) : undefined;
  const start = gradient(a) ? a : b as Gradient, end = gradient(b) ? b : start;
  const stops = new Set([...start.stops, ...end.stops].map(stop => stop[0]));
  const at = (p: Paint | undefined, other: Gradient, n: number) => gradient(p) ? colorAt(p.stops, n) : p ?? clear(colorAt(other.stops, n));
  return {
    gradient: (t < 0.5 ? start : end).gradient,
    from: location(start.from, end.from, t), to: location(start.to, end.to, t),
    stops: [...stops].sort((l, r) => l - r).map(n => [n, ...color(at(a, end, n), at(b, start, n), t)]),
  };
}

function stroke(a: Stroke | undefined, b: Stroke | undefined, t: number): Stroke | undefined {
  if (!a && !b) return;
  const start = a ?? b!, end = b ?? start, base = t < 0.5 ? start : end;
  return {
    ...base, width: blend(a?.width ?? 0, b?.width ?? 0, t), paint: paint(start.paint, end.paint, t)!,
    offset: blend(start.offset, end.offset, t),
    dash: start.dash.length === end.dash.length ? start.dash.map((n, i) => blend(n, end.dash[i], t)) : base.dash,
  };
}

type Change = ReturnType<typeof match> & { from?: Sheet; to?: Sheet; id: string };
export interface Prepared { layers: Change[]; held?: string; grip?: Change["grip"] }

export function prepare(a: Artwork, b: Artwork, first: number, last: number | null, previous?: Prepared): Prepared {
  const free = new Set(b.sheets), known = new Map(b.sheets.map(sheet => [sheet.id, sheet]));
  const paired = a.sheets.map(from => {
    const to = known.get(from.id);
    if (to) free.delete(to);
    return { from, to };
  });
  const earlier = new Map(previous?.layers.map(layer => [layer.id, layer]));
  const list: { from?: Sheet; to?: Sheet }[] = paired;
  for (const pair of list) if (!pair.to && free.size) {
    pair.to = free.values().next().value!;
    free.delete(pair.to);
  }
  for (const to of free) list.push({ to });
  const wanted = list.some(({ from }) => from?.id === previous?.held) ? previous?.held : undefined;
  const result: Prepared = { layers: [] };
  for (const { from, to } of list) {
    const id = from?.id ?? to!.id, manual = !result.grip && (!wanted || wanted === id);
    const prior = earlier.get(id);
    const kept = prior?.to?.id === to?.id ? prior?.pairs : undefined;
    const change = match(from?.path ?? empty, to?.path ?? empty, manual ? first : 0, manual ? last : null, kept);
    if (manual && change.grip) result.held = id, result.grip = change.grip;
    result.layers.push({ ...change, from, to, id });
  }
  return result;
}

export function morph(a: Artwork, b: Artwork, prepared: Prepared, t: number): Drawing | Path {
  if (!a.drawing && !b.drawing) return between(prepared.layers[0].pairs, t);
  if (t === 0 && a.drawing) return a.drawing;
  if (t === 1 && b.drawing) return b.drawing;
  const layers: Layer[] = [];
  for (const { from, to, pairs } of prepared.layers) {
    const path = between(pairs, t);
    if (!path.contours.length) continue;
    const start = a.drawing ? from?.layer : to?.layer, end = b.drawing ? to?.layer : from?.layer;
    const fill = paint(start?.fill, end?.fill, t), pen = stroke(start?.stroke, end?.stroke, t);
    layers.push({ path, ...fill && { fill }, ...pen && { stroke: pen } });
  }
  return { layers };
}
