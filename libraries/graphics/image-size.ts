import { type Picture, type Vector2 } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";

const width = 232, height = 150, rule = { stroke: "quiet", width: 1.2 }, digits = { size: 16, color: "cable" };

type Row = {
  /** The picture to measure. */
  image: Picture | null;
};

type Result = {
  /** The width and height of the picture, in pixels. */
  size: Vector2 | null;
};

export default class ImageSize {
  static meta = {
    name: "Image Size",
    description: "Tell how many pixels wide and high a picture is",
    tags: ["pixels", "dimensions", "measure", "resolution", "width", "height", "aspect ratio", "info", "extent"],
    accent: "#b7c4ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 2H11.5V9.5H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14.8H11.5M2 13v3.6M11.5 13v3.6M15.6 2V9.5M13.8 2h3.6M13.8 9.5h3.6"/>
    </svg>`,
  };

  execute(given: readonly Row[]): Result[] {
    return given.map(({ image }) => ({ size: image && [image.width, image.height] }));
  }

  display({ image }: Row) {
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!image) return p.show(null, 0, 0, width, height);
      const [x, y, w, h] = p.show(image, 12, 11, width - 84, height - 50).box, right = x + w, bottom = y + h;
      p.rect(x, y, w, h, { stroke: "bright", width: 1.4 });
      p.path(`M${x} ${bottom + 5}v9M${right} ${bottom + 5}v9M${x} ${bottom + 9.5}H${right}`, rule);
      p.path(`M${right + 5} ${y}h9M${right + 5} ${bottom}h9M${right + 9.5} ${y}V${bottom}`, rule);
      p.show(String(image.width), x + w / 2, bottom + 25, undefined, undefined, digits);
      p.show(String(image.height), right + 19, y + h / 2, undefined, undefined, { ...digits, align: "start" });
    }).ports({ input: "image", output: "size" }));
  }
}
