import { color, filled, gp, input, instruments, keysOf, node, number, output, texture, ui, type Vector3 } from "@gemma/core";
import { pass } from "./shading.ts";

const code = `input image: texture;
input shadows: vec3f;
input middle: vec3f;
input highlights: vec3f;
input levels: vec3f;
const light = vec3f(0.2126, 0.7152, 0.0722);
fn tint(color: vec3f) -> vec3f {
  let pure = color / max(max(color.r, max(color.g, color.b)), 1e-5);
  return select(vec3f(0), pure - dot(pure, light), max(color.r, max(color.g, color.b)) > 0.0);
}
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  let seen = displayRGB(c.rgb / max(c.a, 1e-5));
  let lifted = seen + (0.35 * tint(shadows) + 0.5 * levels.x) * saturate(1.0 - seen);
  let bright = max(vec3f(0), lifted * exp2(levels.z) * (1.0 + 0.6 * tint(highlights)));
  let mapped = pow(bright, exp2(-tint(middle) - 1.5 * levels.y));
  return vec4f(linearRGB(mapped) * c.a, c.a);
}`;

const parts = { shadows: "Shadows", middle: "Middle", highlights: "Highlights" }, keys = keysOf(parts);
type Key = keyof typeof parts;
const levelOf = <K extends Key>(key: K) => `${key}Level` as const, levels = keys.map(levelOf), bright = (n: number) => Math.max(-1, Math.min(1, n));
const dial = instruments.smallDial, rail = 146, field = 32, board = dial.side - field;
const neutral: Vector3 = [1, 1, 1];
const tinted = (tone: string) => input(color(), neutral, `The color to tint the ${tone} parts with.`);
const brighter = (tone: string) => input(number(), 0, `How much brighter the ${tone} parts get, from -1 to 1.`);

const slider = (level: number | null, wired: boolean) => instruments.slider(level === null ? 0.5 : (bright(level) + 1) / 2, (draw, ...room) => draw.rect(...room, { fill: gp.linear("#000000", "#ffffff", 90) }), { width: rail, wired, middle: 0.5 });

export default node({
  name: "Color Wheels",
  description: "Tint and brighten the shadows, the middle and the highlights of a picture, each with its own wheel",
  tags: ["color grading", "grade", "color correction", "lift gamma gain", "three-way", "3-way", "tint", "teal and orange", "warm", "cool", "split toning", "film look", "lumetri", "white balance", "adjustment layer", "temperature", "colour", "color balance"],
  accent: "#ff9f80",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6">
    <circle cx="9" cy="5.3" r="3.5" stroke="#ffd27a"/><circle cx="4.8" cy="12.5" r="3.5" stroke="#6fb4ff"/><circle cx="13.2" cy="12.5" r="3.5" stroke="#ff8f6b"/>
  </svg>`,
  types: {} as { data: { turn: { readonly key: Key }; slide: { readonly key: typeof levels[number] } } },
  inputs: {
    image: input(texture(), null, "The picture to change."),
    shadows: tinted("dark"), shadowsLevel: brighter("dark"),
    middle: tinted("middle"), middleLevel: brighter("middle"),
    highlights: tinted("bright"), highlightsLevel: brighter("bright"),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  labels: { inputs: Object.fromEntries(levels.map(key => [key, "Brightness"])) },
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { image, ...given } = inputs;
    return pass(code, { image, ...Object.fromEntries(keys.map(key => [key, given[key].slice(0, 3)])), levels: levels.map(key => bright(given[key])) });
  },
  actions: {
    turn(event) {
      const { start, data: { key } } = event, color = instruments.turnedColor(start[key], event, "wheel", dial);
      return color ? { [key]: color } : {};
    },
    slide: ({ data: { key }, ...event }) => ({ [key]: instruments.slid(event, event.start[key] ?? 0, { width: rail, min: -1, stops: [0] }) ?? event.start[key] ?? 0 }),
  },
  display(context) {
    const { ports, outputs } = context;
    return [
      ui.ports(instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ...keys.map(key => {
        const level = levelOf(key), locked = ports[key].connected, driven = ports[level].connected, held = instruments.sample(context, key);
        const shown = held && { ...instruments.splitColor(held), value: 1 };
        const wheel = instruments.colorDial(shown, { hue: locked, saturation: locked }, dial);
        const word = instruments.face(rail, field, p => p.text(parts[key], 8, 20, instruments.ink, 14, "start")).size(rail, field).absolute().left(0).top(0);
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
});
