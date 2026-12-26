import { choice, color, filled, gp, input, instruments, node, number, output, texture, ui, variadic, vector, vectors, type Hand, type Numbers, type Table, type Vector2 } from "@gemma/core";
import { pin } from "./board.ts";
import { pass, type Inputs } from "./shading.ts";
import { pixels, sizeField, sizePort } from "./size.ts";
import { drop, fresh, grabbed, ink, inked, ramp, ramped, stopsRule } from "./stops.ts";

type Shape = typeof shapes[number];
interface Laid { readonly position: Vector2; readonly rotation: number; readonly scale: number }

const { abs, atan2, cos, max, min, PI, sin } = Math, { minus, plus, times } = vectors, degrees = 180 / PI;
const shapes = ["Linear", "Radial", "Angular", "Corners"] as const, corners = ["Top left", "Top right", "Bottom right", "Bottom left"];

const along = {
  Linear: "0.5 + dot(p, way) / long",
  Radial: "length(p) / long",
  Angular: "fract(atan2(dot(p, vec2f(-way.y, way.x)), dot(p, way)) / 6.2831853)",
};
const code = (shape: Shape, count: number) => shape === "Corners" ? ink + `fn draw(at: vec2f) -> vec4f {
  let part = at / size;
  return ink(mix(mix(colorOf(0), colorOf(1), part.x), mix(colorOf(3), colorOf(2), part.x), part.y));
}` : ramped(count) + `input position: vec2f;
input way: vec2f;
input long: f32;
fn draw(at: vec2f) -> vec4f {
  let p = fromMiddle(at) - position;
  let t = ${along[shape]};
${shape === "Angular" ? `  let round = 6.2831853 * length(p);
  let seam = 0.5 + round * select(1.0 - t, t, t < 0.5);
  let color = ramp(t, 1.0 / max(round, 1e-6));
  return ink(select(mix(ramp(0.0, 0.0), color, saturate(seam)), mix(ramp(1.0, 0.0), color, saturate(seam)), t < 0.5));` : "  return ink(ramp(t, 1.0 / long));"}
}`;

const wayOf = (rotation: number): Vector2 => [cos(rotation / degrees), sin(rotation / degrees)];
const spanOf = ([width, height]: Vector2, shape: Shape, [x, y]: Vector2) => shape === "Linear" ? abs(width * x) + abs(height * y) : min(width, height) / 2;

const face = { width: 266, height: 166 }, arm = 46, frameOf = ([width, height]: Vector2) => gp.fit({ width, height }, face, 16), within = (spot: Vector2) => gp.within(spot, face, 9);

function stage(size: Vector2, shape: Shape, { position, rotation, scale }: Laid, stops: Numbers) {
  const { scale: unit, at: placed } = frameOf(size), way = wayOf(rotation), long = spanOf(size, shape, way) * scale * unit, middle = placed(position);
  const at = (x: number, y: number): Vector2 => [middle[0] + x, middle[1] - y];
  const spot: (t: number) => Vector2 = shape === "Linear" ? t => at((t - 0.5) * long * way[0], (t - 0.5) * long * way[1])
    : shape === "Radial" ? t => at(t * long, 0) : t => at(arm * cos(rotation / degrees + 2 * PI * t), arm * sin(rotation / degrees + 2 * PI * t));
  return { unit, way, long, middle, spots: stops.map(spot) };
}

const keys = ["position", "rotation", "scale"] as const;
function shifted([x, y]: Vector2, { dx, dy, moved }: Pick<Hand, "dx" | "dy" | "moved">, size: Vector2) {
  const unit = 1 / frameOf(size).scale, center = { stops: [0] };
  return { position: [moved(x, dx, unit, center), moved(y, -dy, unit, center)] as const };
}

