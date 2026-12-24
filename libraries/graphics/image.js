import { createTexture, gp, instruments, texture, ui } from "@gemma/core";
import { readImage } from "./image-file.js";

const width = 212, height = 148, rim = 5, foot = 16, check = 8;
const kinds = { title: "Choose an image", filters: [["Images", ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp"]]] };

function viewer(image, { path }, busy) {
  const glass = gp.div().sizeFull().relative();
  const room = [width - 2 * rim, height - 2 * rim - foot];
  const size = image && [image.texture.width, image.texture.height];
  const scale = size && Math.min(...size.map((n, i) => room[i] / n));
  const [w, h] = size ? size.map(n => Math.max(1, Math.round(n * scale))) : room;
  const x = Math.round((width - w) / 2), y = Math.round(rim + (room[1] - h) / 2);
  glass.child(instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    const base = height - 8, mint = instruments.mint, low = instruments.low;
    if (path) p.draw.text(10, base, path.split(/[\\/]/).pop(), { color: image ? mint : low, size: 11, bold: true, maxWidth: image ? 122 : width - 20 });
    if (!image) return p.text(width / 2, rim + room[1] / 2 + 5, !path ? "NO IMAGE" : busy ? "READING" : "CANNOT READ", low, 13);
    p.text(width - 10, base, size.join(" × "), low, 11, "end");
    const right = x + w - 1, bottom = y + h - 1;
    if (w > 2 && h > 2) p.draw.rect(x + 1, y + 1, w - 2, h - 2, { fill: "#e9ebeb" });
    for (let top = y + 1, odd = 0; top < bottom; top += check, odd ^= 1)
      for (let left = x + 1 + odd * check; left < right; left += 2 * check)
        p.draw.rect(left, top, Math.min(check, right - left), Math.min(check, bottom - top), { fill: "#969fa2" });
  }).absolute().inset(0));
  if (image) glass.child(gp.image(image, { width: w, height: h }).absolute().left(x).top(y).size(w, h));
  return ui.fixed(width, height, glass);
}

export default {
  name: "Image",
  config: { path: "", reload: 0 },
  outputs: { image: texture({ width: "*", height: "*", format: "rgba8" }) },
  async execute({ config: { path }, signal }) {
    if (!path) return null;
    const { data, ...size } = await readImage(path, signal);
    return { image: createTexture(size, data) };
  },
  display: context => [
    instruments.source("image", viewer(context.output("image"), context.config, context.busy)),
    instruments.springKeys([
      [ui.file("path", kinds), "Choose…"],
      [ui.increment("reload"), "Reload", !context.config.path],
    ]),
    ui.details([ui.textEditor("path", { label: "From the project folder" })], { id: "path", label: "Path" }),
  ],

  description: "Picture from an image file, such as a JPEG or PNG",
  tags: ["photo", "picture", "file", "jpeg", "png", "webp", "gif", "bmp", "texture", "open", "import"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#7fb7e8",
};
