import { gp, input, instruments, number, role, texture, ui, variadic } from "@gemma/core";
import { checks, picture as sketch } from "./board.js";
import { drawing } from "./drawing.js";
import { picture } from "./picture.js";

const { ceil, max, min, round } = Math;
const table = { width: 264, height: 184 }, field = { x: 11, y: 10, width: 242, height: 138 }, accent = "#7fd6d0", leastScale = 0.01;
const layers = values => Object.keys(values).filter(name => /^drawing\d+$/.test(name));

export default {
  name: "Cel",
  description: "Lay drawings on a transparent sheet to get an image",
  tags: ["image", "picture", "texture", "transparent", "alpha", "rgba", "render", "rasterize", "layers", "frame", "pixels", "resolution"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.5" stroke-linejoin="round">
    <path d="M5.5 2H16V11H5.5Z" stroke="#ffd27a"/><path d="M2 6V16H13" stroke="#7fd6d0"/>
  </svg>`,
  inputs: {
    drawing: role("optional", variadic(drawing())),
    width: input(number(), 1920),
    height: input(number(), 1080),
    scale: input(number(), 1),
  },
  outputs: { image: texture() },
  labels: { inputs: {
    drawing: (i, count) => count === 1 ? "Drawing" : i === 0 ? "Back" : i === count - 1 ? "Front" : "Layer " + i,
    scale: "Resolution",
  } },
  pixels: false,
  execute({ inputs }) {
    const { width, height } = inputs;
    if ([width, height, inputs.scale].includes(null)) return null;
    const drawings = layers(inputs).map(name => inputs[name]).filter(value => value !== null);
    const scale = max(leastScale, inputs.scale), pixels = length => max(1, round(length * scale));
    return { image: picture(drawings, { width: pixels(width), height: pixels(height), scale }) };
  },
  display(context) {
    const { ports } = context, { sample } = instruments, names = layers(ports), image = context.output("image");
    const sides = ["width", "height"].map(key => sample(context, key));
    const framed = !sides.includes(null), [width, height] = sides.map(length => max(1, length));
    const scale = framed ? min(field.width / width, field.height / height) : 0, w = width * scale, h = height * scale;
    const x = field.x + (field.width - w) / 2, y = field.y + (field.height - h) / 2;
    const layer = paint => instruments.face(table.width, table.height, paint).absolute().inset(0);
    const parts = [layer(p => {
      p.opening(0, 0, table.width, table.height, { fill: "#39454a" });
      p.draw.rect(2, 2, table.width - 4, table.height - 4, { radius: 2, fill: gp.linear("#556167", "#6f7c81") });
      p.draw.rect(2, 157, table.width - 4, 23, { fill: gp.linear("#fbfcfb", "#a9b4b7"), shadow: { y: 1, blur: 2, color: "#0b101360" } });
      if (framed) checks(p, x, y, w, h, 8);
    })];
    if (framed && image) {
      const size = { width: max(1, ceil(w)), height: max(1, ceil(h)) };
      const drawings = names.map(name => ports[name].value).filter(value => value !== null);
      parts.push(gp.div().absolute().left(x).top(y).size(w, h).overflowHidden()
        .child(sketch(drawings, size, { scale }).left((w - size.width) / 2).top((h - size.height) / 2)));
    }
    parts.push(layer(p => {
      const { draw } = p;
      draw.rect(5, 5, table.width - 10, table.height - 9, { radius: 4, stroke: "#ffffff8c", strokeWidth: 1 });
      draw.path("M6 40L40 6H66L6 66Z", { fill: "#ffffff16" });
      draw.path("M6 80L80 6H88L6 88Z", { fill: "#ffffff16" });
      if (framed) draw.rect(x - 0.5, y - 0.5, w + 1, h + 1, { stroke: "#2b3336", strokeWidth: 1 });
      else p.note(instruments.lacking(ports), { y: field.y + field.height / 2 });
      for (const side of [-1, 1]) {
        draw.rect(table.width / 2 + side * 78 - 11, 164.5, 22, 8, { radius: 4, fill: "#1f2629" });
        draw.rect(table.width / 2 + side * 78 - 9.5, 165.5, 19, 5.5, { radius: 2.7, fill: gp.linear("#ffffff", "#7d8a8e") });
      }
      draw.circle(table.width / 2, 168.5, 6, { fill: "#1f2629" });
      p.disc(table.width / 2, 168.2, 4.8, "steel", { shadow: false });
      p.lip(0, 0, table.width, table.height, { ends: 5 });
    }));
    const count = value => value ? value.layers.length + (value.layers.length === 1 ? " part" : " parts") : null;
    return [
      ui.ports(ui.fixed(table.width, table.height, gp.div().sizeFull().relative().children(parts)), { output: "image" }),
      ui.column([
        ...names.map(name => ui.ports(ui.labelValue("", count(ports[name].value)), { input: name })),
        instruments.addInput("drawing"),
      ]),
      ui.column([
        ui.number("width", { format: "integer", min: 1, step: 10 }),
        ui.number("height", { format: "integer", min: 1, step: 10 }),
        ui.number("scale", { format: "percentage", min: leastScale }),
        ui.labelValue("Pixels", image ? `${image.texture.width} × ${image.texture.height}` : null),
      ]),
    ];
  },
};
