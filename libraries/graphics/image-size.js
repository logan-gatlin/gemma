import { gp, input, instruments, output, texture, ui, vector } from "@gemma/core";

const face = { width: 232, height: 150 }, room = { x: 14, y: 13, width: face.width - 78, height: face.height - 48 };

export default {
  name: "Image Size",
  description: "Tell how many pixels wide and high a picture is",
  tags: ["resolution", "dimensions", "width", "height", "pixels", "aspect ratio", "info", "measure", "extent"],
  accent: "#b7c4ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2H11.5V9.5H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14.8H11.5M2 13v3.6M11.5 13v3.6M15.6 2V9.5M13.8 2h3.6M13.8 9.5h3.6"/>
  </svg>`,
  inputs: { image: input(texture(), null, "The picture to measure.") },
  outputs: { size: output(vector(2), "The width and height of the picture, in pixels.") },
  execute: ({ inputs: { image } }) => image && { size: [image.texture.width, image.texture.height] },
  display({ ports, output }) {
    const size = output("size"), frame = size && gp.fit(size, room);
    return [ui.ports(instruments.picturePanel(ports.image.value, {
      ...face, frame,
      paint(p) {
        if (!frame) return;
        const { draw, path, text } = p, { low, mint } = instruments, [x, y, w, h] = frame.box;
        const right = x + w, bottom = y + h, middle = x + w / 2, center = y + h / 2;
        draw.rect(x, y, w, h, { stroke: instruments.ivory, strokeWidth: 1.4 });
        path(`M${x} ${bottom + 5}v11M${right} ${bottom + 5}v11M${x} ${bottom + 10.5}H${right}`, low, 1.2);
        path(`M${right + 5} ${y}h11M${right + 5} ${bottom}h11M${right + 10.5} ${y}V${bottom}`, low, 1.2);
        text(middle, bottom + 28, String(size[0]), mint, 14, "middle");
        text(right + 21, center + 5, String(size[1]), mint, 14, "start");
      },
    }), { input: "image", output: "size" })];
  },
};
