import { gp, input, instruments, number, texture, ui } from "@gemma/core";
import { grip, pin } from "./board.js";
import { lens } from "./lens.js";
import { paintedOf } from "./pass.js";
import { armOf, middle, polar, radiusOf, slack } from "./ring.js";

const { cos, max, min, PI, round, sin } = Math;
const cornersOf = blades => blades < 3 ? 0 : min(12, round(blades));
const at = (length, angle) => [middle[0] - length * sin(angle * PI / 180), middle[1] - length * cos(angle * PI / 180)];
const least = 16;

export default {
  name: "Lens Blur",
  description: "Put a picture out of focus like a camera does, all of it or as far as a map says",
  tags: ["bokeh", "depth of field", "defocus", "camera blur", "tilt shift", "iris", "aperture", "out of focus", "focus", "rack focus", "hexagon", "disc blur"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <circle cx="9" cy="9" r="7.2"/><path d="M9 5.2 12.3 7.1V10.9L9 12.8 5.7 10.9V7.1Z" fill="currentColor" fill-opacity=".35"/><path d="M9 5.2 14.6 4.4M12.3 7.1 15.7 11.7M12.3 10.9 10.1 16.1M9 12.8 3.4 13.6M5.7 10.9 2.3 6.3M5.7 7.1 7.9 1.9"/>
  </svg>`,
  inputs: {
    image: texture(), radiusMap: texture(), radius: input(number(), 30),
    rotation: input(number(), 0), highlights: input(number(), 4),
  },
  config: { blades: 6 },
  validate: { blades: number() },
  outputs: { image: texture() },
  pixels: ["image"],
  execute({ inputs: { image, radiusMap, radius, rotation, highlights }, config: { blades }, connected }) {
    if ([image, radius, rotation, highlights].includes(null) || radiusMap === null && connected.includes("radiusMap")) return null;
    return { image: lens(image, radius, { map: radiusMap && paintedOf(radiusMap), blades, rotation, highlights }) };
  },
  actions: {
    pull({ start, inputs, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const fine = shift ? 0.1 : 1, long = max(least, armOf(start.radius, inputs.image)), [x, y] = at(long, start.rotation).map((n, i) => n - middle[i]);
      const { grown, angle } = polar([x, y], [x + dx * 26 * fine, y + dy * 26 * fine]), length = long + grown, rotation = start.rotation - angle * 180 / PI;
      return {
        radius: !grown ? start.radius : length <= least ? 0 : radiusOf(length, inputs.image),
        rotation: length < 4 ? start.rotation : round(rotation - 360 * round(rotation / 360)),
      };
    },
  },
  display(context) {
    const { ports, output, config } = context, image = ports.image.value, corners = cornersOf(config.blades);
    const [radius, rotation] = ["radius", "rotation"].map(key => instruments.sample(context, key));
    const shown = image && radius !== null && rotation !== null, locked = ports.radius.connected || ports.rotation.connected;
    const color = locked ? instruments.ivory : instruments.amber, long = shown && max(least, armOf(radius, image)), tip = shown && at(long, rotation);
    const iris = shown && {
      paint(p) {
        const [x, y] = middle, points = Array.from({ length: corners }, (_, i) => at(long, rotation + 360 * i / corners));
        const hole = corners ? gp.trail(points, true) : `M${x - long} ${y}a${long} ${long} 0 0 1 ${2 * long} 0a${long} ${long} 0 0 1 ${-2 * long} 0Z`;
        p.path(hole, slack, 4.4);
        p.path(hole, color, 1.8);
        p.path(`M${x} ${y}L${tip.join(" ")}`, slack, 4);
        p.path(`M${x} ${y}L${tip.join(" ")}`, color, 1.8);
        p.draw.circle(x, y, 3.4, { fill: slack });
        p.draw.circle(x, y, 2.4, { fill: color });
        if (!locked) for (const side of [0, 1]) {
          const angle = (180 * side - 90 - rotation) * PI / 180;
          p.head([tip[0] + 9 * cos(angle), tip[1] + 9 * sin(angle)], angle, color);
        }
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: locked ? [] : [grip(tip, "pull", 13)],
    };
    return [
      instruments.mount(instruments.picturePanel(output("image"), iris || {}), { image: middle[1] - 30, radiusMap: middle[1] + 30 }, { image: middle[1] }),
      ui.number("radius", { unit: "px", min: 0, step: 1 }),
      ui.row([
        ui.number("blades", { format: "integer", min: 0, max: 12, step: 1 }),
        ui.number("rotation", { unit: "°", step: 1 }),
      ]),
      ui.number("highlights", { unit: "×", min: 1, step: 0.1 }),
    ];
  },
};
