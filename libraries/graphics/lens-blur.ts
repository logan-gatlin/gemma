import { gp, type Vector2, all, type Picture, type Range, type Unit, type Step, type Pixels, type Degrees } from "@gemma/core";
import { filled, vectors, plugged } from "@gemma/core/internal.ts";
import { field, moved, plate } from "@gemma/ui";
import { cornersOf, lens } from "./lens.ts";
import { paintedOf } from "./pass.ts";
import { handle } from "./board.ts";
import { guide, lever, middle, polar, preview } from "./ring.ts";

const { cos, PI, sin } = Math;
const { minus, plus } = vectors;
const at = (length: number, angle: number): Vector2 => [middle[0] - length * sin(angle * PI / 180), middle[1] - length * cos(angle * PI / 180)];

type Row = {
  /** The picture to put out of focus. */
  image: Picture | null;
  /** Where to blur: black stays sharp, white blurs in full. */
  radiusMap?: Picture | null;
  /** How large a point of light grows, in pixels. */
  radius: Pixels<0> | null;
  /** How many sides the spots have; with fewer than 3 they are round. */
  blades: Range<0, 12> & Step<1> | null;
  /** How far the shape of the spots is turned, in degrees. */
  rotation: Degrees | null;
  /** How many times brighter bright points shine in the blur. */
  highlights: Range<1> & Step<0.1> & Unit<"×"> | null;
};

type Result = {
  /** The blurred picture. */
  image: Picture | null;
};

export default class LensBlur {
  static meta = {
    name: "Lens Blur",
    description: "Put a picture out of focus like a camera does, all of it or as far as a map says",
    tags: ["bokeh", "depth of field", "defocus", "camera blur", "tilt shift", "out of focus", "iris", "aperture", "focus", "rack focus", "hexagon", "disc blur", "background blur"],
    accent: "#8ec5ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
      <circle cx="9" cy="9" r="7.2"/><path d="M9 5.2 12.3 7.1V10.9L9 12.8 5.7 10.9V7.1Z" fill="currentColor" fill-opacity=".35"/><path d="M9 5.2 14.6 4.4M12.3 7.1 15.7 11.7M12.3 10.9 10.1 16.1M9 12.8 3.4 13.6M5.7 10.9 2.3 6.3M5.7 7.1 7.9 1.9"/>
    </svg>`,
  };
  radius: Pixels<0> = 30;
  blades: Range<0, 12> & Step<1> = 6;
  rotation: Degrees = 0;
  highlights: Range<1> & Step<0.1> & Unit<"×"> = 4;

  execute(rows: readonly Row[]): Result[] {
    return rows.map(given => {
      if (!filled(given, "image", "radius", "blades", "rotation", "highlights") || given.radiusMap === null) return { image: null };
      const { image, radiusMap, radius, blades, rotation, highlights } = given;
      return { image: lens(image, radius, { map: radiusMap && paintedOf(radiusMap), blades, rotation, highlights }) };
    });
  }

  display({ radius, rotation, blades }: Row) {
    const { outputs, index } = all<LensBlur>(), image = outputs[index]?.image;
    const face = preview(image, p => {
      if (!image || radius === null || blades === null || rotation === null) return;
      const iris = lever(image), long = iris.arm(radius), tip = at(long, rotation), corners = cornersOf(blades);
      const points = Array.from({ length: corners }, (_, i) => at(long, rotation + 360 * i / corners));
      const path = corners ? gp.trail(points, true) : gp.oval(middle, long);
      guide(p, path + gp.trail([middle, tip]), plugged("radius") && plugged("rotation"), middle);
      const old = minus(tip, middle);
      handle(p, tip, { port: ["radius", "rotation"], r: 8, hitRadius: 13, dot: "hand", onDrag: ({ dx, dy }) => {
        const { grown, angle } = polar(old, plus(old, [dx, dy]));
        return { radius: grown ? iris.radius(long + grown) : radius, rotation: moved(rotation, -angle * 180 / PI, 1, { stops: 45 }) };
      } });
    }).ports({ input: "image", at: 0.3 }).ports({ input: "radiusMap", at: 0.7 }).ports({ output: "image" });
    return plate(face, field("radius", { step: 1 }), field("blades"), field("rotation", { step: 1 }), field("highlights"));
  }
}
