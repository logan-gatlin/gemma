import { gp, input, instruments, mediaError, number, texture, ui } from "@gemma/core";
import { pass } from "./pass.js";
import { bars, histogram } from "./tones.js";

const code = `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let part = clamp((displayRGB(c.rgb / max(c.a, 1e-5)) - settings.black) / settings.span, vec3f(0), vec3f(100));
  return vec4f(linearRGB(pow(part, vec3f(1.0 / settings.gamma))) * c.a, c.a);
}`;
const { abs, log2, max, min, sign } = Math;
const steepest = 10, least = 1e-6;
const curved = gamma => max(1 / steepest, min(steepest, gamma));
const spanOf = (black, white) => abs(white - black) < least ? least : white - black;

const rail = 86, row = instruments.jack, chart = { width: 180, height: 3 * row }, room = { x: 11, y: 7, w: chart.width - 22, h: chart.height - 33 };

const keys = ["black", "gamma", "white"], shades = ["#14191b", "#8d9798", "#fbfcf8"];
const placesOf = ({ black, gamma, white }) => [black, black + (white - black) * 0.5 ** curved(gamma), white];

export default {
  name: "Levels",
  description: "Set what counts as black, white and middle gray in a picture",
  tags: ["histogram", "brightness", "contrast", "gamma", "black point", "white point", "invert", "threshold", "color correction", "grade", "color grading", "adjustment layer"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11.5C4 11.5 4.6 3 7.4 3s2.8 5 4.6 5 2.4 3.5 4.2 3.5Z" fill="currentColor" fill-opacity=".35"/><path d="m3.4 13.6 1.7 2.6H1.7ZM14.6 13.6l1.7 2.6h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to change."],
    black: input(number(), 0, "What becomes black: everything this dark or darker, from 0 to 1."),
    gamma: input(number(), 1, "How bright the middle tones are; above 1 is brighter."),
    white: input(number(), 1, "What becomes white: everything this bright or brighter, from 0 to 1."),
  },
  outputs: { image: [texture(), "The changed picture."] },
  execute({ inputs: { image, black, gamma, white } }) {
    if ([image, black, gamma, white].includes(null)) return null;
    const { width, height } = image.texture;
    return { image: pass({ width, height, images: [image], code,
      settings: { black, span: spanOf(black, white), gamma: curved(gamma) } }) };
  },
  actions: {
    slide({ start, connected, inputs, from, dx, moved }) {
      if (!dx) return {};
      const free = keys.filter(key => !connected.includes(key)), values = { ...start, ...Object.fromEntries(connected.map(key => [key, inputs[key]])) };
      if (keys.some(key => values[key] === null)) return {};
      const places = placesOf(values), press = (from.x - room.x) / room.w;
      const away = key => {
        const i = keys.indexOf(key), at = max(0, min(1, places[i]));
        return abs(at - press) - (i === 1 ? 0 : 0.002) - 0.001 * sign(dx) * sign(i - 1);
      };
      const key = free.sort((a, b) => away(a) - away(b))[0];
      if (!key) return {};
      const at = max(0, min(1, places[keys.indexOf(key)]));
      if (key !== "gamma") return { [key]: moved(at, dx, 1 / room.w, { min: 0, max: 1 }) };
      const part = way => (at + way / room.w - values.black) / spanOf(values.black, values.white);
      return { gamma: moved(values.gamma, dx, way => curved(-log2(max(1e-9, part(way))))) };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value;
    const values = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)])), known = !Object.values(values).includes(null);
    const counts = image && mediaError(image) === null ? histogram(image) : null, places = known ? placesOf(values) : [];
    const x = part => room.x + room.w * max(0, min(1, part)), foot = room.y + room.h;
    const scope = instruments.face(chart.width, chart.height, p => {
      const { draw, path } = p, { grid, amber } = instruments;
      p.well(0, 0, chart.width, chart.height);
      p.graticule(room.x, room.y, room.x + room.w, foot, 4, 2);
      if (counts) {
        let shape = `M${room.x} ${foot}`;
        counts.forEach((level, i) => { shape += `L${(room.x + (i + 0.5) * room.w / bars).toFixed(1)} ${(foot - level * room.h).toFixed(1)}`; });
        shape += `L${room.x + room.w} ${foot}Z`;
        draw.path(shape, { fill: "#7fcfba" });
      }
      if (known) {
        let line = "";
        for (let i = 0; i <= 60; i++) {
          const part = max(0, min(1, (i / 60 - values.black) / spanOf(values.black, values.white)));
          line += `${i ? "L" : "M"}${x(i / 60).toFixed(1)} ${(foot - room.h * part ** (1 / curved(values.gamma))).toFixed(1)}`;
        }
        path(line, "#0b1013b0", 3.6);
        path(line, amber, 1.6);
      }
      draw.rect(room.x, foot + 4, room.w, 6, { radius: 1, fill: gp.linear("#000000", "#ffffff", 90), stroke: grid, strokeWidth: 0.8 });
      for (const i of [1, 0, 2]) if (known) {
        const at = x(places[i]), top = foot + 6, locked = ports[keys[i]].connected;
        const tip = grow => `M${at} ${top - grow}L${at + 6 + grow} ${top + 11 + grow}H${at - 6 - grow}Z`;
        draw.path(tip(1.4), { fill: locked ? "#6f7c80" : "#e8eeec" });
        draw.path(tip(0), { fill: shades[i] });
      }
    });
    if (known && !keys.every(key => ports[key].connected)) scope.cursor("ew-resize").onDrag(ui.action("slide"));
    const field = (key, i) => ui.number(key, {
      width: rail, height: row, inset: 26, step: 0.01, ...key === "gamma" && { min: 1 / steepest, max: steepest },
      sign: ({ draw, height }, { color }) => draw.path(`M10 ${height / 2 + 6}l6 -11l6 11Z`, { fill: shades[i], stroke: color, strokeWidth: 1.2 }),
    });
    return [
      ui.ports(instruments.picturePanel(output("image")), { input: "image", output: "image" }),
      ui.row([ui.column(keys.map(field), { gap: "joined" }), ui.fixed(chart.width, chart.height, scope)], { gap: "joined" }),
    ];
  },
};
