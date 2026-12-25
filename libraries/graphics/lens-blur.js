import { gp, input, instruments, number, role, texture, ui, vectors } from "@gemma/core";
import { grip, pin } from "./board.js";
import { lens } from "./lens.js";
import { paintedOf } from "./pass.js";
import { lever, middle, polar, slack } from "./ring.js";

const { cos, min, PI, round, sin } = Math;
const { minus, plus } = vectors;
const cornersOf = blades => blades < 3 ? 0 : min(12, round(blades));
const at = (length, angle) => [middle[0] - length * sin(angle * PI / 180), middle[1] - length * cos(angle * PI / 180)];

export default {
  name: "Lens Blur",
  description: "Put a picture out of focus like a camera does, all of it or as far as a map says",
  tags: ["bokeh", "depth of field", "defocus", "camera blur", "tilt shift", "iris", "aperture", "out of focus", "focus", "rack focus", "hexagon", "disc blur"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <circle cx="9" cy="9" r="7.2"/><path d="M9 5.2 12.3 7.1V10.9L9 12.8 5.7 10.9V7.1Z" fill="currentColor" fill-opacity=".35"/><path d="M9 5.2 14.6 4.4M12.3 7.1 15.7 11.7M12.3 10.9 10.1 16.1M9 12.8 3.4 13.6M5.7 10.9 2.3 6.3M5.7 7.1 7.9 1.9"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to put out of focus."],
    radiusMap: [role("optional", texture()), "Where to blur: black stays sharp, white blurs in full."],
    radius: input(number(), 30, "How large a point of light grows, in pixels."),
    rotation: input(number(), 0, "How far the shape of the spots is turned, in degrees."),
    highlights: input(number(), 4, "How many times brighter bright points shine in the blur."),
  },
  config: { blades: 6 },
  validate: { blades: number() },
  outputs: { image: [texture(), "The blurred picture."] },
  pixels: ["image"],
  execute({ inputs: { image, radiusMap, radius, rotation, highlights }, config: { blades }, connected }) {
    if ([image, radius, rotation, highlights].includes(null) || radiusMap === null && connected.includes("radiusMap")) return null;
    return { image: lens(image, radius, { map: radiusMap && paintedOf(radiusMap), blades, rotation, highlights }) };
  },
  actions: {
    pull({ config, start: { radius, rotation }, inputs: { image }, dx, dy, moved, turned }) {
      if (!image || !dx && !dy) return {};
      const long = lever.armOf(radius, image), old = minus(at(long, rotation), middle), { grown, angle } = polar(old, plus(old, [dx, dy]));
      return {
        radius: moved(radius, grown, way => lever.radiusOf(long + way, image)),
        ...angle && { rotation: turned(rotation - angle * 180 / PI, config.rotation) },
      };
    },
  },
  display(context) {
    const { ports, output, config } = context, image = ports.image.value, corners = cornersOf(config.blades);
    const [radius, rotation] = ["radius", "rotation"].map(key => instruments.sample(context, key));
    const shown = image && radius !== null && rotation !== null, locked = ports.radius.connected || ports.rotation.connected;
    const color = locked ? instruments.ivory : instruments.amber, long = shown && lever.armOf(radius, image), tip = shown && at(long, rotation);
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
