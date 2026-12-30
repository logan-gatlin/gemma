import { type Picture, all, warn, type Range, type Step } from "@gemma/core";
import { clamp, memo } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { foresee } from "./foresee.ts";
import { alike, compute } from "./pass.ts";
import { project, pyramid, register } from "./registration.ts";
import { taps } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const { ceil, floor, max, hypot, round } = Math;
const side = 1152, width = 320, height = 192;
const reduce = `@group(0) @binding(0) var small: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var photo: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(small))) { return; }
  let size = textureDimensions(photo);
  let step = (max(size.x, size.y) + ${side - 1}u) / ${side}u;
  var sum = vec3f(0);
  for (var y = 0u; y < step; y++) {
    for (var x = 0u; x < step; x++) {
      sum += textureLoad(photo, id.xy * step + vec2u(x, y), 0).rgb;
    }
  }
  textureStore(small, id.xy, vec4f(sqrt(max(0.0, dot(sum, vec3f(0.2126, 0.7152, 0.0722)))) / f32(step)));
}`;
const warp = `input image: texture;
input across: vec3f;
input down: vec3f;
input depth: vec2f;
${taps("Clear")}
fn draw(at: vec2f) -> vec4f {
  let p = vec3f(at, 1);
  let z = 1 + dot(depth, at);
  let q = vec2f(dot(across, p), dot(down, p)) / z;
  let coverage = saturate(q + 0.5) * saturate(size - q + 0.5);
  if (z <= 0 || any(coverage <= vec2f(0))) { return vec4f(0); }
  return coverage.x * coverage.y * taps(q, vec2f(1));
}`;

const reduced = memo((image: Picture) => {
  const step = ceil(max(image.width, image.height) / side);
  const width = floor(image.width / step), height = floor(image.height / step);
  const { small } = compute({ width, height, code: reduce, images: [image], targets: { small: "r32f" }, once: true });
  return small;
});

function levels(image: Picture) {
  const { width, height, data } = reduced(image);
  return pyramid({ width, height, data: data as Float32Array });
}

const against = memo((reference: Picture) => {
  const { width, height } = reference, step = ceil(max(width, height) / side);
  let base: ReturnType<typeof pyramid> | undefined;
  return memo((image: Picture) => {
    if (image === reference) return image;
    if (!alike(reference, image) || width < 24 * step || height < 24 * step) return null;
    const h = register(base ??= levels(reference), levels(image), step);
    if (!h) return null;
    const dx = round(h[2]), dy = round(h[5]);
    if ([0, width].every(x => [0, height].every(y => {
      const [u, v] = project(h, x, y);
      return hypot(x + dx - u, y + dy - v) < 0.05;
    }))) {
      if (!dx && !dy) return image;
      return pass(warp, { image, across: [1, 0, dx], down: [0, 1, dy], depth: [0, 0] }).image;
    }
    return pass(warp, { image, across: h.slice(0, 3), down: h.slice(3, 6), depth: h.slice(6) }).image;
  });
});

const misses = new WeakMap<Align, Set<number>[]>();

type Row = {
  /** Photos of the same size with overlapping detail. */
  images: readonly (Picture | null)[] | null;
};

type Result = {
  /** Photos in order, with missing edges clear and unmatched frames left unchanged. */
  images: readonly (Picture | null)[] | null;
};

export default class Align {
  static meta = {
    name: "Align", accent: "#8ed6cd",
    description: "Line up a series of photos. Drag across the picture to check each frame",
    tags: ["align images", "registration", "perspective", "handheld", "focus", "stack", "bracket", "time lapse", "scan", "stabilize"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M2 7V2h5M11 2h5v5M2 11v5h5M11 16h5v-5"/><circle cx="9" cy="9" r="3.5"/><path d="M9 4v10M4 9h10"/>
    </svg>`,
  };
  reference: Range<0> & Step<1> = 0;
  inspect: Range<0, 1> = 0;

  execute(rows: readonly Row[]): Result[] {
    foresee(() => [reduce]);
    foreseePass(() => [warp]);
    const faults: Set<number>[] = [];
    misses.set(this, faults);
    const reference = round(this.reference);
    return rows.map(({ images }, index) => {
      if (!images?.length) return { images };
      const anchor = images[reference];
      if (!anchor) throw "Choose an existing picture as the reference, counting from 0";
      const missed: number[] = [], match = against(anchor);
      const aligned = images.map((image, i) => {
        const found = image && match(image);
        if (!found) missed.push(i);
        return found ?? image;
      });
      if (missed.length) {
        faults[index] = new Set(missed);
        warn("Could not align " + missed.join(", ") + ". Left unchanged");
      }
      return { images: aligned };
    });
  }

  display() {
    const { outputs, index } = all<Align>(), images = outputs[index]?.images;
    const missed = misses.get(this)?.[index];
    const count = images?.length ?? 0, i = clamp(floor(this.inspect * count), 0, count - 1);
    const view = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.show(images?.[i] ?? null, 3, 3, width - 6, height - 30);
      if (!count) return;
      const pitch = (width - 12) / count;
      for (let k = 0; k < count; k++) {
        const x = 6 + pitch * (k + 0.5), color = missed?.has(k) ? "fault" : k === round(this.reference) ? "hand" : "steel";
        p.rect(x - pitch * 0.45, height - 15, max(1, pitch * 0.9), 6, { fill: color, radius: 2 });
        if (k === i) p.circle(x, height - 12, 6, { fill: "bright", stroke: "#141b20", width: 2, lift: 1 });
      }
      p.show(i, 8, 8, 32, 21, { fill: "glass", color: "bright", radius: 4, align: "center", size: 13 });
      p.rect(0, 0, width, height, { cursor: "ew-resize", onDrag: ({ x }) => { this.inspect = clamp((x - 6) / (width - 12)); } });
    }).ports({ input: "images", output: "images" });
    return plate(view, field("reference", { min: 0, max: max(0, count - 1), step: 1 }));
  }
}
