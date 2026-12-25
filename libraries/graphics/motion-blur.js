import { input, instruments, number, texture, ui, union, vector } from "@gemma/core";
import { grip, pin } from "./board.js";
import { height, largest, middle, slack } from "./ring.js";
import { smearer } from "./smear.js";
import { stream } from "./stream.js";
import { pushOf, reachOf } from "./warp.js";

const { abs, atan2, cos, hypot, max, min, PI, round, sin, sqrt } = Math;
const arm = height / 2 - 14, full = 100;
const line = smearer("fn moved(at: vec2f, t: f32) -> vec2f { return at + t * settings.motion; }\n");
const armOf = (length, image) => arm * sqrt(min(1, length / largest(image)));
const lengthOf = (long, image) => largest(image) * min(1, long / arm) ** 2;
const tipOf = ([x, y], image) => {
  const length = hypot(x, y), long = max(12, armOf(length, image)), way = length ? [x / length, -y / length] : [1, 0];
  return way.map(n => n * long);
};

export default {
  name: "Motion Blur",
  description: "Smear a picture along a line, or every pixel along its own motion",
  tags: ["directional blur", "linear blur", "speed", "streaks", "shutter", "vector blur", "movement", "smear", "angle"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="12.4" cy="9" r="3.6" fill="currentColor" stroke="none"/><path d="M1.6 9H6.6" stroke-opacity=".7"/><path d="M4 5.6H8.6M4 12.4H8.6" stroke-opacity=".45"/>
  </svg>`,
  inputs: { image: texture(), motion: input(union(vector(2), texture()), [120, 0]), amount: input(number(), 1) },
  validate: { motion: vector(2) },
  outputs: { image: texture() },
  pixels: ["image"],
  execute({ inputs: { image, motion, amount } }) {
    if ([image, motion, amount].includes(null)) return null;
    if (motion.texture) {
      const [across, down] = reachOf(motion, image.texture, [amount, amount]), by = motion.texture.format === "rg32f" ? 1 : full;
      return { image: amount ? stream(image, pushOf(motion), [by * across, -by * down]) : image };
    }
    const [x, y] = motion.map(n => n * amount);
    return { image: line(image, hypot(x, y), { motion: [x, -y] }) };
  },
  actions: {
    aim({ start, inputs, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const by = 26 * (shift ? 0.1 : 1), [x, y] = tipOf(start.motion, inputs.image).map((n, i) => n + [dx, dy][i] * by);
      const long = hypot(x, y), angle = atan2(-y, x), square = round(angle / (PI / 2)) * PI / 2;
      const way = !shift && abs(angle - square) < 0.06 ? square : angle, length = long < 6 ? 0 : lengthOf(long, inputs.image);
      return { motion: [cos(way), sin(way)].map(n => round(n * length) || 0) };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, motion = instruments.sample(context, "motion"), locked = ports.motion.connected;
    const shown = image && motion && !motion.texture, [x, y] = middle, away = shown && tipOf(motion, image), color = locked ? instruments.ivory : instruments.amber;
    const tip = shown && [x + away[0], y + away[1]], angle = shown && atan2(away[1], away[0]);
    const arrow = shown ? {
      paint(p) {
        const shaft = `M${x - away[0]} ${y - away[1]}L${tip.join(" ")}`;
        p.path(shaft, slack, 4.6);
        p.path(shaft, color, 2);
        p.draw.circle(x, y, 3.4, { fill: slack });
        p.draw.circle(x, y, 2.4, { fill: color });
        p.head([tip[0] + 8.5 * cos(angle), tip[1] + 8.5 * sin(angle)], angle, color);
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: locked ? [] : [grip(tip, "aim", 13)],
    } : {};
    return [
      ui.ports(instruments.picturePanel(output("image"), arrow), { input: "image", output: "image" }),
      motion?.texture ? ui.ports(ui.readout("Motion of every pixel"), { input: "motion" }) : ui.vector("motion", ["Across", "Up"], { unit: "px", step: 1 }),
      ui.number("amount", { format: "percentage", min: 0 }),
    ];
  },
};
