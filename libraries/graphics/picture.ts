import { array, number, struct, texture, vector, type Gappy, type Size, type Vector2, type Vector4 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { channel, drawing, layerOf, lookOf, stacked, type Drawing, type Gradient, type Layer } from "./drawing.ts";
import { flatten } from "./knots.ts";
import { fromRecord, take } from "./pass.ts";
import { Edges, scan } from "./raster.ts";
import { colorAt, type Stop } from "./stops.ts";
import { dash, rings } from "./stroke.ts";

interface Options extends Size { readonly scale?: number; readonly center?: Vector2 }
type View = Required<Options>;
type Wash = Omit<Gradient, "stops"> & { readonly stops: readonly Stop[] };
type Ink = ReturnType<typeof gradient>;
const { sqrt } = Math;
const tolerance = 0.05;
const maxSide = 32768, maxPixels = 2 ** 29;
const tones = 1024, last = tones - 1;

function wash(out: Uint8Array, o: number, end: number, r: number, g: number, b: number, alpha: number) {
  for (; o < end; o += 4) {
    const below = out[o + 3];
    let part = alpha;
    if (below < 255) {
      const sum = alpha + below / 255 * (1 - alpha), opacity = (255 * sum + 0.5) | 0;
      if (!opacity) continue;
      part = below ? alpha / sum : 1;
      out[o + 3] = opacity;
    }
    out[o] += (r - out[o]) * part + 0.5;
    out[o + 1] += (g - out[o + 1]) * part + 0.5;
    out[o + 2] += (b - out[o + 2]) * part + 0.5;
  }
}

function gradient({ gradient, from, to, stops }: Wash, { width, height, scale, center }: View) {
  const place = ([x, y]: Vector2) => [(x - center[0]) * scale + width / 2 - 0.5, height / 2 - 0.5 - (y - center[1]) * scale];
  const [x, y] = place(from), [x1, y1] = place(to), dx = x1 - x, dy = y1 - y, square = dx * dx + dy * dy;
  const colors = new Float64Array(4 * tones), words = new Uint32Array(tones), bytes = new Uint8Array(words.buffer);
  for (let i = 0; i < tones; i++) {
    const color = colorAt(stops, square ? i / last : 1);
    color.forEach((n, c) => { colors[4 * i + c] = c < 3 ? channel(n) : clamp(n); });
    if (channel(color[3])) color.forEach((n, c) => { bytes[4 * i + c] = channel(n); });
  }
  return {
    colors, words, x, y, round: gradient === "Radial", ray: square ? last / sqrt(square) : 0,
    dx: square ? dx * last / square : 0, dy: square ? dy * last / square : 0,
    opaque: stops.length > 0 && stops.every(stop => stop[4] >= 1),
  };
}

function shade(out: Uint8Array, words: Uint32Array, at: number, from: number, to: number, y: number, share: number, ink: Ink) {
  const { colors, words: whole, round, ray, dx, dy, opaque } = ink, px = ink.x, py = y - ink.y;
  for (let x = from; x < to; x++, at++) {
    const place = 0.5 + (round ? ray * sqrt((x - px) * (x - px) + py * py) : (x - px) * dx + py * dy);
    const k = place >= last ? last : place > 0 ? place | 0 : 0;
    if (share === 1 && (opaque || !words[at])) words[at] = whole[k];
    else wash(out, 4 * at, 4 * at + 4, colors[4 * k], colors[4 * k + 1], colors[4 * k + 2], colors[4 * k + 3] * share);
  }
}

function cover(out: Uint8Array, words: Uint32Array, edges: Edges, view: View, paint: Vector4 | Wash) {
  const { width, height } = view;
  if ("gradient" in paint) {
    const ink = gradient(paint, view);
    return scan(edges, width, height, (y, from, to, share) => shade(out, words, y * width + from, from, to, y, share, ink));
  }
  const [r, g, b] = paint.map(channel), alpha = clamp(paint[3]);
  const word = new Uint32Array(new Uint8Array([r, g, b, 255]).buffer)[0];
  scan(edges, width, height, (y, from, to, share) => {
    const at = y * width;
    if (alpha * share === 1) words.fill(word, at + from, at + to);
    else wash(out, 4 * (at + from), 4 * (at + to), r, g, b, alpha * share);
  });
}

function checked({ width, height, scale = 1, center = [0, 0] }: Options): View {
  if (![width, height].every(n => Number.isInteger(n) && n > 0)) throw RangeError(`Expected whole pixels, got ${width} × ${height}`);
  if (width > maxSide || height > maxSide || width * height > maxPixels)
    throw `An image of ${width} × ${height} pixels is too large. The limit is ${Math.floor(maxPixels / 1e6)} million pixels and ${maxSide} on a side.`;
  if (!(scale > 0)) throw RangeError(`Expected a scale above zero, got ${scale}`);
  return { width, height, scale, center };
}

export function pixels(drawings: Gappy<readonly Drawing[]>, options: Options) {
  const view = checked(options), { width, height, scale, center } = view;
  const out = new Uint8Array(4 * width * height), words = new Uint32Array(out.buffer);
  const x = width / 2 - scale * center[0], y = height / 2 + scale * center[1];
  for (const layer of stacked(drawings.map(drawing => drawing?.layers))) {
    const made = layerOf(layer as Layer), { path } = made, { fill, stroke } = lookOf(made);
    if (fill) {
      const edges = new Edges(height);
      for (const { closed, points } of flatten(path, tolerance / scale)) if (closed) edges.ring(points, scale, x, y);
      cover(out, words, edges, view, fill);
    }
    if (stroke && stroke.width > 0) {
      const edges = new Edges(height);
      for (const contour of dash(path, stroke.dash, stroke.offset).contours)
        for (const ring of rings(contour, stroke, tolerance / scale)) edges.ring(ring, scale, x, y);
      cover(out, words, edges, view, stroke.paint);
    }
  }
  return out;
}

const painting = struct({ art: array(drawing()), view: struct({ width: number(), height: number(), scale: number(), center: vector(2) }) });
export function paint(drawings: Gappy<readonly Drawing[]>, options: Options) {
  const { art, view } = take(painting, { art: drawings, view: checked(options) }, "paint");
  return fromRecord(texture(), { width: view.width, height: view.height, data: () => pixels(art, view) });
}
