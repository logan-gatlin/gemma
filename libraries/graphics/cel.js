import { array, gp, input, instruments, literal, number, numbered, plural, role, texture, ui, union, variadic } from "@gemma/core";
import { picture as sketch } from "./board.js";
import { drawing } from "./drawing.js";
import { picture } from "./picture.js";

const { ceil, max, min, round } = Math;
const table = { width: 264, height: 184 }, field = { x: 11, y: 10, width: 242, height: 138 }, accent = "#7fd6d0", leastScale = 0.01;
const stacked = lists => lists.flatMap(list => list ?? []).filter(Boolean);

export default {
  name: "Cel",
  description: "Lay drawings on a transparent sheet to get an image",
  tags: ["image", "picture", "texture", "transparent", "alpha", "rgba", "render", "rasterize", "layers", "frame", "pixels", "resolution"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.5" stroke-linejoin="round">
    <path d="M5.5 2H16V11H5.5Z" stroke="#ffd27a"/><path d="M2 6V16H13" stroke="#7fd6d0"/>
  </svg>`,
  inputs: {
    drawing: [role("optional", variadic(array(union(drawing(), literal(null))))), "A drawing to lay on the sheet, from back to front."],
    width: input(number(), 1920, "How wide the sheet is."),
    height: input(number(), 1080, "How high the sheet is."),
    resolution: input(number(), 1, "How sharp the picture is, where 2 gives twice as many pixels each way."),
  },
  outputs: { image: [texture(), "The sheet as a picture."] },
  labels: { inputs: {
    drawing: (i, count) => count === 1 ? "Drawing" : i === 0 ? "Back" : i === count - 1 ? "Front" : "Layer " + i,
  } },
  pixels: false,
  execute({ inputs }) {
    const { width, height } = inputs;
    if ([width, height, inputs.resolution].includes(null)) return null;
    const drawings = stacked(numbered(inputs, "drawing").map(name => inputs[name]));
    const scale = max(leastScale, inputs.resolution), pixels = length => max(1, round(length * scale));
    return { image: picture(drawings, { width: pixels(width), height: pixels(height), scale }) };
  },
  display(context) {
    const { ports, error } = context, { sample } = instruments, names = numbered(ports, "drawing"), image = context.output("image");
    const sides = ["width", "height"].map(key => sample(context, key));
    const framed = !sides.includes(null), [width, height] = sides.map(length => max(1, length));
    const scale = framed ? min(field.width / width, field.height / height) : 0, w = width * scale, h = height * scale;
    const x = field.x + (field.width - w) / 2, y = field.y + (field.height - h) / 2;
    const layer = paint => instruments.face(table.width, table.height, paint).absolute().inset(0);
    const parts = [layer(p => {
      p.opening(0, 0, table.width, table.height, { fill: "#39454a" });
      p.draw.rect(2, 2, table.width - 4, table.height - 4, { radius: 2, fill: gp.linear("#556167", "#6f7c81") });
      p.draw.rect(2, 157, table.width - 4, 23, { fill: gp.linear("#fbfcfb", "#a9b4b7"), shadow: { y: 1, blur: 2, color: "#0b101360" } });
      if (framed) p.draw.checks(x, y, w, h, 8);
    })];
    if (framed && image) {
      const size = { width: max(1, ceil(w)), height: max(1, ceil(h)) };
      const drawings = stacked(names.map(name => ports[name].value));
      parts.push(gp.div().absolute().left(x).top(y).size(w, h).overflowHidden()
        .child(sketch(drawings, size, { scale }).left((w - size.width) / 2).top((h - size.height) / 2)));
    }
    parts.push(layer(p => {
      const { draw } = p;
      draw.rect(5, 5, table.width - 10, table.height - 9, { radius: 4, stroke: "#ffffff8c", strokeWidth: 1 });
      draw.path("M6 40L40 6H66L6 66Z", { fill: "#ffffff16" });
      draw.path("M6 80L80 6H88L6 88Z", { fill: "#ffffff16" });
      if (framed) draw.rect(x - 0.5, y - 0.5, w + 1, h + 1, { stroke: "#2b3336", strokeWidth: 1 });
      else p.note("—", { y: field.y + field.height / 2 });
      if (error && !image) instruments.complain(p, error, table.width, 2 * field.y + field.height);
      for (const side of [-1, 1]) {
        draw.rect(table.width / 2 + side * 78 - 11, 164.5, 22, 8, { radius: 4, fill: "#1f2629" });
        draw.rect(table.width / 2 + side * 78 - 9.5, 165.5, 19, 5.5, { radius: 2.7, fill: gp.linear("#ffffff", "#7d8a8e") });
      }
      draw.circle(table.width / 2, 168.5, 6, { fill: "#1f2629" });
      p.disc(table.width / 2, 168.2, 4.8, "steel", { shadow: false });
      p.lip(0, 0, table.width, table.height, { ends: 5 });
    }));
    const count = list => list && (list.length === 1 && list[0] ? plural(list[0].layers.length, "part") : plural(list.length, "drawing"));
    return [
      ui.ports(ui.fixed(table.width, table.height, gp.div().sizeFull().relative().children(parts)), { output: "image" }),
      ui.column([
        ...names.map(name => ui.ports(ui.readout(count(ports[name].value)), { input: name })),
        instruments.addInput("drawing"),
      ]),
      ui.column([
        ui.number("width", { format: "integer", min: 1, step: 10 }),
        ui.number("height", { format: "integer", min: 1, step: 10 }),
        ui.number("resolution", { format: "percentage", min: leastScale }),
      ]),
    ];
  },
};