export default node({
  name: "Gradient",
  description: "Make a picture that goes from one color to the next",
  tags: ["ramp", "linear gradient", "radial gradient", "round gradient", "conic", "angle", "sweep", "four color gradient", "4-color gradient", "blend", "fade", "background", "sky", "spot", "vignette", "color stops"],
  accent: "#ff9ecb",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M2 3.500h2.800v11H2z" fill="#5b6cff"/><path d="M4.8 3.500h2.800v11H4.800z" fill="#9468f0"/><path d="M7.6 3.500h2.800v11H7.600z" fill="#cf6bd6"/><path d="M10.4 3.500h2.800v11h-2.800z" fill="#ff86a8"/><path d="M13.2 3.500H16v11h-2.800z" fill="#ffc27a"/>
  </svg>`,
  inputs: {
    color: variadic(color(), fresh, "One color of the gradient.", { min: 2 }),
    position: input(vector(2), [0, 0], "Where the middle lies, in pixels right of and above the middle of the picture."),
    rotation: input(number(), 0, "How far the gradient is turned, in degrees."),
    scale: input(number(), 1, "How large the gradient is, where 1 fills the picture."),
    size: sizePort,
  },
  when: {
    position: ({ config }) => config.shape !== "Corners",
    rotation: ({ config }) => ["Linear", "Angular"].includes(config.shape),
    scale: ({ config }) => ["Linear", "Radial"].includes(config.shape),
  },
  outputs: { image: output(texture(), "The picture of the gradient.") },
  types: {} as { data: { pull: { readonly i: number } } },
  config: { shape: "Linear", stops: {} as Table<number> },
  validate: { shape: choice(...shapes), stops: stopsRule },
  labels: ({ config }) => ({ inputs: { color: config.shape === "Corners" ? i => corners[i] ?? "Not used" : "Color" } }),
  execute({ inputs, names, config: { shape, stops } }) {
    const shade = ramp(inputs.color, names.color, stops), size = pixels(inputs.size);
    if (!shade || !size) return null;
    const { colors } = shade, drawn = (inputs: Inputs) => pass(code(shape, colors.length), { ...inputs, size });
    if (shape === "Corners") return drawn(inked(corners.map((_, i) => colors[i % colors.length]), [0, 0, 0, 0]));
    if (!filled(inputs, ...keys)) return null;
    const { position, rotation, scale } = inputs, way = wayOf(rotation);
    return drawn({ ...inked(colors, shade.stops), position, way, long: max(1e-6, spanOf(size, shape, way) * scale) });
  },
  actions: {
    move(event) {
      const { position, size } = event.start, extent = pixels(size);
      return position && extent ? shifted(position, event, extent) : {};
    },
    pull(event) {
      const { config, start, names, connected, data: { i }, dx, dy, moved, settled, turned } = event;
      const { shape, stops: kept } = start, size = pixels(start.size), shade = ramp(start.color, names.color, kept);
      if (!size || !shade || i >= shade.stops.length || !dx && !dy || !filled(start, ...keys)) return {};
      const { position, rotation, scale } = start, { used, stops } = shade, last = stops.length - 1, { unit, way, long, middle, spots } = stage(size, shape, start, stops), round = shape === "Angular";
      const [x, y] = minus(within(spots[i]), middle), angle = round ? atan2(x + dx, y + dy) - atan2(x, y) : 0, spin = (angle - 2 * PI * Math.round(angle / 2 / PI)) * arm;
      const [forward, aside] = round ? [spin, 0] : shape === "Radial" ? [dx, dy] : [dx * way[0] - dy * way[1], dx * way[1] + dy * way[0]];
      const held = grabbed(spots.map(within), stops, i, forward, aside);
      if (held && held < last) {
        const reach = round ? 2 * PI * arm : long, name = used[held], turn = round ? Math.round((config.stops[name] ?? stops[held]) - stops[held] - forward / reach) : 0;
        const place = reach ? moved(stops[held], forward + turn * reach, 1 / reach, { min: stops[held - 1], max: stops[held + 1] }) : stops[held];
        return { stops: { ...kept, [name]: place } };
      }
      if (round) return { rotation: turned(rotation + spin / arm * degrees, config.rotation) };
      if (shape === "Radial") return held ? { scale: moved(scale, dx, 1 / unit / spanOf(size, shape, way), { min: 0, stops: [1] }) } : shifted(position, event, size);
      const free = (key: typeof keys[number]) => !connected.includes(key), side = held ? 1 : -1, half = side * long / unit / 2;
      const still = free("position") ? minus(position, times(way, half)) : position;
      const to = times(minus(plus(plus(position, times(way, half)), [dx / unit, -dy / unit]), still), side);
      const lean = free("rotation") ? turned(atan2(to[1], to[0]) * degrees, config.rotation) : rotation, next = wayOf(lean);
      const span = spanOf(size, shape, next), whole = max(0, to[0] * next[0] + to[1] * next[1]) * (free("position") ? 1 : 2);
      const large = free("scale") ? settled(whole / span, 1 / unit / span, [1]) : scale;
      const center = (i: 0 | 1) => settled(still[i] + side * large * span * next[i] / 2, 1 / unit, [0]);
      return { rotation: lean, scale: large, position: [center(0), center(1)] };
    },
  },
  display(context) {
    const { ports, outputs, config: { shape, stops } } = context, image = outputs.image, extent = pixels(instruments.sample(context, "size"));
    const now = instruments.samples(context, keys), shade = ramp(ports.color.map(({ value }) => value), ports.color.map(({ name }) => name), stops);
    const held = extent && shade && shape !== "Corners" && filled(now) ? stage(extent, shape, now, shade.stops) : null, last = held ? held.spots.length - 1 : 0;
    const [placed, turned, scaled] = keys.map(key => ports[key].connected), tied = { Linear: turned && scaled, Radial: scaled, Angular: turned, Corners: false }[shape];
    const locked = (i: number) => !(i % last) && (shape === "Radial" && !i ? placed : tied);
    const order = held ? held.spots.map((_, i) => i).sort((a, b) => (a % last ? 0 : 1) - (b % last ? 0 : 1) || b - a) : [];
    const panel = instruments.picturePanel(image, {
      ...face, frame: extent && shade && (shape === "Corners" || held) ? frameOf(extent) : null,
      paint(p) {
        if (!held || !shade) return;
        const { middle, long, spots } = held;
        p.guide(shape === "Angular" ? gp.oval(middle, arm) + gp.trail([middle, spots[0]]) : gp.trail([spots[0], spots[last]]) + (shape === "Radial" && long < 1e5 ? gp.oval(middle, long) : ""), tied ? instruments.mint : instruments.ivory);
        if (shape !== "Radial") pin(p, middle, { r: 6, locked: placed, cross: true });
        for (const i of order) drop(p, within(spots[i]), shade.colors[i], i % last ? 6 : 7.5, locked(i));
      },
      grips: held ? [
        gp.div().absolute().inset(0).onDrag(!placed && ui.action("move")),
        ...order.map(i => instruments.grip(within(held.spots[i]), !locked(i) && "pull", { i })),
      ] : [],
    });
    return [
      ui.ports(panel, { output: "image" }),
      instruments.colorList(context, "color", { width: face.width, min: 2 }),
      ui.select("shape", { options: shapes }),
      ui.vector("position", ["X", "Y"], { unit: "px", step: 1 }),
      ui.number("rotation", { unit: "°", step: 1 }),
      ui.number("scale", { format: "percentage", min: 0 }),
      ui.ports(sizeField(context), { input: "size" }),
    ];
  },
});
