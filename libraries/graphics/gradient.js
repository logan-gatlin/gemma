import { array, choice, color, gp, input, instruments, literal, number, role, texture, ui, union, variadic, vector, vectors } from "@gemma/core";
import { pin } from "./board.js";
import { pass } from "./pass.js";
import { pixels, widest } from "./resample.js";
import { drop, grabbed, ramp } from "./stops.js";

const { abs, atan2, cos, max, min, PI, sin } = Math, { minus } = vectors, degrees = 180 / PI;
const shapes = ["Linear", "Radial", "Angular", "Corners"], corners = ["Top left", "Top right", "Bottom right", "Bottom left"];

const along = {
  Linear: "0.5 + dot(p, settings.way) / settings.long",
  Radial: "length(p) / settings.long",
  Angular: "fract(atan2(dot(p, vec2f(-settings.way.y, settings.way.x)), dot(p, settings.way)) / 6.2831853)",
};
const ink = "fn ink(c: vec4f) -> vec4f { return c.a * vec4f(linearRGB(c.rgb / max(c.a, 1e-5)), 1); }\n";
const code = (shape, count) => shape === "Corners" ? ink + `fn draw(at: vec2f) -> vec4f {
  let part = at / settings.size;
  return ink(mix(mix(settings.colors[0], settings.colors[1], part.x), mix(settings.colors[3], settings.colors[2], part.x), part.y));
}` : ink + `fn ramp(t: f32, pixel: f32) -> vec4f {
  var color = settings.colors[0];
  for (var i = 1; i < ${count}; i++) {
    let ends = vec2f(settings.stops[i - 1].x, settings.stops[i].x);
    let gap = max(ends.y - ends.x, pixel);
    color = mix(color, settings.colors[i], saturate((t - 0.5 * (ends.x + ends.y - gap)) / gap));
  }
  return color;
}
fn draw(at: vec2f) -> vec4f {
  let p = vec2f(1, -1) * (at - 0.5 * settings.size) - settings.position;
  let t = ${along[shape]};
${shape === "Angular" ? `  let round = 6.2831853 * length(p);
  let seam = 0.5 + round * select(1.0 - t, t, t < 0.5);
  let color = ramp(t, 1.0 / max(round, 1e-6));
  return ink(select(mix(ramp(0.0, 1e-6), color, saturate(seam)), mix(ramp(1.0, 1e-6), color, saturate(seam)), t < 0.5));` : "  return ink(ramp(t, 1.0 / settings.long));"}
}`;

const wayOf = rotation => [cos(rotation / degrees), sin(rotation / degrees)];
const spanOf = ([width, height], shape, [x, y]) => shape === "Linear" ? abs(width * x) + abs(height * y) : min(width, height) / 2;

const face = { width: 266, height: 166 }, rim = 16, center = [face.width / 2, face.height / 2], arm = 46;
const scaleOf = ([width, height]) => min((face.width - 2 * rim) / width, (face.height - 2 * rim) / height);
const within = spot => spot.map((n, i) => max(9, min([face.width, face.height][i] - 9, n)));

function stage(size, shape, { position, rotation, scale }, stops) {
  const unit = scaleOf(size), way = wayOf(rotation), long = spanOf(size, shape, way) * scale * unit;
  const middle = [center[0] + position[0] * unit, center[1] - position[1] * unit];
  const at = (x, y) => [middle[0] + x, middle[1] - y];
  const spot = shape === "Linear" ? t => at((t - 0.5) * long * way[0], (t - 0.5) * long * way[1])
    : shape === "Radial" ? t => at(t * long, 0) : t => at(arm * cos(rotation / degrees + 2 * PI * t), arm * sin(rotation / degrees + 2 * PI * t));
  return { unit, way, long, middle, spots: stops.map(spot) };
}

const keys = ["position", "rotation", "scale"];
const shifted = ({ inputs: { position }, dx, dy, moved }, size) => ({ position: [dx, -dy].map((n, i) => moved(position[i], n, 1 / scaleOf(size), { stops: [0] })) });

