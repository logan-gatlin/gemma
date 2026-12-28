import { brightnessOf, choice, input, node, number, optional, output, setting, texture, vector, type Picture, type Pull, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate } from "@gemma/ui";
import { handle } from "./board.ts";
import { applied, inverse, lab, product, three, type Rows } from "./matrices.ts";
import { pixelsAs } from "./pass.ts";
import { foreseePass, pass } from "./shading.ts";

const width = 320, height = 210, limits = { min: 0, max: 1 }, point = vector(2, limits);
const { min, max, abs, log2, hypot } = Math;
const { minus, plus, dot } = vectors;
const corners = ["topLeft", "topRight", "bottomRight", "bottomLeft"] as const;
const cornerPatches = [0, 5, 23, 18];
const reference: readonly Vector3[] = [
  [0.173, 0.082128, 0.056758], [0.568331, 0.292711, 0.218382], [0.103472, 0.195963, 0.331537],
  [0.101527, 0.148928, 0.051951], [0.221543, 0.215883, 0.43474], [0.107963, 0.514366, 0.412954],
  [0.747218, 0.200704, 0.028181], [0.057504, 0.105131, 0.403174], [0.566816, 0.084338, 0.119749],
  [0.111059, 0.0423, 0.143045], [0.345571, 0.508763, 0.049457], [0.794593, 0.359473, 0.020586],
  [0.017045, 0.050204, 0.292268], [0.056014, 0.300139, 0.068768], [0.455985, 0.030402, 0.040887],
  [0.85728, 0.567715, 0.006829], [0.533631, 0.088648, 0.307662], [-0.037539, 0.246991, 0.400535],
  [0.911769, 0.915176, 0.894048], [0.579642, 0.592091, 0.59378], [0.354888, 0.365412, 0.367785],
  [0.190058, 0.191815, 0.193202], [0.08521, 0.088899, 0.092618], [0.030373, 0.031182, 0.032822],
];

const read = `input image: texture;
input patches: array<vec2f>;
input side: i32;
input parts: i32;
fn draw(at: vec2f) -> vec4f {
  let tile = vec2i(i32(at.x) % parts, i32(at.y));
  let origin = vec2i(patches[i32(at.x) / parts]);
  let start = tile * side / parts;
  let end = (tile + 1) * side / parts;
  var sum = vec3f(0);
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let c = textureLoad(image, origin + vec2i(x, y), 0);
      if (c.a < 1) { return vec4f(0, 0, 0, 0); }
      if (any(c.rgb >= vec3f(1))) { return vec4f(0, 0, 0, 0.25); }
      if (any(c.rgb <= vec3f(0))) { return vec4f(0, 0, 0, 0.5); }
      sum += c.rgb;
    }
  }
  let scale = f32(parts) / f32(side);
  return vec4f(sum * scale * scale, 1);
}`;
const balance = `input image: texture;
input red: vec3f;
input green: vec3f;
input blue: vec3f;
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  return vec4f(dot(red, c.rgb), dot(green, c.rgb), dot(blue, c.rgb), c.a);
}`;

function grid(points: readonly Vector2[]) {
  const [a, b, c, d] = points, e = minus(c, a), f = minus(d, b), g = minus(b, a);
  const cross = (p: Vector2, q: Vector2) => p[0] * q[1] - p[1] * q[0];
  const t = cross(g, f) / cross(e, f), s = cross(g, e) / cross(e, f);
  if (!(t > 0 && t < 1 && s > 0 && s < 1)) return null;
  return reference.map((_, i): Vector2 => {
    const u = i % 6 / 5, v = Math.floor(i / 6) / 3;
    const weights = [(1 - u) * (1 - v) * (1 - t), u * (1 - v) * (1 - s), u * v * t, (1 - u) * v * s];
    const sum = weights.reduce((a, b) => a + b);
    const at = (k: number) => points.reduce((n, p, i) => n + p[k] * weights[i], 0) / sum;
    return [at(0), at(1)];
  });
}

function graySpot({ width, height }: Picture, [u, v]: Vector2, side: number) {
  const span = min(max(1, Math.round(side * width)), height) / width, x = span / 2, y = x * width / height;
  const spot: Vector2 = [clamp(u, x, 1 - x), clamp(v, y, 1 - y)];
  return { spot, span };
}

function patchSize({ width, height }: Picture, spots: readonly Vector2[]) {
  let gap = Infinity;
  spots.forEach(([x, y], i) => {
    const distance = (j: number) => hypot(x - spots[j][0], (y - spots[j][1]) * height / width);
    if (i % 6) gap = min(gap, distance(i - 1));
    if (i >= 6) gap = min(gap, distance(i - 6));
  });
  return gap / 3;
}

