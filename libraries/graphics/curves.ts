import { array, choice, gp, input, instruments, node, output, texture, ui, vector, type Hand, type Vector2, type Vector3, setting, number } from "@gemma/core";
import { clamp, filled } from "@gemma/core/internal.ts";
import { pin } from "./board.ts";
import { holdsNumbers, kindOf, later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass, shaded } from "./shading.ts";
import { histogram, skyline } from "./tones.ts";

const { abs, hypot, max, min } = Math;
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

const rail = 62, seat = instruments.jack, graph = { width: 200, height: 5 * seat + 4 }, room = { x: 13, y: 13, w: graph.width - 26, h: graph.height - 26 };
const place = ([x, y]: Vector2): Vector2 => [room.x + room.w * x, room.y + room.h * (1 - y)], bead = 6;
const held = ([x, y]: Vector2) => place([clamp(x), clamp(y)]);
const inks: Record<Key, string> = { all: instruments.amber, red: instruments.axisGlow[0], green: instruments.axisGlow[1], blue: instruments.axisGlow[2], alpha: instruments.ivory };
const trail = (points: Line) => gp.trail(Array.from({ length: 101 }, (_, i) => held([i / 100, sample(points, i / 100)])));
const shown = ({ channel }: { readonly channel: Name }) => keyOf(channel);
const span = (points: Line, i: number) => [i ? points[i - 1][0] + gap : 0, i < points.length - 1 ? points[i + 1][0] - gap : 1];

function moved(points: Line, i: number, { dx, dy, moved }: Pick<Hand, "dx" | "dy" | "moved">) {
  const [least, most] = span(points, i), [x, y] = points[i];
  return points.with(i, [moved(x, dx, 1 / room.w, { min: least, max: max(least, most) }), moved(y, -dy, 1 / room.h, { min: 0, max: 1, stops: [0, 1] })]);
}

function beads(points: Line) {
  const places: number[] = [], pitch = 9;
  let [a, b] = held([0, sample(points, 0)]), ahead = pitch / 2;
  for (let i = 1; i <= 200; i++) {
    const [c, d] = held([i / 200, sample(points, i / 200)]), length = hypot(c - a, d - b);
    for (; ahead <= length; ahead += pitch) places.push((i - 1 + ahead / length) / 200);
    ahead -= length;
    [a, b] = [c, d];
  }
  return places;
}

const curved = (what: string) => input(array(vector(2)), straight, `The curve for ${what}, as points from 0 to 1.`);

export default node({
  name: "Curves",
  description: "Bend a line to brighten, darken or tint the dark, middle and bright parts of a picture",
  tags: ["rgb curves", "contrast", "s-curve", "brightness", "color correction", "adjustment layer", "tone curve", "grade", "color grading", "red", "green", "blue", "alpha", "channel", "histogram", "photoshop", "solarize", "cross process"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round">
    <path d="M2.5 2.5v13h13" stroke-width="1.3" stroke-opacity=".6"/><path d="M4.5 13.5C9 13.5 8.6 4 15 4" stroke-width="1.8"/><circle cx="9.3" cy="8.7" r="1.9" fill="currentColor" stroke="none"/>
  </svg>`,
  settings: { channel: setting(choice(...names), "All"), selected: setting(number({ min: 0, step: 1 }), 1) },
  inputs: {
    image: input(texture(), null, "The picture to change."),
    all: curved("all colors together"),
    red: curved("red"),
    green: curved("green"),
    blue: curved("blue"),
    alpha: curved("alpha"),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  types: {} as { data: { pull: { readonly i: number }; add: { readonly at: number }; remove: { readonly i: number } } },
  execute(given) {
    foreseePass(() => [colored]);
    for (const shape of [{}, single]) foreseePass(() => tonesOf().map(counted), shape);
    if (!filled(given, "image", ...keys)) return null;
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
  },
  actions: {
    pull({ start, data: { i }, ...hand }) {
      const key = shown(start), points = start[key] && pointsOf(start[key]);
      return points ? { selected: i, ...hand.dx || hand.dy ? { [key]: moved(points, i, hand) } : {} } : {};
    },
    add({ start, data: { at }, from, settled, ...hand }) {
      const key = shown(start), points = start[key] && pointsOf(start[key]), x = settled(clamp(at + (from.x - bead) / room.w), 0.001);
      if (!points || points.some(([other]) => abs(other - x) < gap)) return {};
      const next = points.findIndex(([other]) => other > x), i = next < 0 ? points.length : next;
      return { selected: i, [key]: moved(points.toSpliced(i, 0, [x, settled(clamp(sample(points, x)), 0.001)]), i, hand) };
    },
    remove({ config, data: { i } }) {
      const key = shown(config), { selected } = config;
      return config[key].length <= 2 ? {} : { [key]: config[key].toSpliced(i, 1), selected: i > selected ? selected : max(0, selected - 1) };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, image = ports.image.value, key = shown(config), locked = ports[key].connected;
    const curves = new Map(keys.flatMap(key => {
      const line = instruments.sample(context, key);
      return line ? [[key, pointsOf(line)] as const] : [];
    }));
    const points = curves.get(key), chosen = points ? min(Math.floor(config.selected), points.length - 1) : 0, pins = points?.map(held) ?? [];
    const counts = image && instruments.faultOf(image) === null ? histogram(image, holdsNumbers(kindOf(image)) ? "Level" : config.channel) : null;
    const scope = instruments.face(graph.width, graph.height, p => {
      p.well(0, 0, graph.width, graph.height);
      if (counts) p.draw.path(skyline(counts, room), { fill: instruments.tint(inks[key], -0.35) + "70" });
      p.graticule(room.x, room.y, room.x + room.w, room.y + room.h, 4, 4);
      for (const [other, line] of curves) if (other !== key) p.path(trail(line), inks[other] + "60", 1.2);
      if (!points) return p.note("—");
      p.guide(trail(points), inks[key], 2);
      pins.forEach((at, i) => pin(p, at, { locked, dot: i === chosen ? instruments.amber : instruments.ivory }));
      p.draw.circle(...pins[chosen], 9.5, { stroke: locked ? instruments.mint : instruments.amber, strokeWidth: 1.8 });
    });
    if (locked || !points) scope.locked();
    else scope.children(beads(points).map(at => instruments.grip(held([at, sample(points, at)]), "add", { at }, 2 * bead).cursor("DragCopy")))
      .children(pins.map((at, i) => instruments.grip(at, "pull", { i }).onRightPress(ui.action("remove", { i }))));
    const field = (axis: 0 | 1) => {
      const [least, most] = axis || !points ? [0, 1] : span(points, chosen);
      return ui.number(key, { path: [chosen, axis], from: points?.[chosen][axis], label: "XY"[axis], min: least, max: max(least, most), format: "percentage" });
    };
    const choice = ui.select("channel", { width: rail, pitch: seat });
    return [
      ui.ports(instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ui.row([
        keys.reduce((part, input, i) => ui.ports(part, { input, at: (2 + (i + 0.5) * seat) / graph.height }), choice),
        ui.fixed(graph.width, graph.height, scope),
      ], { gap: "tight" }),
      ui.row([field(0), field(1)], { gap: "joined" }),
    ];
  },
});
