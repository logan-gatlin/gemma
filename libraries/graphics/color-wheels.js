import { color, gp, input, instruments, number, output, texture, ui } from "@gemma/core";
import { pass } from "./pass.js";

const code = `const light = vec3f(0.2126, 0.7152, 0.0722);
fn tint(color: vec3f) -> vec3f {
  let pure = color / max(max(color.r, max(color.g, color.b)), 1e-5);
  return select(vec3f(0), pure - dot(pure, light), max(color.r, max(color.g, color.b)) > 0.0);
}
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let seen = displayRGB(c.rgb / max(c.a, 1e-5));
  let lifted = seen + (0.35 * tint(settings.shadows) + 0.5 * settings.levels.x) * saturate(1.0 - seen);
  let bright = max(vec3f(0), lifted * exp2(settings.levels.z) * (1.0 + 0.6 * tint(settings.highlights)));
  let mapped = pow(bright, exp2(-tint(settings.middle) - 1.5 * settings.levels.y));
  return vec4f(linearRGB(mapped) * c.a, c.a);
}`;

const parts = { shadows: "Shadows", middle: "Middle", highlights: "Highlights" }, keys = Object.keys(parts);
const levelOf = key => key + "Level", levels = keys.map(levelOf), bright = n => Math.max(-1, Math.min(1, n));
const dial = instruments.smallDial, rail = 146, field = 32, board = dial.side - field;
const neutral = [1, 1, 1];

const slider = (level, wired) => instruments.slider(level === null ? 0.5 : (bright(level) + 1) / 2, (draw, ...room) => draw.rect(...room, { fill: gp.linear("#000000", "#ffffff", 90) }), { width: rail, wired, middle: 0.5 });

export default {
  name: "Color Wheels",
  description: "Tint and brighten the shadows, the middle and the highlights of a picture, each with its own wheel",
  tags: ["color grading", "grade", "color correction", "color balance", "lift gamma gain", "three-way", "3-way", "tint", "teal and orange", "warm", "cool", "split toning", "film look", "lumetri", "white balance", "adjustment layer"],
  accent: "#ff9f80",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6">
    <circle cx="9" cy="5.3" r="3.5" stroke="#ffd27a"/><circle cx="4.8" cy="12.5" r="3.5" stroke="#6fb4ff"/><circle cx="13.2" cy="12.5" r="3.5" stroke="#ff8f6b"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to change."),
    ...Object.fromEntries(Object.entries({ shadows: "dark", middle: "middle", highlights: "bright" }).flatMap(([key, tone]) => [
      [key, input(color(), neutral, `The color to tint the ${tone} parts with.`)],
      [levelOf(key), input(number(), 0, `How much brighter the ${tone} parts get, from -1 to 1.`)],
    ])),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  labels: { inputs: Object.fromEntries(levels.map(key => [key, "Brightness"])) },
  execute({ inputs: { image, ...given } }) {
    if (!image || Object.values(given).includes(null)) return null;
    const { width, height } = image.texture;
    return { image: pass({ width, height, images: [image], code, settings: {
      ...Object.fromEntries(keys.map(key => [key, given[key].slice(0, 3)])), levels: levels.map(key => bright(given[key])),
    } }) };
  },
  actions: {
    turn(event) {
      const { start, data: { key } } = event, spot = instruments.moveColor({ ...instruments.splitColor(start[key]), value: 1 }, event, "wheel", undefined, dial);
      return spot ? { [key]: instruments.joinColor(spot) } : {};
    },
    slide: ({ data: { key }, ...event }) => ({ [key]: instruments.slide(event, event.start[key], { width: rail, min: -1, stops: [0] }) ?? event.start[key] }),
  },
  display(context) {
    const { ports, output } = context;
    return [
      ui.ports(instruments.picturePanel(output("image")), { input: "image", output: "image" }),
      ...keys.map(key => {
        const level = levelOf(key), locked = ports[key].connected, driven = ports[level].connected, held = instruments.sample(context, key);
        const shown = held && { ...instruments.splitColor(held.slice(0, 3)), value: 1 };
        const wheel = instruments.colorDial(shown, { hue: locked, saturation: locked }, dial);
        const word = instruments.face(rail, field, p => p.text(8, 20, parts[key], instruments.ink, 14, "start")).size(rail, field).absolute().left(0).top(0);
        const strip = slider(instruments.sample(context, level), driven).onDrag(!driven && ui.action("slide", { key: level })).size(rail, 40).absolute().left(0).top(board - 40);
        return ui.row([
          instruments.mount(ui.fixed(dial.side, dial.side, wheel.cursor("crosshair").onDrag(!locked && ui.action("turn", { key }))), { [key]: 30, [level]: dial.side - field / 2 }),
          ui.column([
            ui.fixed(rail, board, gp.div().relative().size(rail, board).child(word).child(strip)),
            ui.number(level, { format: "percentage", min: -1, max: 1, width: rail, height: field }),
          ], { gap: "joined" }),
        ], { gap: "tight" });
      }),
    ];
  },
};
