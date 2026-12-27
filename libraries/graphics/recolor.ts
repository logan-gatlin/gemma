import { color, input, node, number, optional, output, texture, typeOf, type Color, type Sets, type Table } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row, screen, type Tint } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { colorAt, finer, fresh, inked, ramp, ramped, rgbaColor, stopsSetting, type Stop } from "./stops.ts";
import { later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass } from "./shading.ts";
import { bars, histogram } from "./tones.ts";

const code = (level: string) => ramped + `input image: texture;
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return c.a * ink(ramp(${level}, 0.0));
}`;
const colored = "paintedOf(vec4f(c.rgb / max(c.a, 1e-5), 1))";
const width = 266, height = 92, rim = 15, span = width - 2 * rim, bar = 58;

const shaded = (values: readonly (Color | null | undefined)[], names: readonly string[], stops: Table<number>) => ramp(values, names, stops, { ends: true });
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
  settings: { stops: stopsSetting },
  inputs: {
    image: input(optional(texture()), null, "The picture to recolor."),
    place: input(number(), 0.5, "Where to pick a color: 0 is the first, 1 the last.", { label: "Number" }),
    color: (i, count) => input(i < 2 ? color() : optional(color()), fresh(i), "A new color; the first replaces the dark parts, the last the bright ones.", { label: i === 0 ? "Dark" : i === count - 1 ? "Bright" : "Color " + i }),
  },
  outputs: {
    image: output(texture(), "The recolored picture."),
    placeColor: output(rgbaColor, "The color at the place.", { label: "Number's color" }),
  },
  execute({ image, place, color, stops }) {
    foreseePass(() => tonesOf(colored).map(code));
    const colors = Object.values(color), shade = shaded(colors, Object.keys(color), stops);
    if (!shade) return null;
    const picked = colorAt(stopped(shade), clamp(place ?? 0));
    return {
      placeColor: place === null ? null : picked,
      image: image ? later(image, [image], () => pass(code(toneOf(image, colored)), { image, ...inked(shade.colors, shade.stops) }).image) : null,
    };
  },
  display({ image, place, color, stops }, last) {
    const shade = shaded(Object.values(color), Object.keys(color), stops), counts = image && histogram(image, "Level");
    const x = (t: number) => rim + span * t, connected = !!typeOf("image");
    const strip = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!shade) return p.show(null, 0, 0, width, height);
      const points = stopped(shade), { colors, used, stops: positions } = shade;
      counts?.forEach((level, i) => {
        if (level) p.rect(x(i / bars), bar - 4 - level * 43, span / bars + 0.3, level * 43, colorAt(points, (i + 0.5) / bars).slice(0, 3));
      });
      p.show([0, 0, 0, 0], rim - 1, bar - 1, span + 2, 22, { type: rgbaColor });
      const steps = finer([[0, ...colors[0]], ...points, [1, ...colors[colors.length - 1]]]);
      steps.slice(1).forEach(([to, ...next], i) => {
        const [from, ...last] = steps[i];
        if (to > from) p.rect(x(from), bar, x(to) - x(from), 20, [last, next, 90]);
      });
      const grip = (at: number, y: number, color: Tint, onDrag: Sets) => {
        p.circle(at, y, 9, gripLook(14, { onDrag, color, cursor: "ew-resize" }));
      };
      if (place !== null) {
        const at = x(clamp(place)), limits = { min: 0, max: 1 };
        const onDrag: Sets = { place: ({ dx }) => dx ? moved(clamp(place), dx, 1 / span, limits) : place };
        p.path(`M${at - 3.5} 22h7V${bar - 8}l-2 5h-3l-2 -5Z`, { fill: colorAt(points, clamp(place)), stroke: "bright", width: 1.4 });
        p.rect(at - 7.5, 18, 15, 5, { fill: "steel", radius: 1.5 });
        p.rect(at - 5, 6, 10, 12, { fill: "#ffb45c", radius: 4.5, lift: 2 });
        p.rect(0, 0, width, bar - 4, { cursor: "ew-resize", onDrag: { place: ({ from, dx }) => moved(0, from.x - rim + dx, 1 / span, limits) } });
        p.rect(at - 11, 0, 22, bar + 3, { cursor: "ew-resize", onDrag });
      }
      positions.forEach((at, i) => grip(x(at), bar + 10, colors[i].slice(0, 3), { stops: ({ dx }) => {
        if (!dx) return stops;
        const held = dx > 0 ? positions.lastIndexOf(at) : positions.indexOf(at);
        const next = moved(at, dx, 1 / span, { min: positions[held - 1] ?? 0, max: positions[held + 1] ?? 1 });
        return { ...stops, [used[held]]: next };
      } }));
    });
    const picture = { input: "image", output: "image" };
    return plate(connected && screen(last.image, { width, height: 154 }).ports(picture), connected ? strip : strip.ports(picture),
      row(field("place").width(90), field(">placeColor").width(width - 97)), field("color"));
  },
});
