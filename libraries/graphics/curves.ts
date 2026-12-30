import { gp, type Pull, type Handler, type Vector2, type Vector3, all, type Picture, type Range, type Step } from "@gemma/core";
import { choice, clamp, filled, grid, loose, plugged, plural } from "@gemma/core/internal.ts";
import { canvas, moved, plate, row, screen } from "@gemma/ui";
import { handle } from "./board.ts";
import { holdsNumbers, kindOf, later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass, shaded } from "./shading.ts";
import { histogram, skyline } from "./tones.ts";

const { abs, max, min } = Math;
const names = ["All", "Red", "Green", "Blue", "Alpha"] as const;
type Name = typeof names[number];
type Key = Lowercase<Name>;
type Line = readonly Vector2[];
const keyOf = (name: Name) => name.toLowerCase() as Key, keys = names.map(keyOf);
const code = (seen: string, light: string) => `input image: texture;
input lines: array<vec2f>;
input knots: array<vec3f>;
fn bent(value: f32, line: i32) -> f32 {
  let part = lines[line];
  let at = saturate(value);
  var a = knots[i32(part.x)];
  var level = a.y;
  for (var i = i32(part.x) + 1; i < i32(part.y); i++) {
    let b = knots[i];
    level = b.y;
    if (at < b.x) {
      let long = b.x - a.x;
      let t = max(0.0, (at - a.x) / long);
      let r = 1.0 - t;
      level = select(r * r * (1.0 + 2.0 * t) * a.y + t * t * (3.0 - 2.0 * t) * b.y + t * r * long * (r * a.z - t * b.z), a.y, at < a.x);
      break;
    }
    a = b;
  }
  return level * max(value, 1.0);
}
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  let seen = ${seen};
  let alpha = bent(c.a, 4);
  return vec4f(${light}(vec3f(bent(bent(seen.r, 1), 0), bent(bent(seen.g, 2), 0), bent(bent(seen.b, 3), 0))) * alpha, alpha);
}`;

const colored = code("displayRGB(c.rgb / max(c.a, 1e-5))", "linearRGB"), counted = (tone: string) => code(`vec3f(${tone})`, "vec3f"), single = { format: "r32f" } as const;

const straight: Line = [[0, 0], [1, 1]], gap = 0.004;
function pointsOf(points: readonly (Vector2 | null)[]): Line {
  const there = points.filter(point => point !== null);
  return there.length ? there.sort((a, b) => a[0] - b[0]) : straight;
}
const plain = (points: Line) => points[0][0] <= 0 && points[points.length - 1][0] >= 1 && points.every(([x, y]) => x === y);

function slopes(points: Line): number[] {
  const runs = points.slice(1).map(([x, y], i) => [x - points[i][0], y - points[i][1]]).map(([w, h]): Vector2 => [w, w ? h / w : 0]);
  if (runs.length < 2) return points.map(() => runs[0]?.[1] ?? 0);
  const end = ([w, d]: Vector2, [v, e]: Vector2) => {
    const slope = w + v ? ((2 * w + v) * d - w * e) / (w + v) : 0;
    return slope * d <= 0 ? 0 : d * e < 0 && abs(slope) > 3 * abs(d) ? 3 * d : slope;
  };
  return points.map((_, i) => {
    if (!i) return end(runs[0], runs[1]);
    if (i === runs.length) return end(runs[i - 1], runs[i - 2]);
    const [w, d] = runs[i - 1], [v, e] = runs[i];
    return d * e > 0 ? 3 * (w + v) / ((2 * v + w) / d + (v + 2 * w) / e) : 0;
  });
}

function sample(points: Line, at: number) {
  const next = points.findIndex(([x]) => x > at);
  if (next < 1) return points[next ? points.length - 1 : 0][1];
  const [[x, y], [z, w]] = points.slice(next - 1, next + 1), long = z - x, t = (at - x) / long, r = 1 - t, [a, b] = slopes(points).slice(next - 1, next + 1);
  return r * r * (1 + 2 * t) * y + t * t * (3 - 2 * t) * w + t * r * long * (r * a - t * b);
}

const rail = 62, seat = 47, graph = { width: 200, height: 5 * seat + 4 }, room = { x: 13, y: 13, w: graph.width - 26, h: graph.height - 26 };
const place = ([x, y]: Vector2): Vector2 => [room.x + room.w * x, room.y + room.h * (1 - y)];
const held = ([x, y]: Vector2) => place([clamp(x), clamp(y)]);
const inks: Record<Key, string> = { all: "hand", red: "x", green: "y", blue: "z", alpha: "bright" };
const trail = (points: Line) => gp.trail(Array.from({ length: 101 }, (_, i) => held([i / 100, sample(points, i / 100)])));
const span = (points: Line, i: number) => [i ? points[i - 1][0] + gap : 0, i < points.length - 1 ? points[i + 1][0] - gap : 1];

function shifted(points: Line, i: number, { dx, dy }: Pull) {
  const [least, most] = span(points, i), [x, y] = points[i];
  return points.with(i, [moved(x, dx, 1 / room.w, { min: least, max: max(least, most) }), moved(y, -dy, 1 / room.h, { min: 0, max: 1, stops: [0, 1] })]);
}

function added(key: Key, points: Line, select: (i: number) => void): Handler {
  return pull => {
    const x = Math.round(1000 * clamp((pull.from.x - room.x) / room.w)) / 1000;
    if (points.some(([other]) => abs(other - x) < gap)) return;
    const i = points.filter(([other]) => other < x).length;
    select(i);
    return { [key]: shifted(points.toSpliced(i, 0, [x, clamp(sample(points, x))]), i, pull) };
  };
}

