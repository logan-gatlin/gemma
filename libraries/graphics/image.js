import { createTexture, input, instruments, string, texture, ui } from "@gemma/core";
import { readImage } from "./image-file.js";

const height = 148;
const kinds = { title: "Choose an image", filters: [["Images", ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp"]]] };

export default {
  name: "Image",
  inputs: { path: input(string(), "") },
  config: { reload: 0 },
  outputs: { image: texture() },
  async execute({ inputs: { path }, signal }) {
    if (!path) return null;
    const { data, ...size } = await readImage(path, signal);
    return { image: createTexture(size, data) };
  },
  display(context) {
    const { ports, busy, error } = context, path = instruments.sample(context, "path");
    const image = context.output("image"), name = path?.split(/[\\/]/).pop();
    return [
      instruments.mount(instruments.picturePanel(image, path ? "Reading" : "No image",
        { width: 212, height, name, sized: true, fault: image || busy ? undefined : error }), { path: height - 12 }, { image: height / 2 }),
      instruments.springKeys([
        [ui.file("path", kinds), "Choose…", ports.path.connected],
        [ui.increment("reload"), "Reload", !path],
      ]),
      ui.details([ui.textEditor("path", { label: "From the project folder" })], { id: "path", label: "Path" }),
    ];
  },

  description: "Picture from an image file, such as a JPEG or PNG",
  tags: ["photo", "picture", "file", "jpeg", "png", "webp", "gif", "bmp", "texture", "open", "import"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7fb7e8",
};
