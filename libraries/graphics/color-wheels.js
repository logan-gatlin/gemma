import { clamp, color, gp, input, instruments, number, texture, ui } from "@gemma/core";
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
const dial = instruments.smallDial, rail = 146, field = 32, board = dial.side - field, groove = { x: 16, y: 52, w: rail - 32, h: 10 };
const neutral = [1, 1, 1];

function slider(key, level, locked) {
  const { x, y, w, h } = groove, { linear } = gp, middle = x + w / 2;
  return instruments.face(rail, board, p => {
    const { draw, line, text, cast } = p, { legend, amber, mint } = instruments;
    text(x - 8, 20, parts[key], instruments.ink, 14, "start");
    for (let i = 0; i <= 10; i++) line(x + w * i / 10, y - 10, x + w * i / 10, y - (i % 5 ? 13 : 16), legend);
    draw.rect(x - 5, y - 2, w + 10, h + 4, { radius: 4, fill: linear("#6e7678", "#ffffff") });
    draw.rect(x - 4, y - 1, w + 8, h + 2, { radius: 3, fill: linear("#000000", "#ffffff", 90), stroke: "#161c1d", strokeWidth: 1 });
    if (level === null) return;
    const at = middle + bright(level) * w / 2, wide = 15, tall = 25, top = y + h / 2 - tall / 2;
    draw.rect(at - wide / 2, top, wide, tall, { radius: 3, fill: locked ? "#17302f" : linear("#fbfaf3", "#a9afaa"), stroke: "#14191b", strokeWidth: 1, shadow: cast(2) });
    draw.rect(at - 1.2, top + 3, 2.4, tall - 6, { fill: locked ? mint : amber });
  });
}

export default {
  name: "Color Wheels",
  description: "Tint and brighten the shadows, the middle and the highlights of a picture, each with its own wheel",
  tags: ["color grading", "grade", "color correction", "color balance", "lift gamma gain", "three-way", "3-way", "tint", "teal and orange", "warm", "cool", "split toning", "film look", "lumetri", "white balance", "adjustment layer"],
  accent: "#ff9f80",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6">
    <circle cx="9" cy="5.3" r="3.5" stroke="#ffd27a"/><circle cx="4.8" cy="12.5" r="3.5" stroke="#6fb4ff"/><circle cx="13.2" cy="12.5" r="3.5" stroke="#ff8f6b"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to change."],
    ...Object.fromEntries(Object.entries({ shadows: "dark", middle: "middle", highlights: "bright" }).flatMap(([key, tone]) => [
      [key, input(color(), neutral, `The color to tint the ${tone} parts with.`)],
      [levelOf(key), input(number(), 0, `How much brighter the ${tone} parts get, from -1 to 1.`)],
    ])),
  },
  outputs: { image: [texture(), "The changed picture."] },
  labels: { inputs: Object.fromEntries(levels.map(key => [key, "Brightness"])) },
  execute({ inputs: { image, ...given } }) {
    if (!image || Object.values(given).includes(null)) return null;
    const { width, height } = image.texture;
    return { image: pass({ width, height, images: [image], code, settings: {
      ...Object.fromEntries(keys.map(key => [key, given[key].slice(0, 3)])), levels: levels.map(key => bright(given[key])),
    } }) };
  },
  actions: {
    turn({ config, data: { key }, settled, ...event }) {
      const spot = instruments.moveColor({ ...instruments.splitColor(config[key]), value: 1 }, event, "wheel", undefined, dial);
      return { [key]: instruments.joinColor({ ...spot, saturation: clamp(settled(spot.saturation, 2 / dial.disc, [0])) }) };
    },
    slide: ({ data: { key }, x, settled }) => ({ [key]: bright(settled(2 * (x - groove.x) / groove.w - 1, 2 / groove.w, [0])) }),
  },
  display(context) {
    const { ports, output } = context;
    return [
      ui.ports(instruments.picturePanel(output("image")), { input: "image", output: "image" }),
      ...keys.map(key => {
        const level = levelOf(key), locked = ports[key].connected, driven = ports[level].connected, held = instruments.sample(context, key);
        const shown = held && { ...instruments.splitColor(held.slice(0, 3)), value: 1 };
        const wheel = instruments.colorDial(shown, { hue: locked, saturation: locked }, dial), strip = slider(key, instruments.sample(context, level), driven);
        const free = (part, cursor, action, key) => part.cursor(cursor).onDrag(ui.action(action, { key }));
        return ui.row([
          instruments.mount(ui.fixed(dial.side, dial.side, locked ? wheel.cursor("OperationNotAllowed") : free(wheel, "crosshair", "turn", key)), { [key]: 30, [level]: dial.side - field / 2 }),
          ui.column([
            ui.fixed(rail, board, driven ? strip.cursor("OperationNotAllowed") : free(strip, "ew-resize", "slide", level)),
            ui.number(level, { format: "percentage", min: -1, max: 1, width: rail, height: field }),
          ], { gap: "joined" }),
        ], { gap: "tight" });
      }),
    ];
  },
};