type Row = {
  /** The picture to change. */
  image: Picture | null;
  /** The curve for all colors together, as points from 0 to 1. */
  all: readonly (Vector2 | null)[] | null;
  /** The curve for red, as points from 0 to 1. */
  red: readonly (Vector2 | null)[] | null;
  /** The curve for green, as points from 0 to 1. */
  green: readonly (Vector2 | null)[] | null;
  /** The curve for blue, as points from 0 to 1. */
  blue: readonly (Vector2 | null)[] | null;
  /** The curve for alpha, as points from 0 to 1. */
  alpha: readonly (Vector2 | null)[] | null;
};

type Result = {
  /** The changed picture. */
  image: Picture | null;
};

export default class Curves {
  static meta = {
    name: "Curves",
    description: "Bend a line to brighten, darken or tint the dark, middle and bright parts of a picture",
    tags: ["rgb curves", "contrast", "s-curve", "brightness", "color correction", "adjustment layer", "tone curve", "grade", "color grading", "red", "green", "blue", "alpha", "channel", "histogram", "photoshop", "solarize", "cross process"],
    accent: "#ffcc77",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round">
      <path d="M2.5 2.5v13h13" stroke-width="1.3" stroke-opacity=".6"/><path d="M4.5 13.5C9 13.5 8.6 4 15 4" stroke-width="1.8"/><circle cx="9.3" cy="8.7" r="1.9" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  channel: Name = "All";
  selected: Range<0> & Step<1> = 1;
  all: readonly Vector2[] = straight;
  red: readonly Vector2[] = straight;
  green: readonly Vector2[] = straight;
  blue: readonly Vector2[] = straight;
  alpha: readonly Vector2[] = straight;

  execute(rows: readonly Row[]): Result[] {
    foreseePass(() => [colored]);
    for (const shape of [{}, single]) foreseePass(() => tonesOf().map(counted), shape);
    return rows.map(given => {
      if (!given.image || !filled(given, ...keys)) return { image: null };
      const { image } = given, curves = keys.map(key => pointsOf(given[key]));
      if (curves.every(plain)) return { image };
      const knots: Vector3[] = [], lines: Vector2[] = [];
      for (const points of curves) {
        const ways = slopes(points);
        lines.push([knots.length, knots.length + points.length]);
        points.forEach(([x, y], i) => knots.push([x, y, ways[i]]));
      }
      const bend = { image, lines, knots };
      return { image: later(image, [image], () => (holdsNumbers(kindOf(image))
        ? shaded(counted(toneOf(image)), bend, curves.slice(1).every(plain) ? single : {}) : pass(colored, bend)).image) };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Curves>(), result = outputs[index]?.image;
    const { channel, selected } = this, { image } = given, key = keyOf(channel), locked = plugged(key), free = loose(key);
    const points = given[key] && pointsOf(given[key]), chosen = points ? min(Math.floor(selected), points.length - 1) : 0;
    const counts = image && histogram(image, holdsNumbers(kindOf(image)) ? "Level" : channel);
    const scope = canvas(graph.width, graph.height, p => {
      p.rect(0, 0, graph.width, graph.height, "glass");
      if (counts) p.path(skyline(counts, room), { fill: inks[key], opacity: 0.3 });
      grid(p, room.x, room.y, room.x + room.w, room.y + room.h, 4);
      for (const other of keys) if (other !== key && given[other])
        p.path(trail(pointsOf(given[other])), { stroke: inks[other], width: 1.2, opacity: 0.42 });
      if (!points) return p.show(null, 0, 0, graph.width, graph.height);
      const line = trail(points);
      p.path(line, { stroke: "#0b1013a0", width: 4 });
      p.path(line, { stroke: inks[key], width: 2, ...!locked && { cursor: "DragCopy", onDrag: added(key, points, i => { this.selected = i; }) } });
      points.forEach((point, i) => {
        const [x, y] = held(point);
        const onDrag: Handler = pull => {
          if (locked) return;
          this.selected = i;
          if (pull.dx || pull.dy) return { [key]: shifted(points, i, pull) };
        };
        const remove = () => {
          if (points.length <= 2) return;
          this.selected = i > chosen ? chosen : max(0, chosen - 1);
          return { [key]: points.toSpliced(i, 1) };
        };
        if (i === chosen) p.circle(x, y, 11, { stroke: "hand", width: 2, opacity: free });
        handle(p, [x, y], { r: 8, hitRadius: 12, onDrag, onRightPress: !locked && remove, opacity: free, dot: i === chosen ? "hand" : "bright" });
      });
    });
    const choices = canvas(rail, graph.height, p => p.show(channel, 0, 0, rail, graph.height,
      { type: choice(...names), onPress: ({ value }) => { this.channel = value; } }));
    keys.forEach((input, i) => choices.ports({ input, at: (2 + (i + 0.5) * seat) / graph.height }));
    const width = rail + graph.width + 7;
    const pair = canvas(width, 30, p => locked ? p.show(points && plural(points.length, "point"), 0, 0, width, 30, { fill: "glass", color: "cable" }) : [0, 1].forEach(axis => {
      const [least, most] = axis || !points ? [0, 1] : span(points, chosen);
      p.show(points?.[chosen][axis], axis * 138, 0, 131, 30, {
        type: `${key}.${chosen}.${axis}`, label: "XY"[axis], unit: "%", min: least, max: max(least, most),
      });
    }));
    return plate(screen(result, { width, height: 156 }).ports({ input: "image", output: "image" }), row(choices, scope), pair);
  }
}
