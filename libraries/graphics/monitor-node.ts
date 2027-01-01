import { gp, type Names, type Range, type Step } from "@gemma/core";
import { plate } from "@gemma/ui";
import type { Row } from "./screen.ts";

type Size = readonly [Range<90, 4096> & Step<1>, Range<90, 4096> & Step<1>] & Names<["Width", "Height"]>;
const rim = 9, chin = 19;
const side = (n: number) => Math.max(90, Math.min(4096, Math.round(n)));

export default class Monitor {
  static meta = {
    name: "Monitor",
    description: "Watch a picture or film on the canvas. Drag the lower right corner to resize",
    tags: ["display", "preview", "view", "viewer", "screen", "big", "watch", "video", "picture"],
    accent: "#b7c4ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="1.4" y="2.7" width="15.2" height="12.6" rx="1.7" fill="currentColor" fill-opacity=".2"/>
      <path d="M4.4 8V5.7H7M11 12.3h2.6V10"/>
    </svg>`,
  };

  size: Size = [768, 432];

  execute({}: Row) {}

  display({ image }: Partial<Row>) {
    const [w, h] = this.size, width = w + 2 * rim, height = h + rim + chin;
    const face = gp.canvas(({ draw }) => {
      draw.rect(0, 0, width, height, { radius: 8, fill: gp.linear("#475157", "#ffffff") });
      draw.rect(1, 1, width - 2, height - 2, { radius: 7, fill: gp.linear("#9ca6a9", "#343b40"), stroke: "#171e22" });
      draw.rect(2, 2, width - 4, height - 5, { radius: 6, fill: gp.linear("#383f43", "#202629") });
      draw.rect(rim - 2, rim - 2, w + 4, h + 4, { radius: 2, fill: gp.linear("#050809", "#545d61") });
      draw.rect(rim - 1, rim - 1, w + 2, h + 2, { fill: "#07090a" });
      if (image) {
        const { box: [x, y, wide, tall] } = gp.fit(image, { x: rim, y: rim, width: w, height: h });
        draw.image(image, x, y, wide, tall);
      }
      for (const reach of [4, 8, 12]) {
        const x = width - 6, y = height - 5;
        draw.line(x - reach, y, x, y - reach, { width: 1.5, color: "#697378", round: true });
        draw.line(x - reach, y - 1, x, y - reach - 1, { width: 1.5, color: "#0d1114", round: true });
      }
    }, { width, height });
    const corner = gp.div().absolute().right(0).bottom(0).size(28).cursor("ResizeUpLeftDownRight").onDrag({
      size: ({ x, y, from }) => [side(w + x - from.x), side(h + y - from.y)],
    });
    return plate(gp.div().relative().size(width, height).children([face, corner]).ports({ input: "image" }));
  }
}
