import { gp, input, instruments, node, number, output, texture, ui } from "@gemma/core";
import { clamp, filled } from "@gemma/core/internal.ts";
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
const { abs, log2, max, sign } = Math;
const steepest = 10, least = 1e-6;
const spanOf = (black: number, white: number) => abs(white - black) < least ? least : white - black;

const rail = 86, row = instruments.jack, chart = { width: 180, height: 3 * row }, full = { x: 11, y: 7, w: chart.width - 22, h: chart.height - 33 }, short = { ...full, y: full.y + 11, h: full.h - 11 };

const keys = ["black", "gamma", "white"] as const, shades = ["#14191b", "#8d9798", "#fbfcf8"];
const placesOf = ({ black, gamma, white }: Record<typeof keys[number], number>) => [black, black + (white - black) * 0.5 ** gamma, white];

export default node({
  name: "Levels",
  description: "Set what counts as black, white and middle gray in a picture",
  tags: ["brightness", "gamma", "contrast", "black point", "white point", "threshold", "color correction", "histogram", "invert", "negative", "grade", "color grading", "adjustment layer", "exposure",
    "brighten", "darken", "too dark"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11.5C4 11.5 4.6 3 7.4 3s2.8 5 4.6 5 2.4 3.5 4.2 3.5Z" fill="currentColor" fill-opacity=".35"/><path d="m3.4 13.6 1.7 2.6H1.7ZM14.6 13.6l1.7 2.6h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
  types: {} as { data: { slide: { readonly low: number; readonly high: number } } },
  inputs: {
    image: input(texture(), null, "The picture to change."),
    black: input(number(), 0, "What becomes black: everything this dark or darker, from 0 to 1, or a distance in a depth map."),
    gamma: input(number({ min: 1 / steepest, max: steepest, step: 0.01 }), 1, "How bright the middle tones are; above 1 is brighter."),
    white: input(number(), 1, "What becomes white: everything this bright or brighter, from 0 to 1, or a distance in a depth map."),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  execute({ image, black, gamma, white }) {
    foreseePass(() => [code]);
    foreseePass(() => tonesOf().map(counted), { format: "r32f" });
    if (!image || black === null || gamma === null || white === null) return null;
    const values = { image, black, span: spanOf(black, white), gamma };
    return { image: later(image, [image], () => (holdsNumbers(kindOf(image)) ? shaded(counted(toneOf(image)), values, { format: "r32f" }) : pass(code, values)).image) };
  },
  actions: {
    slide({ connected, start: values, data: { low, high }, from, dx, moved }) {
      const free = keys.filter(key => !connected.includes(key));
      if (!dx || !filled(values, ...keys)) return {};
      const wide = high - low, places = placesOf(values).map(place => clamp((place - low) / wide)), press = (from.x - full.x) / full.w;
      const away = (key: typeof keys[number]) => {
        const i = keys.indexOf(key);
        return abs(places[i] - press) - (i === 1 ? 0 : 0.002) - 0.001 * sign(dx) * sign(i - 1);
      };
      const key = free.sort((a, b) => away(a) - away(b))[0];
      if (!key) return {};
      const at = low + wide * places[keys.indexOf(key)], unit = wide / full.w;
      if (key !== "gamma") return { [key]: moved(at, dx, unit, { min: low, max: high }) };
      const part = (way: number) => (at + way * unit - values.black) / spanOf(values.black, values.white);
      return { gamma: moved(values.gamma, dx, way => -log2(max(1e-9, part(way)))) };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value;
    const values = instruments.samples(context, keys), known = filled(values);
    const { low, high, counts } = image && instruments.faultOf(image) === null ? survey(image) : { low: 0, high: 1, counts: null }, wide = high - low;
    const numeric = !!image && holdsNumbers(kindOf(image)), room = numeric ? short : full, places = known ? placesOf(values) : [];
    const x = (value: number) => room.x + room.w * clamp((value - low) / wide), foot = room.y + room.h, fixed = keys.every(key => ports[key].connected);
    const scope = instruments.face(chart.width, chart.height, p => {
      const { draw } = p, { grid, amber, mint } = instruments;
      p.well(0, 0, chart.width, chart.height);
      p.graticule(room.x, room.y, room.x + room.w, foot, 4, 2);
      if (counts) draw.path(skyline(counts, room), { fill: "#7fcfba" });
      if (numeric) [low, high].forEach((end, i) => p.text(instruments.markText(end), room.x + i * room.w, room.y - 4, instruments.low, 11, i ? "end" : "start"));
      if (known) {
        let line = "";
        for (let i = 0; i <= 60; i++) {
          const value = low + wide * i / 60, part = clamp((value - values.black) / spanOf(values.black, values.white));
          line += `${i ? "L" : "M"}${x(value).toFixed(1)} ${(foot - room.h * part ** (1 / values.gamma)).toFixed(1)}`;
        }
        p.guide(line, fixed ? mint : amber);
      }
      draw.rect(room.x, foot + 4, room.w, 6, { radius: 1, fill: gp.linear("#000000", "#ffffff", 90), stroke: grid, strokeWidth: 0.8 });
      for (const i of [1, 0, 2]) if (known) {
        const at = x(places[i]), top = foot + 6, locked = ports[keys[i]].connected;
        const tip = (grow: number) => `M${at} ${top - grow}L${at + 6 + grow} ${top + 11 + grow}H${at - 6 - grow}Z`;
        draw.path(tip(1.4), { fill: locked ? mint : "#e8eeec" });
        draw.path(tip(0), { fill: shades[i] });
      }
    });
    if (known) scope.cursor("ew-resize").onDrag(!fixed && ui.action("slide", { low, high }));
    const field = (key: typeof keys[number], i: number) => ui.number(key, {
      width: rail, height: row, inset: 26, ...key === "gamma" ? {} : numeric ? { step: gp.roundUp(wide / 200) } : { format: "percentage" },
      sign: ({ draw, height }, { color }) => draw.path(`M10 ${height / 2 + 6}l6 -11l6 11Z`, { fill: shades[i], stroke: color, strokeWidth: 1.2 }),
    });
    return [
      ui.ports(instruments.picturePanel(outputs.image), { input: "image", output: "image" }),
      ui.row([ui.column(keys.map(field), { gap: "joined" }), ui.fixed(chart.width, chart.height, scope)], { gap: "joined" }),
    ];
  },
});
