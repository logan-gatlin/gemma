import { choice, gp, input, instruments, mediaError, texture, ui, union, vector } from "@gemma/core";
import { resample } from "./resample.js";

const { abs, max, min, round } = Math;
const modes = ["whole", "fill", "stretch", "keep"], most = 8192;
const pixels = size => size && (size.texture ? [size.texture.width, size.texture.height] : size.map(n => max(1, min(most, round(n)))));

function placed([width, height], [w, h], mode, align) {
  const by = mode === "whole" ? min(w / width, h / height) : mode === "fill" ? max(w / width, h / height) : 1;
  const size = mode === "stretch" ? [w, h] : [width, height].map(n => max(1, round(n * by)));
  const room = [w - size[0], h - size[1]], side = align.map((n, i) => (1 + (i ? -1 : 1) * max(-1, min(1, n))) / 2);
  return { size, room, start: room.map((n, i) => round(n * side[i])) };
}

const width = 266, height = 154, rim = 12, half = width / 2;
function stage(old, size, mode, align) {
  const { size: [w, h], room, start: [x, y] } = placed(old, size, mode, align);
  const left = min(0, x), top = min(0, y), right = max(size[0], x + w), bottom = max(size[1], y + h);
  const scale = min((width - 2 * rim) / (right - left), (height - 2 * rim) / (bottom - top));
  const from = [(width - scale * (left + right)) / 2, (height - scale * (top + bottom)) / 2];
  const box = (x, y, w, h) => [from[0] + x * scale, from[1] + y * scale, max(1, w * scale), max(1, h * scale)];
  return { scale, room, frame: box(0, 0, ...size), picture: box(x, y, w, h) };
}

export default {
  name: "Resize",
  description: "Give a picture another size in pixels",
  tags: ["fit", "scale", "resolution", "image size", "canvas size", "crop", "letterbox", "pillarbox", "cover", "contain", "stretch", "resample", "thumbnail", "aspect ratio", "transform comp to fit"],
  accent: "#9ad27f",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.5V16H8.5V9.5Z" fill="currentColor" fill-opacity=".35"/><path d="M2 6.5V2H16V16H11.5"/><path d="M9.5 8.5 13 5M10.2 5H13V7.8"/>
  </svg>`,
  inputs: {
    image: texture(),
    size: input(union(vector(2), texture()), [1920, 1080]),
    fit: input(choice(...modes), "whole"),
    align: input(vector(2), [0, 0]),
  },
  when: { align: { fit: ["whole", "fill", "keep"] } },
  validate: { size: vector(2) },
  outputs: { image: texture() },
  execute({ inputs: { image, size, fit, align } }) {
    if ([image, size, fit, align].includes(null)) return null;
    const old = pixels(image), wanted = pixels(size), { size: length, start } = placed(old, wanted, fit, align);
    if (`${old}` === `${wanted}` && `${old}` === `${length}`) return { image };
    return { image: resample(image, wanted, { start, length }) };
  },
  actions: {
    move({ start, inputs, dx, dy, shift }) {
      const { image, size, fit } = inputs;
      if ([image, size, fit].includes(null) || !dx && !dy) return {};
      const { scale, room } = stage(pixels(image), pixels(size), fit, start.align);
      const align = [dx * width, -dy * height].map((travel, i) => {
        if (!room[i]) return start.align[i];
        const reach = abs(room[i]) * scale / 2, at = max(-1, min(1, start.align[i])) + travel * (shift ? 0.1 : 1) / reach;
        const stop = shift ? undefined : [-1, 0, 1].find(n => abs(n - at) * reach < 4);
        return stop ?? max(-1, min(1, round(1000 * at) / 1000));
      });
      return { align };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, result = output("image");
    const [size, fit, align] = ["size", "fit", "align"].map(key => instruments.sample(context, key));
    const whole = image && size && fit && align && stage(pixels(image), pixels(size), fit, align);
    const free = whole && fit !== "stretch" && whole.room.some(Boolean) && !ports.align.connected;
    const face = instruments.picturePanel(null, whole ? "" : instruments.lacking(ports) ?? "—", {
      fault: result && mediaError(result),
      paint({ draw, checks }) {
        if (!whole) return;
        const { frame, picture } = whole;
        draw.image(image, ...picture, { opacity: 0.3 });
        checks(...frame, 6);
        if (result) draw.image(result, ...frame);
        for (const [box, color] of [[picture, instruments.amber], [frame, instruments.ivory]]) {
          draw.rect(...box, { stroke: "#0b1013b0", strokeWidth: 3.4 });
          draw.rect(...box, { stroke: color, strokeWidth: 1.6 });
        }
      },
      grips: free ? [gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("move"))] : [],
    });
    const pair = (key, labels, options) => ui.ports(ui.row(labels.map((label, i) => instruments.numberFace(context, key, {
      width: half, height: 34, inlineEntry: true, path: [i], ...options,
    }, (p, { value, color, entry }) => {
      p.well(0, 0, half, 34);
      p.text(10, 22, label, instruments.low, 12, "start");
      p.number(value, { x: 55, width: half - 66, size: 15, slots: 1, compact: true, color, entry });
    })), { gap: "joined" }), { input: key });
    return [
      ui.ports(face, { input: "image", output: "image" }),
      size?.texture ? ui.ports(ui.labelValue("", instruments.extent(size)), { input: "size" })
        : pair("size", ["Width", "Height"], { step: 1, min: 1, max: most }),
      instruments.bank("fit", modes, { labels: ["Whole", "Fill", "Stretch", "Keep"] }),
      pair("align", ["Across", "Up"], { step: 0.1, min: -1, max: 1 }),
    ];
  },
};
