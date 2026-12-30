import { all, dense, gp, type Picture, type Several } from "@gemma/core";
import { plural } from "@gemma/core/internal.ts";
import { field, plate, readout } from "@gemma/ui";
import { picture, plot } from "./board.ts";
import { stacked, type Drawing } from "./drawing.ts";
import { isPicture } from "./pass.ts";
import { paint } from "./picture.ts";
import { extent, pixels, type Dimensions } from "./size.ts";

const { ceil, max } = Math;
const table = { width: 264, height: 184 }, area = { x: 11, y: 10, width: 242, height: 138 }, accent = "#7fd6d0";

type Row = {
  /** A drawing to lay on the sheet, from back to front. */
  drawing: Several<readonly (Drawing | null)[] | null>;
  /** The width and height of the new picture, in pixels, or a picture to take them from. */
  size: Dimensions | Picture | null;
};

type Result = {
  /** The sheet as a picture. */
  image: Picture | null;
};

export default class Cel {
  static meta = {
    name: "Cel",
    description: "Lay drawings on a transparent sheet to get an image",
    tags: ["picture", "image", "transparent", "alpha", "texture", "rgba", "render", "rasterize", "frame", "layers", "pixels", "canvas", "resolution"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.5" stroke-linejoin="round">
      <path d="M5.5 2H16V11H5.5Z" stroke="#ffd27a"/><path d="M2 6V16H13" stroke="#7fd6d0"/>
    </svg>`,
  };
  size: Dimensions = [1920, 1080];
  execute(rows: readonly Row[]): Result[] {
    return rows.map(given => {
      const size = pixels(given.size);
      if (!size) return { image: null };
      const [width, height] = size, drawings = stacked(given.drawing);
      return { image: paint(drawings, { width, height }) };
    });
  }

  display({ drawing, size }: Row) {
    const { outputs, index } = all<Cel>(), image = outputs[index]?.image;
    const sheet = pixels(size), { scale, box: [x, y, w, h] } = gp.fit(sheet ?? [1, 1], area);
    const frame = { width: max(3, ceil(w)), height: max(3, ceil(h)) };
    const layers = sheet && image && gp.div().absolute().left(x).top(y).size(w, h).overflowHidden()
      .child(picture(dense(stacked(drawing)), frame, { scale }).left((w - frame.width) / 2).top((h - frame.height) / 2));
    const face = plot({
      ...table, picture: layers,
      sheet({ draw }) {
        draw.rect(0, 0, table.width, table.height, { fill: gp.linear("#556167", "#6f7c81") });
        draw.rect(2, 157, table.width - 4, 23, { fill: gp.linear("#fbfcfb", "#a9b4b7"), shadow: { y: 1, blur: 2, color: "#0b101360" } });
        if (sheet) draw.checks(x, y, w, h, 8);
      },
    }, p => {
      p.rect(5, 5, table.width - 10, table.height - 9, { radius: 4, stroke: "#ffffff8c" });
      p.path("M6 40L40 6H66L6 66ZM6 80L80 6H88L6 88Z", { fill: "#ffffff16" });
      if (sheet) p.rect(x - 0.5, y - 0.5, w + 1, h + 1, { stroke: "#2b3336" });
      else p.show(null, area.x, area.y, area.width, area.height, { color: "#ffffff" });
      for (const side of [-1, 1]) {
        const center = table.width / 2 + side * 78;
        p.rect(center - 11, 164.5, 22, 8, { radius: 4, fill: "#1f2629" });
        p.rect(center - 9.5, 165.5, 19, 5.5, { radius: 2.7, fill: "steel" });
      }
      p.circle(table.width / 2, 168.5, 6, "#1f2629");
      p.circle(table.width / 2, 168.2, 4.8, "steel");
    });
    return plate(
      face.ports({ output: "image" }),
      ...drawing.map((list, i) => {
        const label = drawing.length === 1 ? "Drawing" : i === 0 ? "Back" : i === drawing.length - 1 ? "Front" : "Layer " + i;
        const count = list && (list.length === 1 ? list[0] && plural(list[0].layers.length, "part") : plural(list.length, "drawing"));
        return readout(count, { color: "cable" }).ports({ input: "drawing" + i, label });
      }),
      gp.div().height(28).ports({ input: "drawing" }),
      isPicture(size) ? readout(extent(size), { color: "cable" }).ports({ input: "size" }) : field("size"),
    );
  }
}
