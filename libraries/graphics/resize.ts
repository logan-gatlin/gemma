import { choice, gp, input, instruments, node, output, texture, ui, vector, type Picture, type Vector2, type Vector4, setting } from "@gemma/core";
import { resample, resampling } from "./resample.ts";
import { foreseePass } from "./shading.ts";
import { pixels, sizeField, sizePort } from "./size.ts";

const { abs, max, min, round } = Math;
const modes = ["Whole", "Fill", "Stretch", "Keep"] as const;
type Mode = typeof modes[number];

function placed([width, height]: Vector2, [w, h]: Vector2, mode: Mode, align: Vector2) {
  const by = mode === "Whole" ? min(w / width, h / height) : mode === "Fill" ? max(w / width, h / height) : 1;
  const size = mode === "Stretch" ? [w, h] : [width, height].map(n => max(1, round(n * by)));
  const room = [w - size[0], h - size[1]], side = align.map((n, i) => (1 + (i ? -1 : 1) * max(-1, min(1, n))) / 2);
  return { size, room, start: room.map((n, i) => round(n * side[i])) };
}

function resized(image: Picture, wanted: Vector2, fit: Mode, align: Vector2) {
  foreseePass(() => [resampling("cubic")]);
  const old = pixels(image), { size: length, start } = placed(old, wanted, fit, align);
  return `${old}` === `${wanted}` && `${old}` === `${length}` ? image : resample(image, wanted, { start, length });
}

export const whole = (image: Picture, size: Vector2) => resized(image, size, "Whole", [0, 0]);

const width = 266, height = 154;
function stage(old: Vector2, size: Vector2, mode: Mode, align: Vector2) {
  const { size: [w, h], room, start: [x, y] } = placed(old, size, mode, align);
  const left = min(0, x), top = min(0, y), { scale, box: from } = gp.fit([max(size[0], x + w) - left, max(size[1], y + h) - top], { width, height }, 12);
  const box = (x: number, y: number, w: number, h: number): Vector4 => [from[0] + (x - left) * scale, from[1] + (y - top) * scale, max(1, w * scale), max(1, h * scale)];
  return { scale, room, frame: box(0, 0, ...size), picture: box(x, y, w, h) };
}

export default node({
  name: "Resize",
  description: "Give a picture another size in pixels",
  tags: ["fit", "resolution", "image size", "canvas size", "crop", "aspect ratio", "scale", "letterbox", "pillarbox", "cover", "contain", "stretch", "resample", "thumbnail", "transform comp to fit", "trim"],
  accent: "#9ad27f",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.5V16H8.5V9.5Z" fill="currentColor" fill-opacity=".35"/><path d="M2 6.5V2H16V16H11.5"/><path d="M9.5 8.5 13 5M10.2 5H13V7.8"/>
  </svg>`,
  settings: { fit: setting(choice(...modes), "Whole") },
  inputs: ({ fit }) => ({
    image: input(texture(), null, "The picture to resize."),
    size: sizePort,
    ...fit !== "Stretch" && { align: input(vector(2, { names: ["Across", "Up"], min: -1, max: 1, step: 0.1 }), [0, 0], "Where the picture sits: 0 is the middle, 1 all the way to the right or the top.") },
  }),
  outputs: { image: output(texture(), "The picture in its new size.") },
  execute(given) {
    const { fit } = given;
    const { image, size, align = [0, 0] } = given;
    return image && size && align && { image: resized(image, pixels(size), fit, align) };
  },
  actions: {
    move({ start, dx, dy, moved }) {
      const { image, size, fit, align } = start;
      if (!image || !size || !align) return {};
      const { scale, room } = stage(pixels(image), pixels(size), fit, align);
      const along = (way: number, i: 0 | 1) => room[i]
        ? moved(align[i], way, 2 / (abs(room[i]) * scale), { stops: [-1, 0, 1] }) : align[i];
      return { align: [along(dx, 0), along(-dy, 1)] };
    },
  },
  display(context) {
    const { ports, outputs, config: { fit } } = context, image = ports.image.value, result = outputs.image;
    const { size, align } = instruments.samples(context, ["size", "align"]);
    const whole = image && size && align && stage(pixels(image), pixels(size), fit, align);
    const loose = whole && fit !== "Stretch" && whole.room.some(Boolean), driven = ports.align.connected, { amber, ivory, mint } = instruments;
    const face = instruments.picturePanel(result, {
      frame: whole && { box: whole.frame },
      under: ({ draw }) => whole && draw.image(image, ...whole.picture, { opacity: 0.3 }),
      paint({ draw }) {
        if (!whole) return;
        const { frame, picture } = whole;
        for (const [box, color] of [[picture, loose && driven ? mint : amber], [frame, ivory]] as const) {
          draw.rect(...box, { stroke: "#0b1013b0", strokeWidth: 3.4 });
          draw.rect(...box, { stroke: color, strokeWidth: 1.6 });
        }
      },
      grips: loose ? [gp.div().absolute().inset(0).onDrag(!driven && ui.action("move"))] : [],
    });
    return [
      ui.ports(face, { input: "image", output: "image" }),
      ui.ports(sizeField(context), { input: "size" }),
      ui.select("fit"),
      ui.vector("align"),
    ];
  },
});
