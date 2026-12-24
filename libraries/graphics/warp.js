import { choice, glance, gp, input, instruments, mediaError, number, texture, union, vector } from "@gemma/core";
import { grip, pair, pin } from "./board.js";
import { pass } from "./pass.js";
import { edgeKinds, taps } from "./resample.js";

const push = `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  let far = 2.0 * displayRGB(c.rgb / max(c.a, 1e-5)).rg - 1.0;
  return vec4f(c.a * sign(far) * max(vec2f(0), abs(far) - 0.006) / 0.994, 0, 1);
}`;
const along = `fn draw(at: vec2f) -> vec4f { return vec4f(vec2f(-1, 1) * textureLoad(image0, vec2i(at), 0).rg, 0, 1); }`;
const place = `fn place(at: vec2f) -> vec2f {
  return at - settings.amount * textureSampleLevel(image1, smoothly, at / vec2f(textureDimensions(image0)), 0.0).rg;
}
`;
const folds = {
  clear: "place", held: "place",
  repeated: "size * fract(place / size)",
  mirrored: "size * (1.0 - abs(1.0 - 2.0 * fract(0.5 * place / size)))",
};
const code = edges => place + taps(edges) + `fn cover(place: vec2f) -> f32 {
  let size = vec2f(textureDimensions(image0));
  let both = ${edges === "clear" ? "saturate(place + 0.5) * saturate(size - place + 0.5)" : "vec2f(1)"};
  return both.x * both.y;
}
fn soft(place: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image0));
  return cover(place) * textureSampleLevel(image0, smoothly, ${folds[edges]} / size, 0.0);
}
fn draw(at: vec2f) -> vec4f {
  let half = vec2f(0.5, -0.5);
  let reach = max(distance(place(at - 0.5), place(at + 0.5)), distance(place(at - half), place(at + half))) / sqrt(2.0);
  let spread = saturate(reach - 1.0);
  var sharp = vec4f(0);
  if (spread < 1.0) {
    let to = place(at);
    sharp = cover(to) * taps(to, vec2f(1));
    if (spread < 0.01) { return sharp; }
  }
  let one = vec2f(0.375, 0.125);
  let two = vec2f(-0.125, 0.375);
  let sum = soft(place(at + one)) + soft(place(at - one)) + soft(place(at + two)) + soft(place(at - two));
  return mix(sharp, sum / 4.0, spread);
}`;

const { abs, ceil, floor, max, min, round, sign } = Math;
const face = { width: 266, height: 166 }, rim = 12, center = [face.width / 2, face.height / 2];
const both = amount => typeof amount === "number" ? [amount, amount] : amount;
const scaleOf = ({ width, height }) => min((face.width - 2 * rim) / width, (face.height - 2 * rim) / height);
const measured = map => map.texture.format === "rg32f";
const reachOf = (map, { width, height }, [x, y]) => measured(map) ? [x * width / map.texture.width, y * height / map.texture.height] : [x, y];
const pushes = new WeakMap();
function pushOf(map) {
  const { width, height } = map.texture;
  if (!pushes.has(map)) pushes.set(map, pass({ width, height, images: [map], code: measured(map) ? along : push }));
  return pushes.get(map);
}

const threads = new WeakMap();

function joined(links, spot) {
  const line = [];
  for (const most of [1, 2]) for (const [start, left] of links) if (left.length && left.length <= most) {
    line.push("M" + spot(start));
    for (let last = start, next; (next = links.get(last).pop()) !== undefined; last = next) {
      const back = links.get(next);
      back.splice(back.indexOf(last), 1);
      line.push("L" + spot(next));
    }
  }
  return line.join("");
}

