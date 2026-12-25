import { instruments, texture, ui, vector } from "@gemma/core";

const { max, min } = Math;
const face = { width: 232, height: 150 }, room = { x: 14, y: 13, w: face.width - 78, h: face.height - 48 };

export default {
  name: "Image Size",
  description: "Tell how many pixels wide and high a picture is",
  tags: ["resolution", "dimensions", "width", "height", "pixels", "aspect ratio", "info", "measure", "extent"],
  accent: "#b7c4ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2H11.5V9.5H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14.8H11.5M2 13v3.6M11.5 13v3.6M15.6 2V9.5M13.8 2h3.6M13.8 9.5h3.6"/>
  </svg>`,
  inputs: { image: [texture(), "The picture to measure."] },
  outputs: { size: [vector(2), "The width and height of the picture, in pixels."] },
  execute: ({ inputs: { image } }) => image && { size: [image.texture.width, image.texture.height] },
  display({ ports, output }) {
    const image = ports.image.value, size = output("size");
    return [ui.ports(instruments.picturePanel(null, {
      ...face, note: size ? "" : "—", of: image,
      paint(p) {
        if (!size) return;
        const { draw, path, text } = p, { low, mint } = instruments, scale = min(room.w / size[0], room.h / size[1]);
        const [w, h] = size.map(n => max(2, n * scale)), x = room.x + (room.w - w) / 2, y = room.y + (room.h - h) / 2;
        const right = x + w, bottom = y + h, middle = x + w / 2, center = y + h / 2;
        draw.image(image, x, y, w, h, { opacity: 0.55 });
        draw.rect(x, y, w, h, { stroke: instruments.ivory, strokeWidth: 1.4 });
        path(`M${x} ${bottom + 5}v11M${right} ${bottom + 5}v11M${x} ${bottom + 10.5}H${right}`, low, 1.2);
        path(`M${right + 5} ${y}h11M${right + 5} ${bottom}h11M${right + 10.5} ${y}V${bottom}`, low, 1.2);
        text(middle, bottom + 28, String(size[0]), mint, 14, "middle");
        text(right + 21, center + 5, String(size[1]), mint, 14, "start");
      },
    }), { input: "image", output: "size" })];
  },
};
