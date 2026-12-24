import { createTexture, endings, input, instruments, string, texture, ui } from "@gemma/core";
import { readImage } from "./image-file.js";

const height = 148;
const kinds = { filters: [["Images", endings.Images]] };

export default {
  name: "Image",
  inputs: { path: input(string(), "") },
  restart: ["path"],
  outputs: { image: texture() },
  labels: { inputs: { path: "File" } },
  async execute({ inputs: { path }, signal, watchFile }) {
    if (!path?.trim()) return null;
    const { data, ...size } = await readImage(watchFile(path), signal).catch(reason => { throw `${reason}: ${path}`; });
    return { image: createTexture(size, data) };
  },
  display(context) {
    const { busy, error } = context, image = context.output("image");
    return [
      instruments.mount(instruments.picturePanel(image,
        { width: 212, height, sized: true, fault: image || busy ? undefined : error }), {}, { image: height / 2 }),
      ui.textLine("path", { press: ui.file("path", kinds) }),
    ];
  },

  description: "A picture from a file, such as a JPEG or PNG",
  tags: ["photo", "picture", "file", "jpeg", "png", "webp", "gif", "bmp", "texture", "open", "import"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7fb7e8",
};
