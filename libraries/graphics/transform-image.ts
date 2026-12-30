import { all, gp, transforms, type Picture, type Handler, type Transform, type Vector2 } from "@gemma/core";
import { number, plugged, spaces, vectors } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, words } from "@gemma/ui";
import { clip, handle } from "./board.ts";
import { face } from "./pins.ts";
import { grip, guide } from "./ring.ts";
import { resample, resampling, taps, type Edges } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const code = (edges: Edges) => `input image: texture;
input across: vec3f;
input down: vec3f;
input reach: vec2f;
` + taps(edges) + `fn draw(at: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(image));
  let place = vec2f(dot(across, vec3f(at, 1)), dot(down, vec3f(at, 1)));
  let slope = vec2f(length(across.xy), length(down.xy));
  let cover = ${edges === "Clear" ? "saturate(place / slope + 0.5) - saturate((place - vec2f(size)) / slope + 0.5)" : "vec2f(1)"};
  if (cover.x * cover.y <= 0.0) { return vec4f(0); }
  return cover.x * cover.y * taps(place, reach);
}`;
const nothing = "fn draw(at: vec2f) -> vec4f { return vec4f(0); }";
const still = spaces.identity(2);
const { atan2, cos, floor, hypot, log2, max, PI, round, sin } = Math, { minus, plus } = vectors;

function place(image: Picture, through: Transform<2>, edges: Edges) {
  const { width, height } = image, back = transforms.inverse(through), size = [width, height];
  if (!back || ![back.x, back.y, back.origin].flat().every(Number.isFinite)) return pass(nothing, { size }).image;
  const halved = [through.x, through.y].map(axis => max(0, -log2(hypot(...axis))));
  const small = size.map((n, i) => max(1, round(n / 2 ** floor(halved[i]))));
  const [across, down] = small.map((length, i) => {
    const by = (i ? -1 : 1) * length / size[i], line = [by * back.x[i], -by * back.y[i]];
    const start = by * back.origin[i] - (line[0] * width + line[1] * height) / 2 + length / 2;
    return [...line, edges === "Repeated" || edges === "Mirrored" ? start % (2 * length) : start];
  });
  const copy = small.some((length, i) => length < size[i]) ? resample(image, small, { filter: "tent" }) : image;
  return pass(code(edges), { size, image: copy, across, down, reach: halved.map(n => 2 ** (n % 1)) }).image;
}

const ring = 34, near = ring + 20, inside = (at: Vector2) => gp.within(at, face, 15);
const flipped = ({ x, y }: Transform<2>) => x[0] * y[1] < x[1] * y[0];
const angleOf = (through: Transform<2>) => (flipped(through) ? atan2(-through.y[0], through.y[1]) : atan2(through.x[1], through.x[0])) * 180 / PI;
const tidy = (n: number) => Number(n.toFixed(6)) || 0;
const tidied = ([x, y]: Vector2): Vector2 => [tidy(x), tidy(y)];
const shaped = (through: Transform<2>, by: (axis: Vector2) => Vector2) => ({ ...through, x: tidied(by(through.x)), y: tidied(by(through.y)) });

function rotated(through: Transform<2>, angle: number) {
  const by = transforms.from({ rotation: angle - angleOf(through) });
  return shaped(through, axis => spaces.direction(by, axis));
}
const grown = (through: Transform<2>, by: number) => shaped(through, ([x, y]) => [x * by, y * by]);

type Row = {
  /** The picture to move. */
  image: Picture | null;
  /** How far to move, turn and scale it. */
  transform: Transform<2> | null;
};

type Result = {
  /** The moved picture, in the same frame. */
  image: Picture | null;
};

