import { choice, glance, gp, input, instruments, node, number, output, texture, ui, union, vector, type Picture, type Size, type Vector2, type Vector4, setting } from "@gemma/core";
import { filled, memo } from "@gemma/core/internal.ts";
import { hub, pin } from "./board.ts";
import { kindOf, later, pixelsAs } from "./pass.ts";
import { edgeKinds, taps, type Edges } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const push = (seen: string) => `input map: texture;
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(map, vec2i(at), 0);
  let far = 2.0 * ${seen} - 1.0;
  return vec4f(c.a * sign(far) * max(vec2f(0), abs(far) - 0.006) / 0.994, 0, 1);
}`;
const place = `input image: texture;
input push: texture;
input amount: vec2f;
fn place(at: vec2f) -> vec2f {
  return at - amount * look(push, at).rg;
}
`;
const folds = {
  Clear: "place", Held: "place",
  Repeated: "size * fract(place / size)",
  Mirrored: "size * (1.0 - abs(1.0 - 2.0 * fract(0.5 * place / size)))",
};
const code = (edges: Edges) => place + taps(edges) + `fn cover(place: vec2f) -> f32 {
  let both = ${edges === "Clear" ? "saturate(place + 0.5) * saturate(size - place + 0.5)" : "vec2f(1)"};
  return both.x * both.y;
}
fn soft(place: vec2f) -> vec4f {
  return cover(place) * textureSampleLevel(image, smoothly, ${folds[edges]} / size, 0.0);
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
const pushed = (far: number) => sign(far) * max(0, abs(far) - 0.006) / 0.994;
type Read = (data: ArrayLike<number>, at: number, axis: number) => number;
const kinds: Readonly<Record<"rg32f" | "r32f" | "rgba8", { readonly code: string; readonly read: Read }>> = {
  rg32f: {
    code: "input map: texture;\nfn draw(at: vec2f) -> vec4f { return vec4f(vec2f(-1, 1) * textureLoad(map, vec2i(at), 0).rg, 0, 1); }",
    read: (data, at, axis) => (axis ? 1 : -1) * data[2 * at + axis],
  },
  r32f: { code: push("c.rg"), read: (data, at) => pushed(2 * data[at] - 1) },
  rgba8: { code: push("displayRGB(c.rgb / max(c.a, 1e-5)).rg"), read: (data, at, axis) => pushed(2 * data[4 * at + axis] / 255 - 1) * data[4 * at + 3] / 255 },
};
const sortOf = (map: Picture) => {
  const kind = kindOf(map);
  return kind === "r8" ? "r32f" : kind === "rg32f" || kind === "r32f" ? kind : "rgba8";
};
const face = { width: 266, height: 166 }, center: Vector2 = [face.width / 2, face.height / 2], frameOf = (image: Picture) => gp.fit(image, face, 12);
const both = (amount: number | Vector2): Vector2 => typeof amount === "number" ? [amount, amount] : amount;
export const measured = (map: Picture) => kindOf(map) === "rg32f";
export const reachOf = (map: Picture, { width, height }: Size, [x, y]: Vector2): Vector2 => measured(map) ? [x * width / map.width, y * height / map.height] : [x, y];
const pushedBy = memo((map: Picture) => pass(kinds[sortOf(map)].code, { map }).image);
export function pushOf(map: Picture) {
  foreseePass(() => Object.values(kinds).map(({ code }) => code));
  return pushedBy(map);
}

type Links = Map<number, number[]>;
const threads = new WeakMap<Picture, { readonly key: string; readonly path: string }>();

function joined(links: Links, spot: (end: number) => string) {
  const line = [];
  for (const most of [1, 2]) for (const [start, left] of links) if (left.length && left.length <= most) {
    line.push("M" + spot(start));
    for (let last = start, next: number | undefined; (next = links.get(last)?.pop()) !== undefined; last = next) {
      const back = links.get(next) ?? [];
      back.splice(back.indexOf(last), 1);
      line.push("L" + spot(next));
    }
  }
  return line.join("");
}

function thread(map: Picture, { width, height }: Size, amount: Vector2, [left, top, w, h]: Vector4) {
  const kind = sortOf(map), seen = glance(map);
  if (!seen) return "M0 0";
  const data = pixelsAs(seen, kind);
  const key = [width, height, ...amount].join(), known = threads.get(map);
  if (known?.key === key) return known.path;
  const sizes = [width, height], cells = sizes.map(n => max(1, round(12 * n / max(...sizes))));
  const columns = max(2, round(w / 5)), rows = max(2, round(h / 5)), wide = columns + 1;
  const path = cells.map((count, axis) => {
    const field = new Float64Array(wide * (rows + 1)), lines = Array.from({ length: count + 1 }, () => new Map());
    for (let y = 0, i = 0; y <= rows; y++) for (let x = 0; x <= columns; x++, i++) {
      const at = min(seen.height - 1, floor(y / rows * seen.height)) * seen.width + min(seen.width - 1, floor(x / columns * seen.width));
      const push = kinds[kind].read(data, at, axis);
      field[i] = count * (axis ? y / rows + amount[1] * push / height : x / columns - amount[0] * push / width);
    }
    const value = (k: number) => max(0.02, min(count - 0.02, k));
    for (let y = 0; y < rows; y++) for (let x = 0; x < columns; x++) {
      const i = y * wide + x, a = field[i], b = field[i + 1], c = field[i + wide + 1], d = field[i + wide];
      const least = min(a, b, c, d), most = max(a, b, c, d);
      if (most - least > 3) continue;
      for (let k = max(0, ceil(least - 0.02)); k <= min(count, floor(most + 0.02)); k++) {
        const line = value(k), links = lines[k], ends: number[] = [];
        if ((a < line) !== (b < line)) ends.push(2 * i);
        if ((b < line) !== (c < line)) ends.push(2 * i + 3);
        if ((c < line) !== (d < line)) ends.push(2 * (i + wide));
        if ((d < line) !== (a < line)) ends.push(2 * i + 1);
        ends.forEach((end, e) => {
          const link = links.get(end);
          if (link) link.push(ends[e ^ 1]);
          else links.set(end, [ends[e ^ 1]]);
        });
      }
    }
    return lines.map((links, k) => joined(links, end => {
      const i = end >> 1, down = end & 1, x = i % wide, y = (i - x) / wide, part = (value(k) - field[i]) / (field[i + (down ? wide : 1)] - field[i]);
      return gp.point([left + (x + (down ? 0 : part)) * w / columns, top + (y + (down ? part : 0)) * h / rows]);
    })).join("");
  }).join("") || "M0 0";
  threads.set(map, { key, path });
  return path;
}

export default node({
  name: "Warp",
  description: "Push the pixels of a picture as far as the colors of a map say",
  tags: ["displace", "distort", "displacement map", "liquify", "bend", "ripple", "glass", "refraction", "turbulent displace", "heat haze", "wave"],
  accent: "#c9a2ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2H16V16H2Z" fill="currentColor" fill-opacity=".2"/><path d="M6.7 2C9.5 6.5 4 11.5 6.7 16M11.3 2C14.1 6.5 8.6 11.5 11.3 16M2 6.7C6.5 9.5 11.5 4 16 6.7M2 11.3C6.5 14.1 11.5 8.6 16 11.3"/>
  </svg>`,
  settings: { edges: setting(choice(...edgeKinds), "Held") },
  inputs: {
    image: input(texture(), null, "The picture to push around."),
    map: input(texture(), null, "Which way each pixel is pushed: red for across, green for up."),
    amount: input(union(vector(2), number()), [100, 100], "How far the pixels are pushed at most, in pixels."),
  },
  outputs: { image: output(texture(), "The pushed picture.") },
  execute(given) {
    const { edges } = given;
    foreseePass(() => [code(edges)]);
    if (!filled(given)) return null;
    const { image, map, amount } = given, far = both(amount);
    return { image: far.every(n => !n) ? image : later(image, [map], () => {
      const [across, up] = reachOf(map, image, far);
      return pass(code(edges), { image, push: pushOf(map), amount: [across, -up] }).image;
    }) };
  },
  actions: {
    push({ start: { image, amount }, dx, dy, moved }) {
      if (!image || !amount || typeof amount === "number") return {};
      const unit = 1 / frameOf(image).scale;
      return { amount: [moved(amount[0], dx, unit, { stops: [0] }), moved(amount[1], -dy, unit, { stops: [0] })] };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value, map = ports.map.value, result = outputs.image;
    const amount = instruments.sample(context, "amount"), shown = image && map && amount !== null && both(amount), locked = ports.amount.connected, ink = locked ? instruments.mint : instruments.amber;
    const frame = shown ? frameOf(image) : null, tip = shown && frame && !measured(map) ? gp.within(frame.at(shown), face, 10) : null;
    const panel = instruments.picturePanel(result, {
      ...face, frame,
      paint(p) {
        if (!shown || !frame) return;
        const net = thread(map, image, reachOf(map, image, shown), frame.box);
        p.path(net, "#0b101370", 2.6);
        p.path(net, instruments.ivory + "d0", 1);
        if (!tip) return;
        p.guide(gp.trail([center, tip]), ink, 1.8);
        hub(p, center, ink);
        pin(p, tip, { locked, dot: instruments.amber });
      },
      grips: tip ? [instruments.grip(tip, !locked && "push")] : [],
    });
    return [
      instruments.mount(panel, { image: center[1] - 30, map: center[1] + 30 }, { image: center[1] }),
      ui.vector("amount", ["Across", "Up"], map && measured(map) ? { unit: "×", step: 0.01 } : { unit: "px", step: 1 }),
      ui.select("edges"),
    ];
  },
});
