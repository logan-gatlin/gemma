import { all, type Color, type Handler, type Picture, type Several, type Table } from "@gemma/core";
import { clamp, internal, kindsOf, mapColumn, raw, rowKeys, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row, screen } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { band, colorAt, fresh, inked, ramp, ramped, opaque, type Listed, type Stop } from "./stops.ts";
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

type Swatches = Several<Color | null, 2>;
const stopped = ({ stops, colors }: Pick<NonNullable<ReturnType<typeof ramp>>, "stops" | "colors">) => stops.map((at, i): Stop => [at, ...colors[i]]);

type Row<T> = {
  /** A picture to recolor, or a number: 0 gives the first color, 1 the last. */
  value: T | null;
  /** Where each color lies from 0 to 1, instead of the handles. */
  stops?: readonly (number | null)[] | null;
  /** A new color; the first replaces the dark parts, the last the bright ones. */
  color: Swatches;
};

type Result<T> = {
  /** The recolored picture, or the color of the number. */
  result: (T extends Picture ? Picture : Color) | null;
};

export default class Recolor<T extends Picture | number> {
  static meta = {
    name: "Recolor",
    description: "Turn dark to bright, or 0 to 1, into a row of colors",
    tags: ["gradient map", "tritone", "duotone", "colorama", "false color", "heat map", "lookup", "tint", "palette", "ramp", "black and white", "grayscale", "monochrome", "sepia", "vintage", "desaturate", "lut", "color lookup", "colour",
      "two colors", "posterize"],
    accent: "#ff8fa8",
    icon: `<svg viewBox="0 0 18 18" fill="none">
      <path d="M3.5 15.5V11" stroke="#9d7bff" stroke-width="3.4"/><path d="M9 15.5V7" stroke="#ff8fa8" stroke-width="3.4"/><path d="M14.5 15.5V2.5" stroke="#ffd27a" stroke-width="3.4"/>
    </svg>`,
  };
  value = 0.5;
  static [internal] = {
    defaultValue(name: string) {
      if (/^color\d+$/.test(name)) return fresh(Number(name.slice(5)));
    },
  };
  color: Color[] = [fresh(0), fresh(1)];
  handles: Table<number> = {};

  execute(given: readonly Row<T>[]): readonly Result<T>[] {
    const { handles } = this, names = rowKeys("color");
    let last: { color: Swatches; stops: Listed; shade: ReturnType<typeof ramp>; ramp: readonly Stop[] } | undefined;
    const palette = (color: Swatches, stops: Listed) => {
      if (last && last.color === color && last.stops === stops) return last;
      const shade = ramp(color, names, handles, stops, { ends: true, title: "Color" });
      return last = { color, stops, shade, ramp: shade ? stopped(shade) : [] };
    };
    const mapped = mapColumn<Recolor<T>>(given, "value", ({ color, stops }) => {
      const values = raw("value");
      if (!values || values.width !== 0 || !(values.data instanceof Float64Array)) return null;
      const { shade, ramp } = palette(color, stops);
      if (!shade) return null;
      const result = new Float64Array(given.length * 4);
      for (let i = 0; i < given.length; i++) result.set(colorAt(ramp, clamp(values.data[i])), i * 4);
      return { result };
    });
    if (mapped) return mapped;
    if (given.length) foreseePass(() => tonesOf(colored).map(code));
    return given.map(({ value, color, stops }) => {
      const { shade, ramp } = palette(color, stops);
      if (!shade || value === null) return { result: null };
      if (!isPicture(value)) return { result: colorAt(ramp, clamp(value)) };
      const image: Picture = value;
      return { result: later(image, [image], () => pass(code(toneOf(image, colored)), { image, ...inked(shade.colors, shade.stops) }).image) };
    }) as Result<T>[];
  }

  display({ value, color, stops }: Row<T>) {
    const { outputs, index } = all<Recolor<T>>(), { result } = outputs[index] ?? {};
    const { handles } = this;
    const shade = ramp(color, rowKeys("color"), handles, stops, { ends: true }), counts = isPicture(value) ? histogram(value, "Level") : null;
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
        const onDrag: Handler = ({ dx }) => ({ value: dx ? moved(place, dx, 1 / span, limits) : value });
        p.path(`M${at - 3.5} 22h7V${bar - 8}l-2 5h-3l-2 -5Z`, { fill: colorAt(points, place), stroke: "bright", width: 1.4 });
        p.rect(at - 7.5, 18, 15, 5, { fill: "steel", radius: 1.5 });
        p.rect(at - 5, 6, 10, 12, { fill: "#ffb45c", radius: 4.5, lift: 2 });
        p.rect(0, 0, width, bar - 4, { cursor: "ew-resize", onDrag: ({ from, dx }) => ({ value: moved(0, from.x - rim + dx, 1 / span, limits) }) });
        p.rect(at - 11, 0, 22, bar + 3, { cursor: "ew-resize", onDrag });
      }
      if (stops) return positions.forEach((at, i) => p.circle(x(at), bar + 10, 5, { fill: opaque(colors[i]), stroke: "cable", width: 2 }));
      positions.forEach((at, i) => p.circle(x(at), bar + 10, 9, gripLook(14, { color: opaque(colors[i]), cursor: "ew-resize", onDrag: ({ dx }) => {
        if (!dx) return { handles };
        const held = dx > 0 ? positions.lastIndexOf(at) : positions.indexOf(at);
        const next = moved(at, dx, 1 / span, { min: positions[held - 1] ?? 0, max: positions[held + 1] ?? 1 });
        return { handles: { ...handles, [used[held]]: next } };
      } })));
    });
    const colors = field("color");
    color.forEach((_, i) => colors.ports({ input: "color" + i, label: i === 0 ? "Dark" : i === color.length - 1 ? "Bright" : "Color " + i }));
    return plate(pictured && screen(result, { width, height: 154 }).ports({ input: "value", output: "result" }), strip.ports({ input: "stops" }),
      !pictured && row(field("value").width(90), field("result").width(width - 97)), colors);
  }
}
