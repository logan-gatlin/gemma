import { input, instruments, number, texture, ui } from "@gemma/core";
import { grip, pin } from "./board.js";
import { middle, slack } from "./ring.js";
import { spread } from "./spread.js";

const { abs, max, min, sign, sqrt } = Math;
const still = 38, room = { wider: 26, thinner: 32 }, [x, y] = middle;
const largest = image => max(image.texture.width, image.texture.height) / 2;
const reachOf = (amount, image) => still + sign(amount) * (amount > 0 ? room.wider : room.thinner) * sqrt(min(1, abs(amount) / largest(image)));
const amountOf = (reach, image) => {
  const way = max(-1, min(1, (reach - still) / (reach > still ? room.wider : room.thinner)));
  return sign(way) * way * way * largest(image);
};
const circle = r => `M${x - r} ${y}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1 ${-2 * r} 0Z`;
const dashes = Array.from({ length: 24 }, (_, i) => [i, i + 0.5].map(n => [x + still * Math.cos(n * Math.PI / 12), y + still * Math.sin(n * Math.PI / 12)]));

function edges(ports, amount) {
  const image = ports.image.value, locked = ports.amount.connected, { amber, ivory, mint } = instruments;
  if (amount === null || !image) return {};
  const reach = reachOf(amount, image), color = locked ? mint : amber;
  return {
    paint(p) {
      if (amount) p.draw.path(circle(max(still, reach)) + circle(min(still, reach)), { fill: color + "38" });
      for (const line of dashes) {
        p.line(...line.flat(), slack, 3.4);
        p.line(...line.flat(), ivory, 1.6);
      }
      p.path(circle(reach), slack, 4);
      p.path(circle(reach), color, 1.8);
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
  inputs: { image: texture(), amount: input(number(), 10) },
  outputs: { image: texture() },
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
