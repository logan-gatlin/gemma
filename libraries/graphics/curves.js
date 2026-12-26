import { array, choice, clamp, gp, input, instruments, integer, mediaError, output, texture, ui, vector } from "@gemma/core";
import { pin } from "./board.ts";
import { holdsNumbers, toneOf } from "./pass.ts";
import { pass, shaded } from "./shading.ts";
import { histogram, skyline } from "./tones.js";

const { abs, hypot, max, min } = Math;
const names = ["All", "Red", "Green", "Blue", "Alpha"], keys = names.map(name => name.toLowerCase());
const code = (seen, light) => `fn bent(value: f32, line: i32) -> f32 {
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

const colored = code("displayRGB(c.rgb / max(c.a, 1e-5))", "linearRGB");

const straight = [[0, 0], [1, 1]], gap = 0.004;
const pointsOf = points => points.length ? points.toSorted((a, b) => a[0] - b[0]) : straight;
const plain = points => points[0][0] <= 0 && points.at(-1)[0] >= 1 && points.every(([x, y]) => x === y);

function slopes(points) {
  const runs = points.slice(1).map(([x, y], i) => [x - points[i][0], y - points[i][1]]).map(([w, h]) => [w, w ? h / w : 0]);
  if (runs.length < 2) return points.map(() => runs[0]?.[1] ?? 0);
  const end = ([w, d], [v, e]) => {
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

function sample(points, at) {
  const next = points.findIndex(([x]) => x > at);
  if (next < 1) return points.at(next)[1];
  const [[x, y], [z, w]] = points.slice(next - 1, next + 1), long = z - x, t = (at - x) / long, r = 1 - t, [a, b] = slopes(points).slice(next - 1, next + 1);
  return r * r * (1 + 2 * t) * y + t * t * (3 - 2 * t) * w + t * r * long * (r * a - t * b);
}

const rail = 62, seat = instruments.jack, graph = { width: 200, height: 5 * seat + 4 }, room = { x: 13, y: 13, w: graph.width - 26, h: graph.height - 26 };
const place = ([x, y]) => [room.x + room.w * x, room.y + room.h * (1 - y)], bead = 6;
const held = ([x, y]) => place([clamp(x), clamp(y)]);
const inks = { all: instruments.amber, red: instruments.axisGlow[0], green: instruments.axisGlow[1], blue: instruments.axisGlow[2], alpha: instruments.ivory };
const trail = points => gp.trail(Array.from({ length: 101 }, (_, i) => held([i / 100, sample(points, i / 100)])));
const shown = ({ channel }) => channel.toLowerCase();
const span = (points, i) => [i ? points[i - 1][0] + gap : 0, i < points.length - 1 ? points[i + 1][0] - gap : 1];

function moved(points, i, { dx, dy, moved }) {
  const [least, most] = span(points, i), [x, y] = points[i];
  return points.with(i, [moved(x, dx, 1 / room.w, { min: least, max: max(least, most) }), moved(y, -dy, 1 / room.h, { min: 0, max: 1, stops: [0, 1] })]);
}

function beads(points) {
  const places = [], pitch = 9;
  let [a, b] = held([0, sample(points, 0)]), ahead = pitch / 2;
  for (let i = 1; i <= 200; i++) {
    const [c, d] = held([i / 200, sample(points, i / 200)]), length = hypot(c - a, d - b);
    for (; ahead <= length; ahead += pitch) places.push((i - 1 + ahead / length) / 200);
    ahead -= length;
    [a, b] = [c, d];
  }
  return places;
}

export default {
  name: "Curves",
  description: "Bend a line to brighten, darken or tint the dark, middle and bright parts of a picture",
  tags: ["rgb curves", "contrast", "s-curve", "brightness", "color correction", "adjustment layer", "tone curve", "grade", "color grading", "red", "green", "blue", "alpha", "channel", "histogram", "photoshop", "solarize", "cross process"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round">
    <path d="M2.5 2.5v13h13" stroke-width="1.3" stroke-opacity=".6"/><path d="M4.5 13.5C9 13.5 8.6 4 15 4" stroke-width="1.8"/><circle cx="9.3" cy="8.7" r="1.9" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to change."),
    ...Object.fromEntries(keys.map(key =>
      [key, input(array(vector(2)), straight, `The curve for ${key === "all" ? "all colors together" : key}, as points from 0 to 1.`)])),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  config: { channel: "All", selected: 1 },
  view: ["channel", "selected"],
  validate: { channel: choice(...names), selected: integer({ min: 0 }) },
  execute({ inputs: { image, ...given } }) {
    if (!image || keys.some(key => !given[key])) return null;
    const curves = keys.map(key => pointsOf(given[key]));
    if (curves.every(plain)) return { image };
    const knots = [], lines = [];
    for (const points of curves) {
      const ways = slopes(points);
      lines.push([knots.length, knots.length + points.length]);
      points.forEach(([x, y], i) => knots.push([x, y, ways[i]]));
    }
    const bend = { size: image, inputs: { image, lines, knots } };
    if (!holdsNumbers(image.texture.format)) return { image: pass({ ...bend, code: colored }) };
    return { image: shaded({ ...bend, code: code(`vec3f(${toneOf(image)})`, "vec3f"), ...curves.slice(1).every(plain) && { format: "r32f" } }).image };
  },
  actions: {
    pull({ start, data: { i }, ...hand }) {
      const key = shown(start);
      return { selected: i, ...(hand.dx || hand.dy) && { [key]: moved(start[key], i, hand) } };
    },
    add({ start, data: { at }, from, settled, ...hand }) {
      const key = shown(start), points = start[key], x = settled(clamp(at + (from.x - bead) / room.w), 0.001);
      if (points.some(([other]) => abs(other - x) < gap)) return {};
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
    const curves = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)]).filter(([, points]) => points).map(([key, points]) => [key, pointsOf(points)]));
    const points = curves[key], chosen = points && min(config.selected, points.length - 1), pins = points?.map(held) ?? [];
    const counts = image && mediaError(image) === null ? histogram(image, holdsNumbers(image.texture.format) ? "Level" : config.channel) : null;
    const scope = instruments.face(graph.width, graph.height, p => {
      p.well(0, 0, graph.width, graph.height);
      if (counts) p.draw.path(skyline(counts, room), { fill: instruments.tint(inks[key], -0.35) + "70" });
      p.graticule(room.x, room.y, room.x + room.w, room.y + room.h, 4, 4);
      for (const [other, line] of Object.entries(curves)) if (other !== key) p.path(trail(line), inks[other] + "60", 1.2);
      if (!points) return p.note("—");
      p.guide(trail(points), inks[key], 2);
      pins.forEach((at, i) => pin(p, at, { locked, dot: i === chosen ? instruments.amber : instruments.ivory }));
      p.draw.circle(...pins[chosen], 9.5, { stroke: locked ? instruments.mint : instruments.amber, strokeWidth: 1.8 });
    });
    if (locked) scope.locked();
    else scope.children(beads(points).map(at => instruments.grip(held([at, sample(points, at)]), "add", { at }, 2 * bead).cursor("DragCopy")))
      .children(pins.map((at, i) => instruments.grip(at, "pull", { i }).onRightPress(ui.action("remove", { i }))));
    const field = axis => {
      const [least, most] = axis || !points ? [0, 1] : span(points, chosen);
      return ui.number(key, { path: [chosen ?? 0, axis], from: points?.[chosen][axis], label: "XY"[axis], min: least, max: max(least, most), format: "percentage" });
    };
    const choice = ui.select("channel", { options: names, width: rail, pitch: seat });
    return [
      ui.ports(instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ui.row([
        keys.reduce((part, input, i) => ui.ports(part, { input, at: (2 + (i + 0.5) * seat) / graph.height }), choice),
        ui.fixed(graph.width, graph.height, scope),
      ], { gap: "tight" }),
      ui.row([field(0), field(1)], { gap: "joined" }),
    ];
  },
};
