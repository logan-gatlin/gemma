import { all, gp, type Vector2, type Picture, type Unit, type Pixels } from "@gemma/core";
import { filled, vectors, plugged } from "@gemma/core/internal.ts";
import { field, moved, plate, readout } from "@gemma/ui";
import { isPicture, later } from "./pass.ts";
import { grip, guide, lever, middle, preview } from "./ring.ts";
import { extent } from "./size.ts";
import { smearer } from "./smear.ts";
import { stream } from "./stream.ts";
import { measured, pushOf, reachOf } from "./warp.ts";

const { hypot } = Math, full = 100, { plus, times } = vectors;
const line = smearer("input motion: vec2f;\nfn moved(at: vec2f, t: f32) -> vec2f { return at + t * motion; }\n");

type Row = {
  /** The picture to smear. */
  image: Picture | null;
  /** How far and which way it smears, in pixels, or a motion map for every pixel. */
  motion: readonly [Pixels, Pixels] | Picture | null;
  /** How much of the motion counts, where 1 is all of it. */
  amount: Unit<"%"> | null;
};

type Result = {
  /** The smeared picture. */
  image: Picture | null;
};

export default class MotionBlur {
  static meta = {
    name: "Motion Blur",
    description: "Smear a picture along a line, or every pixel along its own motion",
    tags: ["directional blur", "linear blur", "speed", "streaks", "shutter", "vector blur", "movement", "smear", "angle", "fast"],
    accent: "#8ec5ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="12.4" cy="9" r="3.6" fill="currentColor" stroke="none"/><path d="M1.6 9H6.6" stroke-opacity=".7"/><path d="M4 5.6H8.6M4 12.4H8.6" stroke-opacity=".45"/>
    </svg>`,
  };
  motion: readonly [Pixels, Pixels] | Picture = [120, 0];
  amount: Unit<"%"> = 1;

  execute(given: readonly Row[]): Result[] {
    return given.map((row: Row) => {
      if (!filled(row)) return { image: null };
      const { image, motion, amount } = row;
      if ("width" in motion) {
        return { image: !amount ? image : later(image, [motion], () => {
          const [across, down] = reachOf(motion, image, [amount, amount]), by = measured(motion) ? 1 : full;
          return stream(image, pushOf(motion), [by * across, -by * down]);
        }) };
      }
      const [x, y] = motion.map(n => n * amount);
      return { image: line(image, hypot(x, y), { motion: [x, -y] }) };
    });
  }

  display({ motion }: Row) {
    const { outputs, index } = all<MotionBlur>(), { image } = outputs[index] ?? {};
    const face = preview(image, p => {
      if (!image || !motion || isPicture(motion)) return;
      const scale = lever(image), length = hypot(...motion), long = scale.arm(length);
      const way: Vector2 = length ? [motion[0] / length, -motion[1] / length] : [1, 0];
      const away = times(way, long), tip = plus(middle, away);
      guide(p, gp.trail([plus(middle, away, -1), tip]), plugged("motion"), middle);
      grip(p, tip, "motion", ({ dx, dy }) => {
        if (!dx && !dy) return { motion: motion };
        const [x, y] = plus(away, [dx, dy]), arm = hypot(x, y), unit = arm && scale.radius(arm) / arm;
        return { motion: [moved(0, x, unit, { stops: [0] }), moved(0, -y, unit, { stops: [0] })] };
      });
    }).ports({ input: "image", output: "image" });
    const direction = isPicture(motion) ? readout(extent(motion), { color: "cable" }).ports({ input: "motion" })
      : field("motion", { names: ["Across", "Up"], step: 1 });
    return plate(face, direction, field("amount", { min: 0 }));
  }
}
