import { glance, gp, input, instruments, light, mediaError, number, texture, ui } from "@gemma/core";
import { pass } from "./pass.js";

const code = `fn draw(at: vec2f) -> vec4f {
  let c = lightOf(textureLoad(image0, vec2i(at), 0));
  let part = clamp((displayRGB(c.rgb) - settings.black) / settings.span, vec3f(0), vec3f(100));
  return pictureOf(vec4f(linearRGB(pow(part, vec3f(1.0 / settings.gamma))), c.a));
}`;
const { abs, ceil, log2, max, min, round, sign, sqrt } = Math;
const steepest = 10, least = 1e-6;
const curved = gamma => max(1 / steepest, min(steepest, gamma));
const spanOf = (black, white) => abs(white - black) < least ? least : white - black;

const rail = 86, row = 34, chart = { width: 180, height: 3 * row }, room = { x: 11, y: 7, w: chart.width - 22, h: chart.height - 33 };
const bars = 64;

function histogram(image) {
  const seen = glance(image);
  if (!seen) return null;
  const { width, height, data } = seen, step = ceil(sqrt(width * height / 1e4)), counts = new Float64Array(bars);
  for (let y = 0; y < height; y += step) for (let x = 0, at = 4 * y * width; x < width; x += step, at += 4 * step)
    counts[min(bars - 1, light.brightness(data[at], data[at + 1], data[at + 2]) * bars / 255 | 0)] += data[at + 3];
  const most = max(...counts);
  return most ? counts.map(count => sqrt(count / most)) : null;
}

const keys = ["black", "gamma", "white"], shades = ["#14191b", "#8d9798", "#fbfcf8"];
const placesOf = ({ black, gamma, white }) => [black, black + (white - black) * 0.5 ** curved(gamma), white];

export default {
  name: "Levels",
  description: "Set what counts as black, white and middle gray in a picture",
  tags: ["histogram", "brightness", "contrast", "gamma", "black point", "white point", "invert", "threshold", "curves", "color correction", "grade"],
  accent: "#ffcc77",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11.5C4 11.5 4.6 3 7.4 3s2.8 5 4.6 5 2.4 3.5 4.2 3.5Z" fill="currentColor" fill-opacity=".35"/><path d="m3.4 13.6 1.7 2.6H1.7ZM14.6 13.6l1.7 2.6h-3.4Z" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: { image: texture(), black: input(number(), 0), gamma: input(number(), 1), white: input(number(), 1) },
  outputs: { image: texture() },
  execute({ inputs: { image, black, gamma, white } }) {
    if ([image, black, gamma, white].includes(null)) return null;
    const { width, height } = image.texture;
    return { image: pass({ width, height, images: [image], code, deep: true,
      settings: { black, span: spanOf(black, white), gamma: curved(gamma) } }) };
  },
  actions: {
    slide({ start, connected, inputs, from, dx, shift }) {
      if (!dx) return {};
      const free = keys.filter(key => !connected.includes(key)), values = { ...start, ...Object.fromEntries(connected.map(key => [key, inputs[key]])) };
      if (keys.some(key => values[key] === null)) return {};
      const places = placesOf(values), press = (from.x * chart.width - room.x) / room.w;
      const travel = dx * chart.width / room.w * (shift ? 0.1 : 1);
      const away = key => {
        const i = keys.indexOf(key), at = max(0, min(1, places[i]));
        return abs(at - press) - (i === 1 ? 0 : 0.002) - 0.001 * sign(dx) * sign(i - 1);
      };
      const key = free.sort((a, b) => away(a) - away(b))[0];
      if (!key) return {};
      const at = max(0, min(1, places[keys.indexOf(key)])) + travel;
      if (key !== "gamma") return { [key]: round(1000 * max(0, min(1, at))) / 1000 };
      const part = (at - values.black) / spanOf(values.black, values.white);
      return { gamma: round(100 * curved(-log2(max(1e-9, part)))) / 100 };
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
    const field = (key, i) => ui.ports(instruments.numberFace(context, key, {
      width: rail, height: row, inlineEntry: true, step: 0.01, ...key === "gamma" && { min: 1 / steepest, max: steepest },
    }, (p, { value, color, entry }) => {
      p.well(0, 0, rail, row);
      if (!entry) p.draw.path("M10 22L16 11L22 22Z", { fill: shades[i], stroke: "#a9b7b7", strokeWidth: 1 });
      p.number(value, { x: entry ? 9 : 28, width: rail - (entry ? 18 : 37), size: 14, slots: 1, compact: true, color, entry });
    }), { input: key });
    return [
      ui.ports(instruments.picturePanel(output("image"), instruments.lacking(ports) ?? "—"), { input: "image", output: "image" }),
      ui.row([ui.column(keys.map(field), { gap: "joined" }), ui.fixed(chart.width, chart.height, scope)], { gap: "joined" }),
    ];
  },
};
