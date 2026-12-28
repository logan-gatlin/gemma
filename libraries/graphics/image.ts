import { input, node, output, texture, address, signal } from "@gemma/core";
import { busy, fileName, watchFile } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";
import { readImage } from "./image-file.ts";

export default node({
  name: "Image",
  inputs: { file: input(address("image/*"), "", "The path of the picture.") },
  outputs: { image: output(texture(), "The picture in the file.") },
  async execute({ file }) {
    if (!file?.trim()) return { image: null, brightest: 1, error: null };
    const { brightest = 1, clipped, ...image } = await readImage(watchFile(fileName(file)), signal(), file.trim());
    return { image, brightest, error: clipped ? "This picture has light beyond 65,504. Gemma clipped it to fit." : null };
  },
  display(_, { image, brightest = 1 }) {
    const above = image && brightest > 1 && !busy() ? `Up to ${brightest < 10 ? brightest.toFixed(1) : Math.round(brightest)} × white` : undefined;
    return plate(videoPanel(image, above).ports({ output: "image" }), field("file"));
  },

  description: "A picture from a file, such as a JPEG, PNG or EXR",
  tags: ["picture", "jpeg", "open", "png", "webp", "gif", "bmp", "hdr", "photo", "exr", "hdri", "openexr", "import", "file", "radiance", "16 bit", "texture", "load"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7fb7e8",
});
