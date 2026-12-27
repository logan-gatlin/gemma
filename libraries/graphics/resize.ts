import { choice, gp, input, node, output, setting, texture, typeOf, vector, type Picture, type Vector2, type Vector4 } from "@gemma/core";
import { canvas, field, moved, plate, readout } from "@gemma/ui";
import { isPicture } from "./pass.ts";
import { resample, resampling } from "./resample.ts";
import { foreseePass } from "./shading.ts";
import { extent, pixels, sizePort } from "./size.ts";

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
  display({ image, fit, align, size }, last) {
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!image || !size || fit !== "Stretch" && !align) return p.show(last.image, 5, 5, width - 10, height - 10);
      const { frame, picture, room, scale } = stage(pixels(image), pixels(size), fit, align ?? [0, 0]);
      if (room.some(n => n < 0)) {
        p.show(image, ...picture);
        p.rect(...picture, "#101c20aa");
      }
      p.show(last.image, ...frame);
      for (const [box, color] of [[picture, typeOf("align") ? "cable" : "hand"], [frame, "bright"]] as const) {
        p.rect(...box, { stroke: "#0b1013b0", width: 3.4 });
        p.rect(...box, { stroke: color, width: 1.6 });
      }
      if (align && room.some(Boolean)) p.rect(0, 0, width, height, { cursor: "grab", onDrag: { align: ({ dx, dy }) =>
        align.map((at, i) => room[i] ? moved(at, i ? -dy : dx, 2 / abs(room[i] * scale), { stops: [-1, 0, 1], min: -1, max: 1 }) : at) } });
    });
    return plate(panel.ports({ input: "image", output: "image" }),
      isPicture(size) ? readout(extent(size), { color: "cable" }).ports({ input: "size" }) : field("size"),
      field("fit", { label: "" }), fit !== "Stretch" && field("align"));
  },
});
