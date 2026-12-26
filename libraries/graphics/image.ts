import { createTexture, endings, input, instruments, node, output, string, texture, ui, type Format } from "@gemma/core";
import { readImage } from "./image-file.ts";

const height = 148;
const kinds = { filters: [["Images", endings.Images]] } as const;

export default node({
  name: "Image",
  inputs: { file: input(string(), "", "The path of the picture.") },
  types: {} as { report: { readonly brightest: number } },
  restart: ["file"],
  outputs: { image: output(texture(), "The picture in the file.") },
  async execute({ inputs: { file }, signal, watchFile, report }) {
    if (!file?.trim()) return null;
    const { data, brightest = 1, ...size } = await readImage(watchFile(file), signal, file.trim());
    report({ brightest });
    return { image: createTexture<Format>(size, data) };
  },
  display(context) {
    const { brightest = 1 } = context.report ?? {}, above = !context.busy && brightest > 1 && context.outputs.image;
    return [
      instruments.mount(instruments.picturePanel(context.outputs.image, {
        width: 212, height, sized: true,
        paint: p => above && p.text(`Up to ${brightest < 10 ? brightest.toFixed(1) : Math.round(brightest)} × white`, 10, height - 7.5, instruments.amber, 11, "start"),
      }), {}, { image: height / 2 }),
      ui.textLine("file", { press: ui.file("file", kinds) }),
    ];
  },

  description: "A picture from a file, such as a JPEG, PNG or EXR",
  tags: ["picture", "jpeg", "open", "png", "webp", "gif", "bmp", "hdr", "photo", "exr", "hdri", "openexr", "import", "file", "radiance", "16 bit", "texture", "load"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7fb7e8",
});
