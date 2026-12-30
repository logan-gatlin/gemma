import { plugged } from "@gemma/core/internal.ts";
import { all, gp, type Picture, type Vector2, type Pixels } from "@gemma/core";
import { field, moved, plate } from "@gemma/ui";
import { grip, guide, middle, preview } from "./ring.ts";
import { spread } from "./spread.ts";

const { abs, cos, max, min, PI, sign, sin, sqrt } = Math;
const still = 38, room = { wider: 26, thinner: 32 }, [x, y] = middle;
const largest = (image: Picture) => max(image.width, image.height) / 2;
const reachOf = (amount: number, image: Picture) => still + sign(amount) * (amount > 0 ? room.wider : room.thinner) * sqrt(min(1, abs(amount) / largest(image)));
const amountOf = (reach: number, image: Picture) => {
  const way = max(-1, min(1, (reach - still) / (reach > still ? room.wider : room.thinner)));
  return sign(way) * way * way * largest(image);
};
const open = PI / 4;
const at = (r: number, turn: number): Vector2 => [x + r * cos(turn), y + r * sin(turn)];
const arc = (r: number, sweep: 0 | 1) => `${r} ${r} 0 0 ${sweep} ${at(r, sweep ? open : -open).join(" ")}`;
const dashes = Array.from({ length: 6 }, (_, i) => gp.trail([i, i + 0.55].map(n => at(still, (2 * n / 5.55 - 1) * open)))).join("");

type Row = {
  /** The picture to widen or thin. */
  image: Picture | null;
  /** How far the edges move outward, in pixels; below 0 they move inward. */
  amount: Pixels | null;
};

type Result = {
  /** The changed picture. */
  image: Picture | null;
};

export default class Thicken {
  static meta = {
    name: "Thicken",
    description: "Make the shapes and bright parts of a picture or mask wider, or with a minus thinner, with round edges",
    tags: ["dilate", "offset", "erode", "expand", "contract", "choke", "spread", "grow", "shrink", "thin", "bold", "stroke", "outline", "minimax", "simple choker", "matte choker", "maximum", "minimum", "edge", "halo", "fringe", "mask", "matte",
      "thicker", "fatter"],
    accent: "#ff9ec4",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="9" cy="9" r="3" fill="currentColor" stroke="none"/><path d="M9 3.6V1.4M9 16.6V14.4M3.6 9H1.4M16.6 9H14.4M5.2 5.2 3.6 3.6M12.8 5.2l1.6-1.6M5.2 12.8l-1.6 1.6M12.8 12.8l1.6 1.6"/>
    </svg>`,
  };
  amount: Pixels = 10;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ image, amount }) => {
      if (!image || amount === null) return { image: null };
      return { image: spread(image, amount) };
    });
  }

  display({ amount }: Row) {
    const { outputs, index } = all<Thicken>(), { image } = outputs[index] ?? {};
    const face = preview(image, p => {
      if (!image || amount === null) return;
      const reach = reachOf(amount, image), locked = plugged("amount");
      if (amount) p.path(`M${at(still, -open).join(" ")}A${arc(still, 1)}L${at(reach, open).join(" ")}A${arc(reach, 0)}Z`,
        { fill: locked ? "cable" : "hand", opacity: 0.38 });
      p.path(dashes, { stroke: "bright", width: 1.6 });
      guide(p, `M${at(reach, -open).join(" ")}A${arc(reach, 1)}`, locked);
      grip(p, [x + reach, y], "amount", ({ dx }) => {
        const way = reach + dx - still;
        return { amount: !dx ? amount : abs(way) < 3 ? 0 : moved(0, way, amountOf(still + way, image) / way) };
      });
    }).ports({ input: "image", output: "image" });
    return plate(face, field("amount", { step: 1 }));
  }
}
