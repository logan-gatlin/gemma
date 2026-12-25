import { createTexture, input, instruments, number, output, texture, ui } from "@gemma/core";

const size = 200;

function paint(strength) {
  const data = new Float16Array(4 * size * size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const far = Math.hypot(x + 0.5 - size / 2, y + 0.5 - size / 2) / (size / 2);
      const opacity = Math.max(0, 1 - far) ** 2, light = strength * opacity;
      data.set([light, 0.6 * light, 0.2 * light, opacity], 4 * (y * size + x));
    }
  }
  return data;
}

export default {
  name: "Glow",
  description: "A round light that fades to the edge",
  accent: "#6db8ff",
  inputs: { strength: input(number(), 1, "How bright the middle is. 1 is white paper.") },
  outputs: { image: output(texture(), "The light, clear at the edge.") },
  execute({ inputs: { strength } }) {
    if (strength === null) return null;
    const format = "rgba16f", draw = () => paint(strength);
    return { image: createTexture({ width: size, height: size, format }, draw) };
  },
  display({ output }) {
    const panel = instruments.picturePanel(output("image"));
    return [ui.ports(panel, { output: "image" }), ui.number("strength", { min: 0, max: 20 })];
  },
};
