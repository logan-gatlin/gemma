import { array, gp, instruments, literal, node, output, texture, ui, union, type Tools, input, optional } from "@gemma/core";
import { plural } from "@gemma/core/internal.ts";
import { picture as sketch } from "./board.ts";
import { drawing, stacked, type Drawing } from "./drawing.ts";
import { picture } from "./picture.ts";
import { pixels, sizeField, sizePort } from "./size.ts";

const { ceil, max } = Math;
const table = { width: 264, height: 184 }, field = { x: 11, y: 10, width: 242, height: 138 }, accent = "#7fd6d0";

export default node({
  name: "Cel",
  description: "Lay drawings on a transparent sheet to get an image",
  tags: ["picture", "image", "transparent", "alpha", "texture", "rgba", "render", "rasterize", "frame", "layers", "pixels", "canvas", "resolution"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.5" stroke-linejoin="round">
    <path d="M5.5 2H16V11H5.5Z" stroke="#ffd27a"/><path d="M2 6V16H13" stroke="#7fd6d0"/>
  </svg>`,
  inputs: {
    drawing: (i, count) => input(optional(array(union(drawing(), literal(null)))), null, "A drawing to lay on the sheet, from back to front.", { label: count === 1 ? "Drawing" : i === 0 ? "Back" : i === count - 1 ? "Front" : "Layer " + i }),
    size: sizePort,
  },
  outputs: { image: output(texture(), "The sheet as a picture.") },
  execute({ inputs }) {
    const size = pixels(inputs.size);
    if (!size) return null;
    const [width, height] = size, drawings = stacked(inputs.drawing);
    return { image: picture(drawings, { width, height }) };
  },
  display(context) {
    const { ports } = context, image = context.outputs.image;
    const sheet = pixels(instruments.sample(context, "size")), { scale, box: [x, y, w, h] } = gp.fit(sheet ?? [1, 1], field);
    const layer = (paint: (p: Tools) => void) => instruments.face(table.width, table.height, paint).absolute().inset(0);
    const parts = [layer(p => {
      p.opening(0, 0, table.width, table.height, { fill: "#39454a" });
      p.draw.rect(2, 2, table.width - 4, table.height - 4, { radius: 2, fill: gp.linear("#556167", "#6f7c81") });
      p.draw.rect(2, 157, table.width - 4, 23, { fill: gp.linear("#fbfcfb", "#a9b4b7"), shadow: { y: 1, blur: 2, color: "#0b101360" } });
      if (sheet) p.draw.checks(x, y, w, h, 8);
    })];
    if (sheet && image) {
      const size = { width: max(1, ceil(w)), height: max(1, ceil(h)) };
      const drawings = stacked(ports.drawing.map(({ value }) => value));
      parts.push(gp.div().absolute().left(x).top(y).size(w, h).overflowHidden()
        .child(sketch(drawings, size, { scale }).left((w - size.width) / 2).top((h - size.height) / 2)));
    }
    parts.push(layer(p => {
      const { draw } = p;
      draw.rect(5, 5, table.width - 10, table.height - 9, { radius: 4, stroke: "#ffffff8c", strokeWidth: 1 });
      draw.path("M6 40L40 6H66L6 66Z", { fill: "#ffffff16" });
      draw.path("M6 80L80 6H88L6 88Z", { fill: "#ffffff16" });
      if (sheet) draw.rect(x - 0.5, y - 0.5, w + 1, h + 1, { stroke: "#2b3336", strokeWidth: 1 });
      else p.note("—", { y: field.y + field.height / 2 });
      for (const side of [-1, 1]) {
        draw.rect(table.width / 2 + side * 78 - 11, 164.5, 22, 8, { radius: 4, fill: "#1f2629" });
        draw.rect(table.width / 2 + side * 78 - 9.5, 165.5, 19, 5.5, { radius: 2.7, fill: gp.linear("#ffffff", "#7d8a8e") });
      }
      draw.circle(table.width / 2, 168.5, 6, { fill: "#1f2629" });
      p.disc(table.width / 2, 168.2, 4.8, "steel", { shadow: false });
      p.lip(0, 0, table.width, table.height, { ends: 5 });
    }));
    const count = (list: readonly (Drawing | null)[] | null) => list && (list.length === 1 && list[0] ? plural(list[0].layers.length, "part") : plural(list.length, "drawing"));
    return [
      ui.ports(ui.fixed(table.width, table.height, gp.div().sizeFull().relative().children(parts)), { output: "image" }),
      ui.column([
        ...ports.drawing.map(({ name, value }) => ui.ports(ui.readout(count(value)), { input: name })),
        instruments.addInput("drawing"),
      ]),
      ui.ports(sizeField(context), { input: "size" }),
    ];
  },
});