export default class TransformImage {
  static meta = {
    name: "Transform Image",
    description: "Move, turn and scale a picture inside its frame",
    tags: ["place", "offset", "move", "translate", "position", "pan", "rotate", "straighten", "zoom", "scale", "tile", "repeat", "mirror", "flip", "wrap", "extend", "motion tile", "free transform", "turn", "spin"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 5V2H5M13 2H16V5M16 13V16H13M5 16H2V13"/><path d="m9.6 4.6 3.8 5-5 3.8-3.8-5Z" fill="currentColor" fill-opacity=".35"/>
    </svg>`,
  };
  transform: Transform<2> = still;
  edges: "Clear" | "Held" | "Repeated" | "Mirrored" = "Clear";

  execute(given: readonly Row[]): Result[] {
    const { edges } = this;
    if (given.length) foreseePass(() => [nothing, code(edges), resampling("tent")]);
    return given.map(({ image, transform: through }) => {
      if (!image || !through) return { image: null };
      const same = (["x", "y", "origin"] as const).every(key => `${through[key]}` === `${still[key]}`);
      return { image: same ? image : place(image, through, edges) };
    });
  }

  display({ transform: through }: Row) {
    const { outputs, index } = all<TransformImage>(), { image } = outputs[index] ?? {};
    const locked = plugged("transform"), rotation = through ? angleOf(through) : 0, scale = through ? hypot(...through.x) : 0;
    const panel = canvas(face.width, face.height, p => {
      p.rect(0, 0, face.width, face.height, "glass");
      const frame = p.show(image, 26, 26, face.width - 52, face.height - 52);
      if (!image || !through) return;
      const at = (point: Vector2) => frame.at(spaces.point(through, point)), origin = at([0, 0]), middle = inside(origin), unit = 1 / frame.scale;
      const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => at([x * image.width / 2, y * image.height / 2]));
      const pins = corners.map(corner => {
        const away = minus(corner, origin);
        return inside(plus(middle, away, max(1, near / (hypot(...away) || 1))));
      });
      const tiny = hypot(...minus(corners[0], origin)) < 24;
      const [x, y] = middle, on = (a: number, r = ring): Vector2 => [x + r * cos(a), y - r * sin(a)];
      const angle = [0, 180, 90, -90].map(n => (rotation + n) * PI / 180).find(a => hypot(...minus(inside(on(a)), middle)) > ring - 1)!;
      const knob = inside(on(angle)), [u, v] = minus(knob, middle), rail = locked ? "cable" : "bright";
      const move: Handler = ({ dx, dy }) => ({ transform: { ...through, origin: [moved(through.origin[0], dx, unit, { stops: [0] }), moved(through.origin[1], -dy, unit, { stops: [0] })] } });
      const turn: Handler = ({ dx, dy }) => {
        if (!dx && !dy) return { transform: through };
        const by = atan2(-v - dy, u + dx) - atan2(-v, u);
        return { transform: rotated(through, moved(rotation, by * 180 / PI, 1, { stops: 45 })) };
      };
      p.rect(...frame.box, { stroke: "bright", width: 1.3 });
      p.rect(4, 4, face.width - 8, face.height - 8, { cursor: "grab", onDrag: move }, () => {
        if (!tiny) for (const edge of clip([...corners, corners[0]], face)) guide(p, gp.trail(edge), locked);
        const dial = gp.oval(middle, ring) + gp.trail([tiny ? on(angle, hypot(...minus(corners[0], origin)) + 3) : middle, knob]);
        p.path(dial, { stroke: "#0b1013a0", width: 3.5 });
        p.path(dial, { stroke: rail, width: 1.5 });
        pins.forEach((pin, i) => {
          const [a, b] = minus(pin, middle), reach = hypot(a, b);
          if (reach < 20 || hypot(...minus(pin, knob)) < 18) return;
          if (hypot(...minus(corners[i], origin)) < near) p.path([pin, corners[i]], { stroke: rail, opacity: 0.65 });
          grip(p, pin, "transform", ({ dx, dy }) => ({ transform: scale && (dx || dy)
            ? grown(through, moved(scale, (dx * a + dy * b) / reach, scale / reach, { stops: [1], min: 0.01 }) / scale) : through }));
        });
        if (!tiny) grip(p, middle, "transform", move, true);
        p.path(`M${gp.point(on(angle + 0.65))}A${ring} ${ring} 0 0 1 ${gp.point(on(angle - 0.65))}`, { stroke: locked ? "cable" : "fault", width: 2.5 });
        handle(p, knob, { port: "transform", r: 8, hitRadius: 13, dot: "fault", onDrag: turn });
      });
    });
    const measures = canvas(face.width, 30, p => {
      const angle = through ? round(rotation * 100) / 100 : null;
      const sizes = through && [scale * (flipped(through) ? -1 : 1), hypot(...through.y)].map(n => round(n * 10000) / 10000);
      const read = { fill: "glass", color: "cable" };
      p.show(angle, 0, 0, 130, 30, through && !locked ? { type: number({ unit: "°", step: 1 }), id: "angle", onPress: ({ value }) => ({ transform: rotated(through, value) }) } : { ...read, unit: "°" });
      if (through && sizes && sizes[0] !== sizes[1]) {
        p.show(sizes.map(n => words(n, "%")).join(" × "), 136, 0, 130, 30, { ...read, color: locked ? "cable" : "hand" });
      } else p.show(sizes?.[0], 136, 0, 130, 30, through && !locked && scale ? {
        type: number({ unit: "%", min: 0.01 }), id: "scale", onPress: ({ value }) => ({ transform: grown(through, value / scale) }),
      } : { ...read, unit: "%" });
    });
    return plate(panel.ports({ input: "image", output: "image" }), field("transform.origin", { label: "", unit: "px", step: 1 }), measures, field("edges", { label: "" }));
  }
}
