import { gp, type Pull, type Vector2, all, type Picture, type Range, type Step } from "@gemma/core";
import { clamp, filled, loose, plugged } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, roundUp, row, screen } from "@gemma/ui";
import { guide } from "./ring.ts";
import { holdsNumbers, kindOf, later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass, shaded } from "./shading.ts";
import { skyline, survey } from "./tones.ts";

const lines = `input image: texture;
input black: f32;
input span: f32;
input gamma: f32;
`;
const code = lines + `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  let part = clamp((displayRGB(c.rgb / max(c.a, 1e-5)) - black) / span, vec3f(0), vec3f(100));
  return vec4f(linearRGB(pow(part, vec3f(1.0 / gamma))) * c.a, c.a);
}`;
const counted = (level: string) => lines + `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return vec4f(pow(saturate((${level} - black) / span), 1.0 / gamma));
}`;
const { abs, log2, max } = Math;
const steepest = 10, least = 1e-6;
const spanOf = (black: number, white: number) => abs(white - black) < least ? least : white - black;

const width = 306, rail = 102, chart = { width: width - rail - 7, height: 130 };
const full = { x: 14, y: 9, w: chart.width - 28, h: chart.height - 43 }, short = { ...full, y: full.y + 12, h: full.h - 12 };
const keys = ["black", "gamma", "white"] as const, shades = ["#14191b", "#8d9798", "#fbfcf8"];
const placesOf = ({ black, gamma, white }: Record<typeof keys[number], number>) => [black, black + (white - black) * 0.5 ** gamma, white];

type Row = {
  /** The picture to change. */
  image: Picture | null;
  /** What becomes black: everything this dark or darker, from 0 to 1, or a distance in a depth map. */
  black: number | null;
  /** How bright the middle tones are; above 1 is brighter. */
  gamma: Range<0.1, 10> & Step<0.01> | null;
  /** What becomes white: everything this bright or brighter, from 0 to 1, or a distance in a depth map. */
  white: number | null;
};

type Result = {
  /** The changed picture. */
  image: Picture | null;
};

export default class Levels {
  static meta = {
    name: "Levels",
    description: "Set what counts as black, white and middle gray in a picture",
    tags: ["brightness", "gamma", "contrast", "black point", "white point", "threshold", "color correction", "histogram", "invert", "negative", "grade", "color grading", "adjustment layer", "exposure",
      "brighten", "darken", "too dark"],
    accent: "#ffcc77",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M1.8 11.5C4 11.5 4.6 3 7.4 3s2.8 5 4.6 5 2.4 3.5 4.2 3.5Z" fill="currentColor" fill-opacity=".35"/><path d="m3.4 13.6 1.7 2.6H1.7ZM14.6 13.6l1.7 2.6h-3.4Z" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  black = 0;
  gamma: Range<0.1, 10> & Step<0.01> = 1;
  white = 1;

  execute(rows: readonly Row[]): Result[] {
    foreseePass(() => [code]);
    foreseePass(() => tonesOf().map(counted), { format: "r32f" });
    return rows.map(({ image, black, gamma, white }) => {
      if (!image || black === null || gamma === null || white === null) return { image: null };
      const values = { image, black, span: spanOf(black, white), gamma };
      return { image: later(image, [image], () => (holdsNumbers(kindOf(image)) ? shaded(counted(toneOf(image)), values, { format: "r32f" }) : pass(code, values)).image) };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Levels>(), result = outputs[index]?.image;
    const { image } = given, numeric = !!image && holdsNumbers(kindOf(image)), room = numeric ? short : full;
    const { low, high, counts } = image ? survey(image) : { low: 0, high: 1, counts: null };
    const wide = high - low, foot = room.y + room.h, free = keys.filter(key => !plugged(key));
    const scope = canvas(chart.width, chart.height, p => {
      p.rect(0, 0, chart.width, chart.height, "glass");
      if (numeric) [low, high].forEach((end, i) => p.show(end, room.x + i * room.w / 2, 4, room.w / 2, 16,
        { color: "quiet", size: 12, align: i ? "end" : "start" }));
      for (let i = 0; i <= 4; i++) p.path(`M${room.x + room.w * i / 4} ${room.y}V${foot}`, { stroke: "faint", opacity: 0.42 });
      if (counts) p.path(skyline(counts, room), { fill: "#7fcfba" });
      p.rect(room.x, foot + 4, room.w, 7, ["#000000", "#ffffff", 90]);
      if (!filled(given, ...keys)) return;
      const { black, white, gamma } = given, span = spanOf(black, white), unit = wide / room.w;
      const line = Array.from({ length: 81 }, (_, i): Vector2 => [room.x + room.w * i / 80,
        foot - room.h * clamp((low + wide * i / 80 - black) / span) ** (1 / gamma)]);
      guide(p, gp.trail(line), !free.length);
      const places = placesOf(given).map(value => clamp((value - low) / wide) * room.w);
      const onDrag = ({ from, dx }: Pull) => {
        if (!dx) return;
        const order = dx < 0 ? [0, 2, 1] : [2, 0, 1], distance = (i: number) => abs(places[i] + room.x - from.x);
        const i = order.filter(i => free.includes(keys[i])).sort((a, b) => distance(a) - distance(b))[0];
        if (i === undefined) return;
        const at = low + places[i] * unit;
        if (i !== 1) return { [keys[i]]: moved(at, dx, unit, { min: low, max: high }) };
        const part = (at + dx * unit - black) / span;
        return { gamma: moved(0, -100 * log2(max(1e-9, part)), 0.01, { min: 1 / steepest, max: steepest, stops: [1] }) };
      };
      for (const i of [1, 0, 2]) {
        const at = room.x + places[i], y = foot + 19;
        p.path(`M${at} ${y - 13}l7 9h-14Z`, { fill: "bright", opacity: loose(keys[i]) });
        p.circle(at, y, 8.5, { fill: "handle", color: shades[i], stroke: "quiet", width: 1, onDrag: !plugged(keys[i]) && onDrag, cursor: "ew-resize" });
      }
      p.rect(0, 0, chart.width, chart.height, { cursor: "ew-resize", onDrag });
    });
    const controls = keys.map(key => field(key, key === "gamma" ? {} : numeric ? { step: roundUp(wide / 200) } : { unit: "%" }).size(rail, 34));
    return plate(screen(result, { width, height: 176 }).ports({ input: "image", output: "image" }), row(column(...controls), scope));
  }
}