export default {
  name: "Gradient",
  description: "Make a picture that goes from one color to the next",
  tags: ["ramp", "linear gradient", "radial gradient", "round gradient", "conic", "angle", "sweep", "four color gradient", "4-color gradient", "blend", "fade", "background", "sky", "spot", "vignette", "color stops"],
  accent: "#ff9ecb",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M2 3.500h2.800v11H2z" fill="#5b6cff"/><path d="M4.8 3.500h2.800v11H4.800z" fill="#9468f0"/><path d="M7.6 3.500h2.800v11H7.600z" fill="#cf6bd6"/><path d="M10.4 3.500h2.800v11h-2.800z" fill="#ff86a8"/><path d="M13.2 3.500H16v11h-2.800z" fill="#ffc27a"/>
  </svg>`,
  inputs: {
    color: [role("optional", variadic(color(), { items: "color", min: 0 })), "One color of the gradient."],
    position: input(vector(2), [0, 0], "Where the middle lies."),
    rotation: input(number(), 0, "How far the gradient is turned, in degrees."),
    scale: input(number(), 1, "How large the gradient is, where 1 fills the picture."),
    size: input(union(vector(2), texture()), [1920, 1080], "The width and height of the new picture, in pixels, or a picture to take them from."),
  },
  when: { position: { shape: shapes.slice(0, 3) }, rotation: { shape: ["Linear", "Angular"] }, scale: { shape: ["Linear", "Radial"] } },
  outputs: { image: [texture(), "The picture of the gradient."] },
  config: { color: [], shape: "Linear", stops: {} },
  validate: {
    color: array(union(color(), literal(null))), shape: choice(...shapes),
    stops: stops => !!stops && Object.values(stops).every(n => n >= 0 && n <= 1),
  },
  labels: ({ config }) => ({ inputs: { color: i => config.shape === "Corners" ? corners[i] ?? "Not used" : "Color" } }),
  pixels: ["image"],
  execute({ inputs, config: { shape, stops }, connected }) {
    const shade = ramp(inputs, connected, stops), size = pixels(inputs.size), { position, rotation, scale } = inputs;
    if (!shade || !size || shape !== "Corners" && [position, rotation, scale].includes(null)) return null;
    const colors = shade.colors.map(([r, g, b, a]) => [r * a, g * a, b * a, a]), count = colors.length, way = wayOf(rotation ?? 0);
    const settings = shape === "Corners" ? { size, colors: corners.map((_, i) => colors[i % count]) }
      : { size, colors, stops: shade.stops.map(stop => [stop]), position, way, long: max(1e-6, spanOf(size, shape, way) * scale) };
    return { image: pass({ width: size[0], height: size[1], code: code(shape, count), settings }) };
  },
  actions: {
    move(event) {
      const { position, size } = event.inputs, extent = pixels(size);
      return position && extent ? shifted(event, extent) : {};
    },
    pull(event) {
      const { config, start: { shape, stops: kept }, inputs, connected, data: { i }, dx, dy, moved, settled, turned } = event, { position, rotation, scale } = inputs;
      const size = pixels(inputs.size), shade = ramp(inputs, connected, kept);
      if (!size || !(i < shade?.stops.length) || !dx && !dy || [position, rotation, scale].includes(null)) return {};
      const { used, stops } = shade, last = stops.length - 1, { unit, way, long, middle, spots } = stage(size, shape, inputs, stops), round = shape === "Angular";
      const [x, y] = minus(within(spots[i]), middle), angle = round && atan2(x + dx, y + dy) - atan2(x, y), spin = (angle - 2 * PI * Math.round(angle / 2 / PI)) * arm;
      const [forward, aside] = round ? [spin, 0] : shape === "Radial" ? [dx, dy] : [dx * way[0] - dy * way[1], dx * way[1] + dy * way[0]];
      const held = grabbed(spots.map(within), stops, i, forward, aside);
      if (held > 0 && held < last) {
        const reach = round ? 2 * PI * arm : long, name = used[held], turn = round && Math.round((config.stops[name] ?? stops[held]) - stops[held] - forward / reach);
        const place = reach ? moved(stops[held], forward + turn * reach, 1 / reach, { min: stops[held - 1], max: stops[held + 1] }) : stops[held];
        return { stops: { ...kept, [name]: place } };
      }
      if (round) return { rotation: turned(rotation + spin / arm * degrees, config.rotation) };
      if (shape === "Radial") return held ? { scale: moved(scale, dx, 1 / unit / spanOf(size, shape, way), { min: 0, stops: [1] }) } : shifted(event, size);
      const free = key => !connected.includes(key), side = held ? 1 : -1, half = side * long / unit / 2;
      const still = position.map((n, i) => free("position") ? n - half * way[i] : n), to = position.map((n, i) => side * (n + half * way[i] + [dx, -dy][i] / unit - still[i]));
      const lean = free("rotation") ? turned(atan2(to[1], to[0]) * degrees, config.rotation) : rotation, next = wayOf(lean);
      const span = spanOf(size, shape, next), whole = max(0, to[0] * next[0] + to[1] * next[1]) * (free("position") ? 1 : 2);
      const times = free("scale") ? settled(whole / span, 1 / unit / span, [1]) : scale;
      return { rotation: lean, scale: times, position: still.map((n, i) => settled(n + side * times * span * next[i] / 2, 1 / unit, [0])) };
    },
  },
  display(context) {
    const { ports, output, config: { shape, stops } } = context, image = output("image"), size = instruments.sample(context, "size"), extent = pixels(size);
    const values = Object.fromEntries(Object.keys(ports).map(name => [name, ports[name].value])), connected = Object.keys(ports).filter(name => ports[name].connected);
    const now = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)])), shade = ramp(values, connected, stops);
    const shown = extent && shade && (shape === "Corners" || !keys.some(key => now[key] === null));
    const held = shown && shape !== "Corners" && shade.stops.length > 1 && stage(extent, shape, now, shade.stops), last = held && held.spots.length - 1;
    const [placed, turned, scaled] = keys.map(key => ports[key].connected), tied = { Linear: turned && scaled, Radial: scaled, Angular: turned }[shape];
    const locked = i => !(i % last) && (shape === "Radial" && !i ? placed : tied);
    const order = held ? held.spots.map((_, i) => i).sort((a, b) => (a % last ? 0 : 1) - (b % last ? 0 : 1) || b - a) : [];
    const panel = instruments.picturePanel(null, {
      ...face, note: shown ? "" : "—", of: image,
      paint(p) {
        if (!shown) return;
        const [w, h] = extent.map(n => max(1, n * scaleOf(extent)));
        p.draw.checks(center[0] - w / 2, center[1] - h / 2, w, h, 6);
        if (image) p.draw.image(image, center[0] - w / 2, center[1] - h / 2, w, h);
        if (!held) return;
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
      instruments.colorList(context, "color", { width: face.width }),
      ui.select("shape", { options: shapes }),
      ui.vector("position", ["X", "Y"], { unit: "px", step: 1 }),
      ui.number("rotation", { unit: "°", step: 1 }),
      ui.number("scale", { format: "percentage", min: 0 }),
      size?.texture ? ui.ports(ui.readout(instruments.extent(size)), { input: "size" }) : ui.vector("size", ["Width", "Height"], { min: 1, max: widest, step: 1 }),
    ];
  },
};