function samples(image: Picture, spots: readonly Vector2[], span: number) {
  const { width, height } = image, side = max(1, Math.round(span * width));
  const patches = spots.map(([x, y]) => [Math.round(x * width - side / 2), Math.round(y * height - side / 2)]);
  if (patches.some(([x, y]) => x < 0 || y < 0 || x + side > width || y + side > height)) return null;
  const parts = min(32, Math.ceil(side / 16)), across = parts * spots.length;
  const data = pixelsAs(pass(read, { image, patches, side, parts, size: [across, parts] }).image, "rgba16f");
  return spots.map((_, i) => {
    const color = three(() => 0);
    for (let y = 0; y < parts; y++) for (let x = 0; x < parts; x++) {
      const offset = 4 * (y * across + parts * i + x), flag = data[offset + 3];
      if (flag < 1) return { color: three(() => 0), fault: flag === 0 ? "partly transparent" : flag < 0.5 ? "too bright" : "too dark" };
      for (let k = 0; k < 3; k++) color[k] += data[offset + k] / (parts * parts);
    }
    return { color, fault: null };
  });
}

function profile(seen: readonly Vector3[]) {
  const weights = reference.map((color, i) => min(...seen[i]) > 0 ? 1 / brightnessOf(...color) : 0);
  const valid = weights.filter(Boolean).length;
  if (valid < 16) return null;
  const grays = weights.slice(18).flatMap((weight, i) => weight ? [i + 18] : []);
  const lights = grays.map(i => brightnessOf(...seen[i]));
  if (lights.length < 4 || lights.some((n, i) => i > 0 && n >= lights[i - 1])) return null;
  const ratios = grays.map((i, j) => lights[j] * weights[i]);
  if (max(...ratios) > 1.6 * min(...ratios)) return null;
  const sum = (colors: readonly Vector3[]) => three(r => three(k =>
    seen.reduce((n, c, i) => n + weights[i] * colors[i][r] * c[k], 0)));
  const normal = inverse(sum(seen)), fit = product(sum(reference), normal);
  const row = (colors: readonly Vector3[]) => three(k => colors.reduce((n, c, i) => i < 18 ? n : n + weights[i] * c[k], 0));
  const actual = row(seen), expected = row(reference), level = brightnessOf(...expected);
  const tint = applied(inverse(fit), three(k => expected[k] - level));
  const lamp = three(k => (actual[k] - tint[k]) / level), axis = applied(normal, lamp);
  const matrix = three(i => plus(fit[i], axis, (1 - dot(fit[i], lamp)) / dot(axis, lamp)));
  if (lamp.some(n => !(n > 0)) || matrix.flat().some(n => !(abs(n) <= 100))) return null;
  const errors = seen.map((c, i) => weights[i] ? hypot(...minus(lab(applied(matrix, c)), lab(reference[i]))) : 0);
  const difference = errors.reduce((a, b) => a + b) / valid;
  return difference < 12 ? { matrix, stops: lamp.map(n => -log2(n)), difference } : null;
}

function chart(image: Picture, points: readonly Vector2[]) {
  let best;
  for (const turn of [0, 1]) {
    const spots = grid(turn ? [...points.slice(1), points[0]] : points);
    if (!spots) throw "Keep the four corners of the chart in order";
    const patches = samples(image, spots, patchSize(image, spots));
    if (!patches) continue;
    for (const across of [false, true]) for (const down of [false, true]) {
      const order = spots.map((_, i) => {
        const x = i % 6, y = Math.floor(i / 6);
        return (down ? 3 - y : y) * 6 + (across ? 5 - x : x);
      });
      const result = profile(order.map(i => patches[i].color));
      if (!result || best && best.difference <= result.difference) continue;
      const white = (turn + cornerPatches.indexOf(order[18])) % 4;
      const missed = patches.flatMap(({ fault }, i) => fault ? [i] : []);
      best = { ...result, spots, white, missed, turn };
    }
  }
  if (!best) throw "Could not identify the chart. Place the handles on all four corner patches and keep the gray row visible";
  return best;
}

function gray(image: Picture, spot: Vector2, side: number, expose: boolean) {
  const field = graySpot(image, spot, side), patch = samples(image, [field.spot], field.span)?.[0];
  if (!patch) throw "Keep the entire gray field inside the picture";
  if (patch.fault) throw "The gray field is " + patch.fault + (patch.fault === "partly transparent" ? "" : " to measure");
  const level = expose ? 0.18 : brightnessOf(...patch.color), gains = patch.color.map(n => level / n);
  const matrix: Rows = three(r => three(k => r === k ? gains[r] : 0));
  return { matrix, stops: gains.map(log2), difference: null, spots: null, white: null, missed: [] as number[], turn: 0 };
}

