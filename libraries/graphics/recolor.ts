import { clamp, color, gp, input, instruments, mediaError, node, number, output, texture, ui, variadic, type Color, type Table, type Vector3, type Vector4 } from "@gemma/core";
import { colorAt, drop, finer, fresh, inked, ramp, ramped, seeThrough, stopsRule, type Stop } from "./stops.ts";
import { toneOf } from "./pass.ts";
import { pass } from "./shading.ts";
import { bars, histogram } from "./tones.ts";

const code = (level: string, count: number) => ramped(count) + `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return c.a * ink(ramp(${level}, 0.0));
}`;
const strip = { width: 266, height: 76 }, room = { x: 14, y: 8, w: strip.width - 28, h: 38 }, bar = { y: 50, h: 15 }, needle = 18;

const shaded = (values: readonly (Color | null)[], names: readonly string[], stops: Table<number>) => ramp(values, names, stops, { ends: true });
const stopped = ({ stops, colors }: Pick<NonNullable<ReturnType<typeof ramp>>, "stops" | "colors">) => stops.map((at, i): Stop => [at, ...colors[i]]);

export default node({
  name: "Recolor",
  description: "Give a picture new colors from dark to bright, or a number its color between them",
  tags: ["gradient map", "tritone", "duotone", "colorama", "false color", "heat map", "lookup", "tint", "palette", "ramp", "black and white", "grayscale", "monochrome", "sepia", "vintage", "desaturate", "lut", "color lookup", "colour",
    "two colors", "posterize"],
  accent: "#ff8fa8",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M3.5 15.5V11" stroke="#9d7bff" stroke-width="3.4"/><path d="M9 15.5V7" stroke="#ff8fa8" stroke-width="3.4"/><path d="M14.5 15.5V2.5" stroke="#ffd27a" stroke-width="3.4"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to recolor.", { role: "optional" }),
    place: input(number(), 0.5, "Where to pick a color: 0 is the first, 1 the last."),
    color: variadic(color(), fresh, "A new color; the first replaces the dark parts, the last the bright ones.", { min: 2, role: "optional" }),
  },
  outputs: context => ({
    image: output(texture(), "The recolored picture."),
    color: output(color(seeThrough(context) ? 4 : 3), "The color at the place."),
  }),
  labels: { inputs: { color: (i, count) => i === 0 ? "Dark" : i === count - 1 ? "Bright" : "Color " + i } },
  types: {} as { data: { slide: { readonly i: number } } },
  config: { stops: {} as Table<number> },
  validate: { stops: stopsRule },
  execute(context) {
    const { inputs, names, config } = context, { image, place } = inputs, shade = shaded(inputs.color, names.color, config.stops);
    if (!shade) return null;
    const [r, g, b, a] = colorAt(stopped(shade), clamp(place ?? 0)), picked: Vector3 | Vector4 = seeThrough(context) ? [r, g, b, a] : [r, g, b];
    return { color: place === null ? null : picked, image: image && pass({ size: image, inputs: { image, colors: inked(shade.colors), stops: Float32Array.from(shade.stops) },
      code: code(toneOf(image, "paintedOf(vec4f(c.rgb / max(c.a, 1e-5), 1))"), shade.colors.length) }) };
  },
  actions: {
    pick: ({ start, dx, moved }) => ({ place: moved(clamp(start.place ?? 0), dx, 1 / room.w, { min: 0, max: 1 }) }),
    slide({ start, names, data: { i }, dx, moved }) {
      const shade = shaded(start.color, names.color, start.stops);
      if (!dx || !shade || i >= shade.used.length) return {};
      const { used, stops } = shade, held = dx > 0 ? stops.lastIndexOf(stops[i]) : stops.indexOf(stops[i]);
      const next = moved(stops[held], dx, 1 / room.w, { min: stops[held - 1] ?? 0, max: stops[held + 1] ?? 1 });
      return { stops: { ...start.stops, [used[held]]: next } };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, image = ports.image.value, wired = ports.place.connected, loose = !wired && !ports.image.connected;
    const place = wired || loose ? instruments.sample(context, "place") : null;
    const shade = shaded(ports.color.map(({ value }) => value), ports.color.map(({ name }) => name), config.stops);
    const counts = image && mediaError(image) === null ? histogram(image, "Level") : null, x = (level: number) => room.x + room.w * level;
    const beads = shade ? shade.used.map((_, i) => ({ at: [x(shade.stops[i]), bar.y + bar.h / 2] as const, color: shade.colors[i] })) : [];
    const face = instruments.face(strip.width, strip.height, p => {
      const { draw } = p, foot = room.y + room.h;
      p.well(0, 0, strip.width, strip.height);
      if (!shade) return;
      const stops = stopped(shade);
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
      const steps = finer([[0, ...shade.colors[0]], ...stops, [1, ...shade.colors[shade.colors.length - 1]]]);
      steps.slice(1).forEach(([to, ...next], i) => {
        const [from, ...last] = steps[i];
        if (to > from) draw.rect(x(from), bar.y, x(to) - x(from), bar.h, { fill: gp.linear(gp.hex(last), gp.hex(next), 90) });
      });
      if (place !== null) {
        const at = x(clamp(place));
        p.line(at, needle, at, bar.y + bar.h, "#ffffff", 1.6);
        p.bead(at, needle, 6.5, wired, instruments.amber);
        if (loose) p.ways(at, needle, 6.5, instruments.amber);
      }
      for (const { at, color } of beads) drop(p, at, color, 8.5, false);
    }).children([
      ...loose && place !== null ? [instruments.grip([x(clamp(place)), needle], "pick").cursor("ew-resize")] : [],
      ...beads.map(({ at }, i) => instruments.grip(at, "slide", { i }).cursor("ew-resize")),
    ]);
    const lamp = instruments.face(strip.width, 48, p => {
      p.well(0, 0, strip.width, 48);
      const fill = instruments.colorHex(outputs.color);
      if (fill) p.draw.checks(6, 6, strip.width - 12, 36, 6), p.draw.rect(6, 6, strip.width - 12, 36, { radius: 2, fill });
    });
    return [
      ui.ports(ports.place.connected && !ports.image.connected ? ui.fixed(strip.width, 48, lamp) : instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ui.ports(ui.fixed(strip.width, strip.height, face), { input: "place", output: "color" }),
      instruments.colorList(context, "color", { width: strip.width, min: 2 }),
    ];
  },
});
