import { array, color, gp, instruments, literal, mediaError, role, texture, ui, union, variadic } from "@gemma/core";
import { drop, places, rgba } from "./gradient.js";
import { pass } from "./pass.js";
import { bars, histogram } from "./tones.js";

const code = count => `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let level = brightnessOf(vec4f(displayRGB(c.rgb / max(c.a, 1e-5)), 1));
  var color = settings.colors[0];
  for (var i = 1; i < ${count}; i++) {
    let start = settings.stops[i - 1].x;
    if (level > start) {
      color = mix(settings.colors[i - 1], settings.colors[i], saturate((level - start) / max(settings.stops[i].x - start, 1e-6)));
    }
  }
  return c.a * color.a * vec4f(linearRGB(color.rgb), 1);
}`;
const { abs, max, min, round } = Math;
const plain = [[0, 0, 0, 1], [1, 1, 1, 1]];
const inks = (values, connected) => Object.keys(values).filter(name => /^color\d+$/.test(name) && (values[name] !== null || connected.includes(name)));
const strip = { width: 266, height: 76 }, room = { x: 14, y: 8, w: strip.width - 28, h: 38 }, bar = { y: 50, h: 15 };
const reach = 12;

function gradient(names, values, stops) {
  const used = names.filter(name => values[name] !== null);
  if (names.length && !used.length) return null;
  const colors = used.length ? used.map(name => rgba(values[name])) : plain;
  return { used, colors, stops: places(stops, used.length ? used : ["", " "], { ends: true }) };
}

function colorAt({ colors, stops }, level) {
  const next = stops.findIndex(stop => stop >= level);
  if (next < 1) return colors.at(next);
  const t = (level - stops[next - 1]) / (stops[next] - stops[next - 1]);
  return colors[next].map((n, i) => colors[next - 1][i] * (1 - t) + n * t);
}

export default {
  name: "Recolor",
  description: "Give the dark, middle and bright parts of a picture their own colors",
  tags: ["gradient map", "lookup", "ramp", "tint", "tritone", "duotone", "colorama", "false color", "heat map", "palette", "black and white", "grayscale", "monochrome", "desaturate", "lut", "color lookup"],
  accent: "#ff8fa8",
  icon: `<svg viewBox="0 0 18 18" fill="none">
    <path d="M3.5 15.5V11" stroke="#9d7bff" stroke-width="3.4"/><path d="M9 15.5V7" stroke="#ff8fa8" stroke-width="3.4"/><path d="M14.5 15.5V2.5" stroke="#ffd27a" stroke-width="3.4"/>
  </svg>`,
  inputs: { image: texture(), color: role("optional", variadic(color(), { items: "color", min: 0 })) },
  outputs: { image: texture() },
  labels: { inputs: { color: (i, count) => count === 1 ? "Color" : i === 0 ? "Dark" : i === count - 1 ? "Bright" : "Color " + i } },
  config: { color: [], stops: {} },
  validate: { color: array(union(color(), literal(null))), stops: stops => !!stops && Object.values(stops).every(n => n >= 0 && n <= 1) },
  execute({ inputs, config, connected }) {
    const { image } = inputs, shade = gradient(inks(inputs, connected), inputs, config.stops);
    if (!image || !shade) return null;
    const { width, height } = image.texture, { colors, stops } = shade;
    return { image: pass({ width, height, images: [image], code: code(colors.length),
      settings: { colors, stops: stops.map(stop => [stop]) } }) };
  },
  actions: {
    slide({ start, inputs, connected, from, dx, shift }) {
      const shade = gradient(inks(inputs, connected), inputs, start.stops);
      if (!dx || !(shade?.used.length > 1)) return {};
      const { used, stops } = shade, press = from.x * strip.width, away = stops.map(stop => abs(room.x + stop * room.w - press));
      const near = min(...away);
      if (near > reach) return {};
      const place = stops[away.indexOf(near)], held = dx > 0 ? stops.lastIndexOf(place) : stops.indexOf(place);
      const moved = place + dx * strip.width / room.w * (shift ? 0.1 : 1);
      const next = max(stops[held - 1] ?? 0, min(stops[held + 1] ?? 1, moved));
      return { stops: { ...start.stops, [used[held]]: round(1000 * next) / 1000 } };
    },
  },
  display(context) {
    const { ports, output, config } = context, image = ports.image.value, values = Object.fromEntries(Object.keys(ports).map(name => [name, ports[name].value]));
    const connected = Object.keys(ports).filter(name => ports[name].connected), shade = gradient(inks(values, connected), values, config.stops);
    const counts = image && mediaError(image) === null ? histogram(image) : null, x = level => room.x + room.w * level;
    const beads = shade?.used.length > 1 ? shade.used.map((name, i) => ({ at: [x(shade.stops[i]), bar.y + bar.h / 2], color: shade.colors[i] })) : [];
    const face = instruments.face(strip.width, strip.height, p => {
      const { draw } = p, foot = room.y + room.h;
      p.well(0, 0, strip.width, strip.height);
      if (counts && shade) {
        let top = "";
        counts.forEach((level, i) => {
          const left = x(i / bars), high = level * room.h, [r, g, b] = colorAt(shade, (i + 0.5) / bars);
          if (high) draw.rect(left, foot - high, room.w / bars + 0.3, high, { fill: gp.hex([r, g, b]) });
          top += `${i ? "L" : "M"}${(left + room.w / bars / 2).toFixed(1)} ${(foot - high).toFixed(1)}`;
        });
        p.path(top, "#9fb0b1a0", 1);
      }
      if (!shade) return;
      const { colors, stops } = shade;
      draw.rect(room.x - 1, bar.y - 1, room.w + 2, bar.h + 2, { radius: 2, fill: "#0a0f11" });
      if (colors.some(color => color[3] < 1)) draw.checks(room.x, bar.y, room.w, bar.h, 5);
      const piece = (from, to, a, b) => {
        if (to > from) draw.rect(x(from), bar.y, x(to) - x(from), bar.h, { fill: gp.linear(gp.hex(a), gp.hex(b), 90) });
      };
      piece(0, stops[0], colors[0], colors[0]);
      stops.slice(1).forEach((stop, i) => piece(stops[i], stop, colors[i], colors[i + 1]));
      piece(stops.at(-1), 1, colors.at(-1), colors.at(-1));
      for (const { at, color } of beads) drop(p, at, color, 8.5);
    }).children(beads.map(({ at: [x, y] }) => gp.div().absolute().left(x - reach).top(y - reach).size(2 * reach).cursor("ew-resize")));
    if (beads.length) face.onDrag(ui.action("slide"));
    return [
      ui.ports(instruments.picturePanel(output("image")), { input: "image", output: "image" }),
      ui.fixed(strip.width, strip.height, face),
      instruments.colorList(context, "color", { width: strip.width }),
    ];
  },
};
