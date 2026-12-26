import { filled, gp, input, instruments, node, number, output, texture, ui, vectors, type Tools, type Vector2 } from "@gemma/core";
import { hub, pin } from "./board.ts";
import { cornersOf, lens } from "./lens.ts";
import { paintedOf } from "./pass.ts";
import { heads, lever, middle, polar } from "./ring.ts";

const { cos, PI, sin } = Math;
const { minus, plus } = vectors;
const at = (length: number, angle: number): Vector2 => [middle[0] - length * sin(angle * PI / 180), middle[1] - length * cos(angle * PI / 180)];

export default node({
  name: "Lens Blur",
  description: "Put a picture out of focus like a camera does, all of it or as far as a map says",
  tags: ["bokeh", "depth of field", "defocus", "camera blur", "tilt shift", "out of focus", "iris", "aperture", "focus", "rack focus", "hexagon", "disc blur", "background blur"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <circle cx="9" cy="9" r="7.2"/><path d="M9 5.2 12.3 7.1V10.9L9 12.8 5.7 10.9V7.1Z" fill="currentColor" fill-opacity=".35"/><path d="M9 5.2 14.6 4.4M12.3 7.1 15.7 11.7M12.3 10.9 10.1 16.1M9 12.8 3.4 13.6M5.7 10.9 2.3 6.3M5.7 7.1 7.9 1.9"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to put out of focus."),
    radiusMap: input(texture(), null, "Where to blur: black stays sharp, white blurs in full.", { role: "optional" }),
    radius: input(number(), 30, "How large a point of light grows, in pixels."),
    rotation: input(number(), 0, "How far the shape of the spots is turned, in degrees."),
    highlights: input(number(), 4, "How many times brighter bright points shine in the blur."),
  },
  config: { blades: 6 },
  validate: { blades: number() },
  outputs: { image: output(texture(), "The blurred picture.") },
  execute({ inputs, config: { blades }, connected }) {
    if (!filled(inputs, "image", "radius", "rotation", "highlights") || inputs.radiusMap === null && connected.includes("radiusMap")) return null;
    const { image, radiusMap, radius, rotation, highlights } = inputs;
    return { image: lens(image, radius, { map: radiusMap && paintedOf(radiusMap), blades, rotation, highlights }) };
  },
  actions: {
    pull({ config, start: { image, radius, rotation }, dx, dy, moved, turned }) {
      if (!image || radius === null || rotation === null || !dx && !dy) return {};
      const long = lever.armOf(radius, image), old = minus(at(long, rotation), middle), { grown, angle } = polar(old, plus(old, [dx, dy]));
      return {
        radius: moved(radius, grown, way => lever.radiusOf(long + way, image)),
        ...angle && { rotation: turned(rotation - angle * 180 / PI, config.rotation) },
      };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, image = ports.image.value, corners = cornersOf(config.blades);
    const { radius, rotation } = instruments.samples(context, ["radius", "rotation"]);
    const long = image && radius !== null && lever.armOf(radius, image), tip = long && rotation !== null && at(long, rotation), locked = ports.radius.connected && ports.rotation.connected;
    const color = locked ? instruments.mint : instruments.amber;
    const iris = tip && {
      paint(p: Tools) {
        const points = Array.from({ length: corners }, (_, i) => at(long, rotation + 360 * i / corners));
        p.guide((corners ? gp.trail(points, true) : gp.oval(middle, long)) + gp.trail([middle, tip]), color, 1.8);
        hub(p, middle, color);
        heads(p, tip, (-90 - rotation) * PI / 180, !ports.radius.connected, !ports.rotation.connected);
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: [instruments.grip(tip, !locked && "pull")],
    };
    return [
      instruments.mount(instruments.picturePanel(outputs.image, iris || {}), { image: middle[1] - 30, radiusMap: middle[1] + 30 }, { image: middle[1] }),
      ui.number("radius", { unit: "px", min: 0, step: 1 }),
      ui.row([
        ui.number("blades", { format: "integer", min: 0, max: 12, step: 1 }),
        ui.number("rotation", { unit: "°", step: 1 }),
      ]),
      ui.number("highlights", { unit: "×", min: 1, step: 0.1 }),
    ];
  },
});
