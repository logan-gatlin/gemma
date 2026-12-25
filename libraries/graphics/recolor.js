import { color, gp, input, instruments, mediaError, output, texture, ui, variadic } from "@gemma/core";
import { colorAt, drop, inked, ramp, ramped, stopsRule, finer } from "./stops.js";
import { toneOf } from "./pass.js";
import { pass } from "./shading.js";
import { bars, histogram } from "./tones.js";

const code = (level, count) => ramped(count) + `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return c.a * ink(ramp(${level}, 0.0));
}`;
const strip = { width: 266, height: 76 }, room = { x: 14, y: 8, w: strip.width - 28, h: 38 }, bar = { y: 50, h: 15 };

const shaded = (values, names, stops) => ramp(values, names, stops, { ends: true });

export default {
  name: "Recolor",
  description: "Give the dark, middle and bright parts of a picture their own colors",
  tags: ["gradient map", "lookup", "ramp", "tint", "tritone", "duotone", "colorama", "false color", "heat map", "palette", "black and white", "grayscale", "monochrome", "desaturate", "lut", "color lookup"],
  accent: "#ff8fa8",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M3.5 15.5V11" stroke="#9d7bff" stroke-width="3.4"/><path d="M9 15.5V7" stroke="#ff8fa8" stroke-width="3.4"/><path d="M14.5 15.5V2.5" stroke="#ffd27a" stroke-width="3.4"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to recolor."),
    color: variadic(color(), [0.62, 0.48, 1], "A new color; the first replaces the dark parts, the last the bright ones."),
  },
  outputs: { image: output(texture(), "The recolored picture.") },
  labels: { inputs: { color: (i, count) => count === 1 ? "Color" : i === 0 ? "Dark" : i === count - 1 ? "Bright" : "Color " + i } },
  config: { stops: {} },
  validate: { stops: stopsRule },
  execute({ inputs, names, config }) {
    const { image, color } = inputs, shade = shaded(color, names.color, config.stops);
    if (!image || !shade) return null;
    return { image: pass({ size: image, inputs: { image, colors: inked(shade.colors), stops: Float32Array.from(shade.stops) },
      code: code(toneOf(image, "paintedOf(vec4f(c.rgb / max(c.a, 1e-5), 1))"), shade.colors.length) }) };
  },
  actions: {
    slide({ start, inputs, names, data: { i }, dx, moved }) {
      const shade = shaded(inputs.color, names.color, start.stops);
      if (!dx || !(i < shade?.used.length)) return {};
      const { used, stops } = shade, held = dx > 0 ? stops.lastIndexOf(stops[i]) : stops.indexOf(stops[i]);
      const next = moved(stops[held], dx, 1 / room.w, { min: stops[held - 1] ?? 0, max: stops[held + 1] ?? 1 });
      return { stops: { ...start.stops, [used[held]]: next } };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, image = ports.image.value;
    const shade = shaded(ports.color.map(({ value }) => value), ports.color.map(({ name }) => name), config.stops);
    const counts = image && mediaError(image) === null ? histogram(image, "Level") : null, x = level => room.x + room.w * level;
    const beads = shade?.used.length > 1 ? shade.used.map((name, i) => ({ at: [x(shade.stops[i]), bar.y + bar.h / 2], color: shade.colors[i] })) : [];
    const face = instruments.face(strip.width, strip.height, p => {
      const { draw } = p, foot = room.y + room.h;
      p.well(0, 0, strip.width, strip.height);
      if (!shade) return;
      const stops = shade.stops.map((at, i) => [at, ...shade.colors[i]]);
      if (counts) {
        let top = "";
        counts.forEach((level, i) => {
          const left = x(i / bars), high = level * room.h;
          if (high) draw.rect(left, foot - high, room.w / bars + 0.3, high, { fill: gp.hex(colorAt(stops, (i + 0.5) / bars).slice(0, 3)) });
          top += `${i ? "L" : "M"}${(left + room.w / bars / 2).toFixed(1)} ${(foot - high).toFixed(1)}`;
        });
        p.path(top, "#9fb0b1a0", 1);
      }
      draw.rect(room.x - 1, bar.y - 1, room.w + 2, bar.h + 2, { radius: 2, fill: "#0a0f11" });
      if (stops.some(stop => stop[4] < 1)) draw.checks(room.x, bar.y, room.w, bar.h, 5);
      const steps = finer([[0, ...shade.colors[0]], ...stops, [1, ...shade.colors.at(-1)]]);
      steps.slice(1).forEach(([to, ...next], i) => {
        const [from, ...last] = steps[i];
        if (to > from) draw.rect(x(from), bar.y, x(to) - x(from), bar.h, { fill: gp.linear(gp.hex(last), gp.hex(next), 90) });
      });
      for (const { at, color } of beads) drop(p, at, color, 8.5);
    }).children(beads.map(({ at }, i) => instruments.grip(at, "slide", { i }).cursor("ew-resize")));
    return [
      ui.ports(instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ui.fixed(strip.width, strip.height, face),
      instruments.colorList(context, "color", { width: strip.width }),
    ];
  },
};
