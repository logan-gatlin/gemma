import { color, createTexture, input, instruments, number, output, texture, ui } from "@gemma/core";

const width = 240, height = 150;

function paint(count, tint) {
  const data = new Uint8Array(4 * width * height), bytes = tint.map(part => 255 * part);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const on = Math.floor((x / width) * count * 2) % 2 === 0;
      if (on) data.set([bytes[0], bytes[1], bytes[2], 255], 4 * (y * width + x));
    }
  }
  return data;
}

export default {
  name: "Stripes",
  description: "Upright stripes in a color",
  accent: "#6db8ff",
  inputs: {
    count: input(number(), 6, "How many stripes there are."),
    color: input(color(3), [1, 0.55, 0.2], "The color of the stripes."),
  },
  outputs: { image: output(texture(), "The stripes, clear in between.") },
  execute({ inputs: { count, color } }) {
    if (count === null || color === null) return null;
    return { image: createTexture({ width, height }, () => paint(count, color)) };
  },
  display(context) {
    const panel = instruments.picturePanel(context.output("image"));
    return [
      ui.ports(panel, { output: "image" }),
      ui.number("count", { min: 1, max: 40, step: 1 }),
      ui.ports(instruments.colorField(context, "color"), { input: "color" }),
    ];
  },
};
