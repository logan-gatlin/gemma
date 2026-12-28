import { any, color, input, number, optional, output, texture, typeOf, union, type Color, type Kind, type Picture, type Sets, type Table, type Vector4 } from "@gemma/core";
import { clamp, kindsOf, node, oneOf } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row, screen } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { band, colorAt, fresh, handlesSetting, inked, ramp, ramped, opaque, stopsPort, type Listed, type Stop } from "./stops.ts";
import { isPicture, later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass } from "./shading.ts";
import { bars, histogram } from "./tones.ts";

const code = (level: string) => ramped + `input image: texture;
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return c.a * ink(ramp(${level}, 0.0));
}`;
const colored = "paintedOf(vec4f(c.rgb / max(c.a, 1e-5), 1))";
const width = 266, height = 92, rim = 15, span = width - 2 * rim, bar = 58;

const shaded = (color: Table<Color | null | undefined>, handles: Table<number>, stops: Listed, title?: string) => ramp(Object.values(color), Object.keys(color), handles, stops, { ends: true, title });
const stopped = ({ stops, colors }: Pick<NonNullable<ReturnType<typeof ramp>>, "stops" | "colors">) => stops.map((at, i): Stop => [at, ...colors[i]]);

let last: { color: Table<Color | null | undefined>; handles: Table<number>; stops: Listed; shade: ReturnType<typeof shaded>; ramp: readonly Stop[] } | undefined;
function palette(color: Table<Color | null | undefined>, handles: Table<number>, stops: Listed) {
  if (last && last.color === color && last.handles === handles && last.stops === stops) return last;
  const shade = shaded(color, handles, stops, "Color"), found = { color, handles, stops, shade, ramp: shade ? stopped(shade) : [] };
  if (Object.isFrozen(color)) last = found;
  return found;
}

function resultOf() {
  const kinds = kindsOf(typeOf("value"));
  if (!kinds.length) return oneOf<Picture | Vector4>([texture(), color()]);
  if (kinds.some(({ type }) => type === "any")) return any() as Kind<Picture | Vector4>;
  const pictured = new Set(kinds.map(({ type }) => type === "texture"));
  return oneOf<Picture | Vector4>([...pictured].map(picture => picture ? texture() : color()));
}

export default node({
  whole: "each",
  name: "Recolor",
  description: "Turn dark to bright, or 0 to 1, into a row of colors",
  tags: ["gradient map", "tritone", "duotone", "colorama", "false color", "heat map", "lookup", "tint", "palette", "ramp", "black and white", "grayscale", "monochrome", "sepia", "vintage", "desaturate", "lut", "color lookup", "colour",
    "two colors", "posterize"],
  accent: "#ff8fa8",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M3.5 15.5V11" stroke="#9d7bff" stroke-width="3.4"/><path d="M9 15.5V7" stroke="#ff8fa8" stroke-width="3.4"/><path d="M14.5 15.5V2.5" stroke="#ffd27a" stroke-width="3.4"/>
  </svg>`,
  settings: { handles: handlesSetting },
  inputs: {
    value: input(union(texture(), number()), 0.5, "A picture to recolor, or a number: 0 gives the first color, 1 the last."),
    stops: stopsPort,
    color: (i, count) => input(i < 2 ? color() : optional(color()), fresh(i), "A new color; the first replaces the dark parts, the last the bright ones.", { label: i === 0 ? "Dark" : i === count - 1 ? "Bright" : "Color " + i }),
  },
  outputs: () => ({ result: output(resultOf(), "The recolored picture, or the color of the number.") }),
  execute({ value, color, stops, handles }) {
    foreseePass(() => tonesOf(colored).map(code));
    const { shade, ramp } = palette(color, handles, stops);
    if (!shade || value === null) return null;
    if (!isPicture(value)) return { result: colorAt(ramp, clamp(value)) };
    return { result: later(value, [value], () => pass(code(toneOf(value, colored)), { image: value, ...inked(shade.colors, shade.stops) }).image) };
  },
  display({ value, color, stops, handles }, { result }) {
    const shade = shaded(color, handles, stops), counts = isPicture(value) ? histogram(value, "Level") : null;
    const x = (t: number) => rim + span * t, pictured = isPicture(value) || value === null && kindsOf(typeOf("value")).some(({ type }) => type === "texture");
    const strip = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!shade) return p.show(null, 0, 0, width, height);
      const points = stopped(shade), { colors, used, stops: positions } = shade;
      counts?.forEach((level, i) => {
        if (level) p.rect(x(i / bars), bar - 4 - level * 43, span / bars + 0.3, level * 43, opaque(colorAt(points, (i + 0.5) / bars)));
      });
      band(p, shade, rim, bar, span, 20);
      if (typeof value === "number") {
        const place = clamp(value), at = x(place), limits = { min: 0, max: 1 };
        const onDrag: Sets = { value: ({ dx }) => dx ? moved(place, dx, 1 / span, limits) : value };
        p.path(`M${at - 3.5} 22h7V${bar - 8}l-2 5h-3l-2 -5Z`, { fill: colorAt(points, place), stroke: "bright", width: 1.4 });
        p.rect(at - 7.5, 18, 15, 5, { fill: "steel", radius: 1.5 });
        p.rect(at - 5, 6, 10, 12, { fill: "#ffb45c", radius: 4.5, lift: 2 });
        p.rect(0, 0, width, bar - 4, { cursor: "ew-resize", onDrag: { value: ({ from, dx }) => moved(0, from.x - rim + dx, 1 / span, limits) } });
        p.rect(at - 11, 0, 22, bar + 3, { cursor: "ew-resize", onDrag });
      }
      if (stops) return positions.forEach((at, i) => p.circle(x(at), bar + 10, 5, { fill: opaque(colors[i]), stroke: "cable", width: 2 }));
      positions.forEach((at, i) => p.circle(x(at), bar + 10, 9, gripLook(14, { color: opaque(colors[i]), cursor: "ew-resize", onDrag: { handles: ({ dx }) => {
        if (!dx) return handles;
        const held = dx > 0 ? positions.lastIndexOf(at) : positions.indexOf(at);
        const next = moved(at, dx, 1 / span, { min: positions[held - 1] ?? 0, max: positions[held + 1] ?? 1 });
        return { ...handles, [used[held]]: next };
      } } })));
    });
    return plate(pictured && screen(result, { width, height: 154 }).ports({ input: "value", output: "result" }), strip.ports({ input: "stops" }),
      !pictured && row(field("value").width(90), field("result").width(width - 97)), field("color"));
  },
});
