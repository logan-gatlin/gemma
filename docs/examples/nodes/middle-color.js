import { color, input, instruments, light, output, readBuffer, texture, ui } from "@gemma/core";

const { display } = light;

export default {
  name: "Middle Color",
  description: "The color in the middle of a picture",
  accent: "#6db8ff",
  inputs: { image: input(texture(), null, "The picture to look at.") },
  outputs: { color: output(color(4), "Its color in the middle.") },
  execute({ inputs: { image } }) {
    if (!image) return null;
    const { width, height } = image.texture;
    const at = 4 * (Math.floor(height / 2) * width + Math.floor(width / 2));
    const [red, green, blue, opacity] = readBuffer(image, "rgba16f").subarray(at, at + 4);
    if (opacity === 0) return { color: [0, 0, 0, 0] };
    const parts = [red, green, blue].map(n => Math.min(1, display(n / opacity)));
    return { color: [...parts, opacity] };
  },
  display({ output }) {
    const swatch = instruments.screen(60, p => {
      const shade = output("color");
      if (shade) p.swatch(shade, 6, 6, p.width - 12, p.height - 12);
      else p.note("—");
    });
    return [ui.ports(swatch, { input: "image", output: "color" })];
  },
};
