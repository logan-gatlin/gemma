import { gp, input, instruments, node, number, output, texture, ui, type Picture, type Port, type Tools, type Vector2 } from "@gemma/core";
import { pin } from "./board.ts";
import { middle } from "./ring.ts";
import { spread } from "./spread.ts";

const { abs, cos, max, min, PI, sign, sin, sqrt } = Math;
const still = 38, room = { wider: 26, thinner: 32 }, [x, y] = middle;
const largest = (image: Picture) => max(image.texture.width, image.texture.height) / 2;
const reachOf = (amount: number, image: Picture) => still + sign(amount) * (amount > 0 ? room.wider : room.thinner) * sqrt(min(1, abs(amount) / largest(image)));
const amountOf = (reach: number, image: Picture) => {
  const way = max(-1, min(1, (reach - still) / (reach > still ? room.wider : room.thinner)));
  return sign(way) * way * way * largest(image);
};
const open = PI / 4;
const at = (r: number, turn: number): Vector2 => [x + r * cos(turn), y + r * sin(turn)];
const arc = (r: number, sweep: 0 | 1) => `${r} ${r} 0 0 ${sweep} ${at(r, sweep ? open : -open).join(" ")}`;
const dashes = Array.from({ length: 6 }, (_, i) => gp.trail([i, i + 0.55].map(n => at(still, (2 * n / 5.55 - 1) * open)))).join("");

function edges(ports: { readonly image: Port<Picture>; readonly amount: Port }, amount: number | null) {
  const image = ports.image.value, locked = ports.amount.connected, { amber, ivory, mint } = instruments;
  if (amount === null || !image) return {};
  const reach = reachOf(amount, image), color = locked ? mint : amber;
  return {
    paint(p: Tools) {
      if (amount) p.draw.path(`M${at(still, -open).join(" ")}A${arc(still, 1)}L${at(reach, open).join(" ")}A${arc(reach, 0)}Z`, { fill: color + "60" });
      p.guide(dashes, ivory);
      p.guide(`M${at(reach, -open).join(" ")}A${arc(reach, 1)}`, color, 1.8);
      if (!locked) p.ways(x + reach, y, 6.5, color);
      pin(p, [x + reach, y], { locked, dot: amber });
    },
    grips: [instruments.grip([x + reach, y], !locked && "pull")],
  };
}

export default node({
  name: "Thicken",
  description: "Make the shapes and bright parts of a picture or mask wider, or with a minus thinner, with round edges",
  tags: ["dilate", "offset", "erode", "expand", "contract", "choke", "spread", "grow", "shrink", "thin", "bold", "stroke", "outline", "minimax", "simple choker", "matte choker", "maximum", "minimum", "edge", "halo", "fringe", "mask", "matte",
    "thicker", "fatter"],
  accent: "#ff9ec4",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3" fill="currentColor" stroke="none"/><path d="M9 3.6V1.4M9 16.6V14.4M3.6 9H1.4M16.6 9H14.4M5.2 5.2 3.6 3.6M12.8 5.2l1.6-1.6M5.2 12.8l-1.6 1.6M12.8 12.8l1.6 1.6"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to widen or thin."),
    amount: input(number({ unit: "px" }), 10, "How far the edges move outward, in pixels; below 0 they move inward."),
  },
  outputs: { image: output(texture(), "The changed picture.") },
  execute({ inputs: { image, amount } }) {
    if (!image || amount === null) return null;
    return { image: amount ? spread(image, amount) : image };
  },
  actions: {
    pull({ start: { image, amount }, dx, moved }) {
      if (!image || amount === null) return {};
      const reach = reachOf(amount, image);
      return { amount: moved(amount, dx, way => amountOf(reach + way, image), { stops: [0] }) };
    },
  },
  display(context) {
    const { ports, outputs } = context;
    return [
      ui.ports(instruments.picturePanel(outputs.image, edges(ports, instruments.sample(context, "amount"))), { input: "image", output: "image" }),
      ui.number("amount", { step: 1 }),
    ];
  },
});
