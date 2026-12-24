import { choice, gp, input, instruments, mediaError, texture, ui, union, vector } from "@gemma/core";
import { pass } from "./pass.js";

const code = `fn cubic(at: f32) -> f32 {
  let x = abs(at);
  return select(select(0.0, ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0, x < 2.0), (1.5 * x - 2.5) * x * x + 1.0, x < 1.0);
}
fn draw(at: vec2f) -> vec4f {
  let away = dot(at, settings.way) - settings.start;
  if (away < 0.0 || away >= settings.length) { return vec4f(0); }
  let size = i32(dot(vec2f(textureDimensions(image0)), settings.way));
  let scale = f32(size) / settings.length;
  let reach = max(1.0, scale);
  let middle = away * scale;
  let line = vec2i(at * settings.way.yx);
  var sum = vec4f(0);
  var total = 0.0;
  var least = vec4f(1e9);
  var most = vec4f(0);
  for (var i = i32(ceil(middle - 2.0 * reach - 0.5)); f32(i) + 0.5 < middle + 2.0 * reach; i++) {
    let c = part(line + vec2i(settings.way) * clamp(i, 0, size - 1));
    let far = (f32(i) + 0.5 - middle) / reach;
    let weight = cubic(far);
    sum += weight * c;
    total += weight;
    if (abs(far) < 1.0) {
      least = min(least, c);
      most = max(most, c);
    }
  }
  return whole(clamp(sum / total, least, most));
}`;
const across = `fn part(at: vec2i) -> vec4f {
  let light = lightOf(textureLoad(image0, at, 0));
  return vec4f(light.rgb * light.a, light.a);
}
fn whole(c: vec4f) -> vec4f { return c; }
${code}`;
const down = `fn part(at: vec2i) -> vec4f { return textureLoad(image0, at, 0); }
fn whole(c: vec4f) -> vec4f { return pictureOf(vec4f(c.rgb / max(c.a, 1e-5), c.a)); }
${code}`;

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
    const old = pixels(image), [width, height] = pixels(size), { size: [w, h], start: [x, y] } = placed(old, [width, height], fit, align);
    if (old[0] === width && old[1] === height && w === width && h === height) return { image };
    const wide = pass({ width, height: old[1], images: [image], code: across, deep: true, settings: { way: [1, 0], start: x, length: w } });
    return { image: pass({ width, height, images: [wide], code: down, settings: { way: [0, 1], start: y, length: h } }) };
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