type Correction = ReturnType<typeof chart> | ReturnType<typeof gray>;

export default node({
  name: "Neutral", accent: "#ffcc77",
  description: "Point to a gray patch to balance the light. Match its exposure to 18% gray or measure a ColorChecker by its four corner patches",
  tags: ["gray card", "grey card", "white balance", "color cast", "calibrate", "exposure", "chart", "eyedropper"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <path d="M2 6V2h4m6 0h4v4m0 6v4h-4m-6 0H2v-4"/><circle cx="9" cy="9" r="4"/><path d="M9 5a4 4 0 0 0 0 8Z" fill="currentColor"/>
  </svg>`,
  settings: {
    mode: setting(choice("Balance", "18% gray", "24 patches"), "Balance"),
    reading: setting(number(), 0),
    spot: setting(point, [0.5, 0.5]),
    side: setting(number({ min: 0.005, max: 0.5 }), 0.12),
    topLeft: setting(point, [1 / 12, 1 / 8]), topRight: setting(point, [11 / 12, 1 / 8]),
    bottomRight: setting(point, [11 / 12, 7 / 8]), bottomLeft: setting(point, [1 / 12, 7 / 8]),
  },
  inputs: {
    image: input(texture(), null, "The picture to correct."),
    card: input(optional(texture()), null, "A card in the same light, or leave empty to pick a patch in the picture itself."),
  },
  outputs: { image: output(texture(), "The picture balanced in linear light.") },
  execute(given, last) {
    foreseePass(() => [read, balance]);
    const { image, card, mode, spot, side, reading } = given;
    if (!image) return { image: null, key: null, correction: null };
    const source = card ?? image, points = mode === "24 patches" ? corners.map(k => given[k]) : null;
    const key = JSON.stringify([mode, points ?? [spot, side], reading]);
    const correction: Correction = last.key === key && last.card === card ? last.correction :
      points ? chart(source, points) : gray(source, spot, side, mode === "18% gray");
    const [red, green, blue] = correction.matrix;
    return { ...pass(balance, { image, red, green, blue }), correction, key };
  },
  display(given, last) {
    const { card, image, mode, spot, side } = given, source = card ?? image, reading = given.reading + 1;
    const correction: Correction | null = image && !last.error ? last.correction : null;
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const [left, top, w, h] = p.show(source, 9, 9, width - 18, height - 18).box;
      if (!source) return;
      const at = ([x, y]: Vector2): Vector2 => [left + x * w, top + y * h];
      const pick = ({ x, y }: Pull) => [clamp((x - left) / w), clamp((y - top) / h)];
      if (mode === "24 patches") {
        const points = corners.map(k => given[k]);
        (correction?.spots ?? grid(points))?.forEach((spot, i) => {
          p.circle(...at(spot), 3.5, { stroke: "#0b1013", width: 3 });
          p.circle(...at(spot), 3.5, { stroke: correction?.missed.includes(i) ? "fault" : "bright", width: 1.4 });
        });
        corners.forEach((key, i) => {
          const missed = correction && correction.missed.includes(cornerPatches[(i - correction.turn + 4) % 4]);
          const dot = missed ? "fault" : i === correction?.white ? "hand" : "bright";
          handle(p, at(points[i]), { dot, onDrag: { [key]: pick, reading } });
        });
      } else {
        const field = graySpot(source, spot, side), [x, y] = at(field.spot), r = field.span * w / 2;
        p.rect(left, top, w, h, { cursor: "crosshair", onDrag: { spot: pick, reading } });
        for (const [stroke, weight] of [["#0b1013", 3], ["hand", 1.5]] as const)
          p.rect(x - r, y - r, 2 * r, 2 * r, { stroke, width: weight });
        handle(p, [x + r, y + r], { r: 5, onDrag: { reading, side: ({ dx, dy }) => moved(side, dx + dy, 1 / w, { min: 0.005, max: 0.5 }) } });
      }
    }).overflowHidden().ports({ input: "image", output: "image" });
    const meter = canvas(width, 27, p => {
      p.rect(0, 0, width, 27, "glass");
      if (!correction) return;
      const { stops, difference, missed } = correction;
      const labels = stops.map((v, i) => `${"RGB"[i]} ${v >= 0 ? "+" : ""}${v.toFixed(2)}`);
      const score = difference === null ? "" : "   ΔE " + difference.toFixed(1);
      const count = missed.length ? "   " + (24 - missed.length) + "/24" : "";
      p.show(labels.join("   ") + " EV" + score + count, 5, 0, width - 10, 27, { color: "cable", size: missed.length ? 12 : 13 });
    }).ports({ input: "card" });
    return plate(face, meter, field("mode", { label: "" }));
  },
});
