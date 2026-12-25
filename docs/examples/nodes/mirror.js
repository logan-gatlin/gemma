import { createTexture, input, instruments, output, readBuffer, texture, ui } from "@gemma/core";

function flip({ width, height }, data) {
  const flipped = new Uint8Array(data.length);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const from = 4 * (y * width + x), to = 4 * (y * width + width - 1 - x);
      for (let i = 0; i < 4; i++) flipped[to + i] = data[from + i];
    }
  }
  return flipped;
}

export default {
  name: "Mirror",
  description: "A picture with left and right swapped",
  accent: "#6db8ff",
  inputs: { image: input(texture(), null, "The picture to mirror.") },
  outputs: { image: output(texture(), "The mirrored picture.") },
  execute({ inputs: { image } }) {
    if (!image) return null;
    const { width, height } = image.texture;
    const draw = () => flip({ width, height }, readBuffer(image));
    return { image: createTexture({ width, height }, draw) };
  },
  display({ output }) {
    const panel = instruments.picturePanel(output("image"));
    return [ui.ports(panel, { input: "image", output: "image" })];
  },
};
