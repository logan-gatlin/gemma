import { input, instruments, number, texture, ui } from "@gemma/core";
import { grip, pin } from "./board.js";
import { middle, slack } from "./ring.js";
import { spread } from "./spread.js";

const { abs, cos, max, min, PI, sign, sin, sqrt } = Math;
const still = 38, room = { wider: 26, thinner: 32 }, [x, y] = middle;
const largest = image => max(image.texture.width, image.texture.height) / 2;
const reachOf = (amount, image) => still + sign(amount) * (amount > 0 ? room.wider : room.thinner) * sqrt(min(1, abs(amount) / largest(image)));
const amountOf = (reach, image) => {
  const way = max(-1, min(1, (reach - still) / (reach > still ? room.wider : room.thinner)));
  return sign(way) * way * way * largest(image);
};
const open = PI / 4;
const at = (r, turn) => [x + r * cos(turn), y + r * sin(turn)];
const arc = (r, sweep) => `${r} ${r} 0 0 ${sweep} ${at(r, sweep ? open : -open).join(" ")}`;
const dashes = Array.from({ length: 6 }, (_, i) => [i, i + 0.55].map(n => at(still, (2 * n / 5.55 - 1) * open)));

function edges(ports, amount) {
  const image = ports.image.value, locked = ports.amount.connected, { amber, ivory, mint } = instruments;
  if (amount === null || !image) return {};
  const reach = reachOf(amount, image), color = locked ? mint : amber;
  return {
    paint(p) {
      if (amount) p.draw.path(`M${at(still, -open).join(" ")}A${arc(still, 1)}L${at(reach, open).join(" ")}A${arc(reach, 0)}Z`, { fill: color + "60" });
      for (const line of dashes) {
        p.line(...line.flat(), slack, 3.4);
        p.line(...line.flat(), ivory, 1.6);
      }
      const edge = `M${at(reach, -open).join(" ")}A${arc(reach, 1)}`;
      p.path(edge, slack, 4);
      p.path(edge, color, 1.8);
      if (locked) return;
      p.ways([x + reach, y], 6.5, color);
      pin(p, [x + reach, y], { dot: amber });
    },
    grips: locked ? [] : [grip([x + reach, y], "pull", 13)],
  };
}

export default {
  name: "Thicken",
  description: "Make the shapes and bright parts of a picture or mask wider, or with a minus thinner, with round edges",
  tags: ["dilate", "erode", "expand", "contract", "choke", "spread", "grow", "shrink", "thin", "bold", "outline", "stroke", "minimax", "simple choker", "matte choker", "maximum", "minimum", "edge", "halo", "fringe", "offset", "mask", "matte"],
  accent: "#ff9ec4",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="3" fill="currentColor" stroke="none"/><path d="M9 3.6V1.4M9 16.6V14.4M3.6 9H1.4M16.6 9H14.4M5.2 5.2 3.6 3.6M12.8 5.2l1.6-1.6M5.2 12.8l-1.6 1.6M12.8 12.8l1.6 1.6"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to widen or thin."],
    amount: input(number(), 10, "How far the edges move outward, in pixels; below 0 they move inward."),
  },
  outputs: { image: [texture(), "The changed picture."] },
  pixels: ["image"],
  execute({ inputs: { image, amount } }) {
    if (!image || amount === null) return null;
    return { image: amount ? spread(image, amount) : image };
  },
  actions: {
    pull({ start: { amount }, inputs: { image }, dx, moved }) {
      if (!image) return {};
      const reach = reachOf(amount, image);
      return { amount: moved(amount, dx, way => amountOf(reach + way, image), { stops: [0] }) };
    },
  },
  display(context) {
    const { ports, output } = context;
    return [
      ui.ports(instruments.picturePanel(output("image"), edges(ports, instruments.sample(context, "amount"))), { input: "image", output: "image" }),
      ui.number("amount", { unit: "px", step: 1 }),
    ];
  },
};
