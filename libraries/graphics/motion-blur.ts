import { gp, input, instruments, node, number, output, texture, ui, union, vector, type Picture, type Tools, type Vector2 } from "@gemma/core";
import { filled, vectors } from "@gemma/core/internal.ts";
import { hub, pin } from "./board.ts";
import { later } from "./pass.ts";
import { lever, middle } from "./ring.ts";
import { smearer } from "./smear.ts";
import { stream } from "./stream.ts";
import { measured, pushOf, reachOf } from "./warp.ts";

const { atan2, cos, hypot, sin } = Math, full = 100, { plus, times } = vectors;
const line = smearer("input motion: vec2f;\nfn moved(at: vec2f, t: f32) -> vec2f { return at + t * motion; }\n");
const tipOf = ([x, y]: Vector2, image: Picture): Vector2 => {
  const length = hypot(x, y), long = lever.armOf(length, image), way: Vector2 = length ? [x / length, -y / length] : [1, 0];
  return times(way, long);
};

export default node({
  name: "Motion Blur",
  description: "Smear a picture along a line, or every pixel along its own motion",
  tags: ["directional blur", "linear blur", "speed", "streaks", "shutter", "vector blur", "movement", "smear", "angle", "fast"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="12.4" cy="9" r="3.6" fill="currentColor" stroke="none"/><path d="M1.6 9H6.6" stroke-opacity=".7"/><path d="M4 5.6H8.6M4 12.4H8.6" stroke-opacity=".45"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to smear."),
    motion: input(union(vector(2, { unit: "px" }), texture()), [120, 0], "How far and which way it smears, in pixels, or a motion map for every pixel."),
    amount: input(number({ unit: "%" }), 1, "How much of the motion counts, where 1 is all of it."),
  },
  outputs: { image: output(texture(), "The smeared picture.") },
  execute(given) {
    if (!filled(given)) return null;
    const { image, motion, amount } = given;
    if ("width" in motion) {
      return { image: !amount ? image : later(image, [motion], () => {
        const [across, down] = reachOf(motion, image, [amount, amount]), by = measured(motion) ? 1 : full;
        return stream(image, pushOf(motion), [by * across, -by * down]);
      }) };
    }
    const [x, y] = motion.map(n => n * amount);
    return { image: line(image, hypot(x, y), { motion: [x, -y] }) };
  },
  actions: {
    aim({ start: { image, motion }, dx, dy, settled }) {
      if (!image || !motion || "width" in motion || !dx && !dy) return {};
      const [x, y] = plus(tipOf(motion, image), [dx, dy]), long = hypot(x, y), unit = lever.radiusOf(long, image) / long;
      const aimed: Vector2 = unit ? [settled(x * unit, unit, [0]), settled(-y * unit, unit, [0])] : [0, 0];
      return { motion: aimed };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value, motion = instruments.sample(context, "motion"), locked = ports.motion.connected;
    const shown = image && motion && !("width" in motion), [x, y] = middle, away = shown ? tipOf(motion, image) : null, color = locked ? instruments.mint : instruments.amber;
    const tip = away ? plus(middle, away) : middle, angle = away ? atan2(away[1], away[0]) : 0;
    const arrow = away ? {
      paint(p: Tools) {
        p.guide(gp.trail([[x - away[0], y - away[1]], tip]), color, 2);
        hub(p, middle, color);
        p.head(tip[0] + 8.5 * cos(angle), tip[1] + 8.5 * sin(angle), angle, color);
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: [instruments.grip(tip, !locked && "aim")],
    } : {};
    return [
      ui.ports(instruments.picturePanel(outputs.image, arrow), { input: "image", output: "image" }),
      motion && "width" in motion ? ui.ports(ui.readout("Motion of every pixel"), { input: "motion" }) : ui.vector("motion", ["Across", "Up"], { step: 1 }),
      ui.number("amount", { min: 0 }),
    ];
  },
});
