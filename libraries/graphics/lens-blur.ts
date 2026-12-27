import { gp, input, node, number, optional, output, setting, texture, typeOf, type Pull, type Vector2 } from "@gemma/core";
import { filled, vectors } from "@gemma/core/internal.ts";
import { field, moved, plate, row } from "@gemma/ui";
import { cornersOf, lens } from "./lens.ts";
import { paintedOf } from "./pass.ts";
import { grip, guide, lever, middle, polar, preview } from "./ring.ts";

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
  settings: { blades: setting(number({ min: 0, max: 12, step: 1 }), 6) },
  inputs: {
    image: input(texture(), null, "The picture to put out of focus."),
    radiusMap: input(optional(texture()), null, "Where to blur: black stays sharp, white blurs in full."),
    radius: input(number({ min: 0, unit: "px" }), 30, "How large a point of light grows, in pixels."),
    rotation: input(number({ unit: "°" }), 0, "How far the shape of the spots is turned, in degrees."),
    highlights: input(number({ min: 1, step: 0.1, unit: "×" }), 4, "How many times brighter bright points shine in the blur."),
  },
  outputs: { image: output(texture(), "The blurred picture.") },
  execute(given) {
    const { blades } = given;
    if (!filled(given, "image", "radius", "rotation", "highlights") || given.radiusMap === null) return null;
    const { image, radiusMap, radius, rotation, highlights } = given;
    return { image: lens(image, radius, { map: radiusMap && paintedOf(radiusMap), blades, rotation, highlights }) };
  },
  display({ radius, rotation, blades }, { image }) {
    const face = preview(image, p => {
      if (!image || radius === null || rotation === null) return;
      const iris = lever(image), long = iris.arm(radius), tip = at(long, rotation), corners = cornersOf(blades);
      const points = Array.from({ length: corners }, (_, i) => at(long, rotation + 360 * i / corners));
      const path = corners ? gp.trail(points, true) : gp.oval(middle, long);
      guide(p, path + gp.trail([middle, tip]), !!typeOf("radius") && !!typeOf("rotation"), middle);
      const old = minus(tip, middle), way = ({ dx, dy }: Pull) => polar(old, plus(old, [dx, dy]));
      grip(p, tip, {
        radius: pull => { const { grown } = way(pull); return grown ? iris.radius(long + grown) : undefined; },
        rotation: pull => moved(rotation, -way(pull).angle * 180 / PI, 1, { stops: 45 }),
      });
    }).ports({ input: "image", at: 0.3 }).ports({ input: "radiusMap", at: 0.7 }).ports({ output: "image" });
    return plate(face, field("radius", { step: 1 }),
      row(field("blades").width(129), field("rotation", { step: 1, label: "" }).width(130)), field("highlights"));
  },
});