function thread(map, { width, height }, amount, [left, top, w, h]) {
  const numbers = measured(map), seen = glance(map, numbers ? "rg32f" : "rgba8");
  if (!seen) return "M0 0";
  const key = [width, height, ...amount].join(), known = threads.get(seen.data);
  if (known?.key === key) return known.path;
  const sizes = [width, height], cells = sizes.map(n => max(1, round(12 * n / max(...sizes))));
  const columns = max(2, round(w / 5)), rows = max(2, round(h / 5)), wide = columns + 1;
  const path = cells.map((count, axis) => {
    const field = new Float64Array(wide * (rows + 1)), lines = Array.from({ length: count + 1 }, () => new Map());
    for (let y = 0, i = 0; y <= rows; y++) for (let x = 0; x <= columns; x++, i++) {
      const at = (numbers ? 2 : 4) * (min(seen.height - 1, floor(y / rows * seen.height)) * seen.width + min(seen.width - 1, floor(x / columns * seen.width)));
      const far = 2 * seen.data[at + axis] / 255 - 1;
      const push = numbers ? (axis ? 1 : -1) * seen.data[at + axis] : sign(far) * max(0, abs(far) - 0.006) / 0.994 * seen.data[at + 3] / 255;
      field[i] = count * (axis ? y / rows + amount[1] * push / height : x / columns - amount[0] * push / width);
    }
    const value = k => max(0.02, min(count - 0.02, k));
    for (let y = 0; y < rows; y++) for (let x = 0; x < columns; x++) {
      const i = y * wide + x, a = field[i], b = field[i + 1], c = field[i + wide + 1], d = field[i + wide];
      const least = min(a, b, c, d), most = max(a, b, c, d);
      if (most - least > 3) continue;
      for (let k = max(0, ceil(least - 0.02)); k <= min(count, floor(most + 0.02)); k++) {
        const line = value(k), links = lines[k], ends = [];
        if ((a < line) !== (b < line)) ends.push(2 * i);
        if ((b < line) !== (c < line)) ends.push(2 * i + 3);
        if ((c < line) !== (d < line)) ends.push(2 * (i + wide));
        if ((d < line) !== (a < line)) ends.push(2 * i + 1);
        ends.forEach((end, e) => links.has(end) ? links.get(end).push(ends[e ^ 1]) : links.set(end, [ends[e ^ 1]]));
      }
    }
    return lines.map((links, k) => joined(links, end => {
      const i = end >> 1, down = end & 1, x = i % wide, y = (i - x) / wide, part = (value(k) - field[i]) / (field[i + (down ? wide : 1)] - field[i]);
      return gp.point([left + (x + (down ? 0 : part)) * w / columns, top + (y + (down ? part : 0)) * h / rows]);
    })).join("");
  }).join("") || "M0 0";
  threads.set(seen.data, { key, path });
  return path;
}

export default {
  name: "Warp",
  description: "Push the pixels of a picture as far as the colors of a map say",
  tags: ["displace", "displacement map", "distort", "bend", "ripple", "glass", "refraction", "turbulent displace", "liquify", "heat haze", "wave"],
  accent: "#c9a2ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2H16V16H2Z" fill="currentColor" fill-opacity=".2"/><path d="M6.7 2C9.5 6.5 4 11.5 6.7 16M11.3 2C14.1 6.5 8.6 11.5 11.3 16M2 6.7C6.5 9.5 11.5 4 16 6.7M2 11.3C6.5 14.1 11.5 8.6 16 11.3"/>
  </svg>`,
  inputs: {
    image: texture(), map: texture(),
    amount: input(union(vector(2), number()), [100, 100]),
    edges: input(choice(...edgeKinds), "held"),
  },
  validate: { amount: vector(2) },
  outputs: { image: texture() },
  execute({ inputs: { image, map, amount, edges } }) {
    if ([image, map, amount, edges].includes(null)) return null;
    const [across, up] = reachOf(map, image.texture, both(amount)), { width, height } = image.texture;
    if (!across && !up) return { image };
    return { image: pass({ width, height, images: [image, pushOf(map)], code: code(edges), settings: { amount: [across, -up] } }) };
  },
  actions: {
    push({ start, inputs, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const scale = scaleOf(inputs.image.texture);
      const amount = [dx * 26, -dy * 26].map((moved, i) => {
        if (!moved) return start.amount[i];
        const next = start.amount[i] + moved / scale * (shift ? 0.1 : 1);
        return !shift && abs(next) * scale < 4 ? 0 : round(next);
      });
      return { amount };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, map = ports.map.value, result = output("image");
    const amount = instruments.sample(context, "amount"), shown = image && map && amount && both(amount), locked = ports.amount.connected;
    const pulled = shown && !measured(map), scale = shown && scaleOf(image.texture), size = shown && [image.texture.width, image.texture.height].map(n => max(1, n * scale));
    const tip = shown && shown.map((n, i) => max(10, min(2 * center[i] - 10, center[i] + (i ? -1 : 1) * n * scale)));
    const panel = instruments.picturePanel(null, {
      ...face, note: shown ? "" : "—", fault: result && mediaError(result),
      paint(p) {
        if (!shown) return;
        const frame = [...size.map((n, i) => center[i] - n / 2), ...size], line = `M${center.join(" ")}L${tip.join(" ")}`;
        p.draw.checks(...frame, 6);
        if (result) p.draw.image(result, ...frame);
        const net = thread(map, image.texture, reachOf(map, image.texture, shown), frame);
        p.path(net, "#0b101370", 2.6);
        p.path(net, instruments.ivory + "d0", 1);
        if (!pulled) return;
        p.draw.circle(...center, 4.4, { fill: "#0b1013b0" });
        p.path(line, "#0b1013b0", 4.6);
        p.path(line, instruments.amber, 2);
        p.draw.circle(...center, 2.8, { fill: instruments.amber });
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: pulled && !locked ? [grip(tip, "push", 13)] : [],
    });
    return [
      instruments.mount(panel, { image: center[1] - 30, map: center[1] + 30 }, { image: center[1] }),
      pair(context, "amount", ["Across", "Up"], map && measured(map) ? { step: 0.01, unit: "×" } : { step: 1, unit: "px" }),
      instruments.bank("edges", edgeKinds, { labels: ["Clear", "Held", "Repeated", "Mirrored"] }),
    ];
  },
};
