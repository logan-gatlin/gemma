import { gp, type Picture, type Size, type Table, type Vector2, type Vector4, all } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";
import { sampled } from "./monitor.ts";
import { foresee } from "./foresee.ts";
import { alike, compute, later, toneOf, tonesOf } from "./pass.ts";
import { foreseePass, pass } from "./shading.ts";

const shrink = (level: string) => `input image: texture;
input far: vec2f;
fn level(at: vec2f) -> f32 {
  let c = textureSampleLevel(image, smoothly, at / vec2f(textureDimensions(image)), 0.0);
  return ${level};
}
fn draw(at: vec2f) -> vec4f {
  let to = at * far;
  let a = level(to - far);
  let b = level(to + vec2f(0, -far.y));
  let c = level(to + vec2f(far.x, -far.y));
  let d = level(to + vec2f(-far.x, 0));
  let e = level(to);
  let f = level(to + vec2f(far.x, 0));
  let g = level(to + vec2f(-far.x, far.y));
  let h = level(to + vec2f(0, far.y));
  let i = level(to + far);
  return vec4f((a + c + g + i + 2.0 * (b + d + f + h) + 4.0 * e) / 16.0, (c + 2.0 * f + i - a - 2.0 * d - g) / 8.0, (g + 2.0 * h + i - a - 2.0 * b - c) / 8.0, 1);
}`;

const follow = (first: boolean, last: boolean) => `input newer: texture;
input older: texture;
${first ? "" : "input coarse: texture;"}
fn now(at: vec2i) -> vec3f {
  return textureLoad(newer, clamp(at, vec2i(0), vec2i(size) - 1), 0).rgb;
}
fn before(at: vec2f) -> f32 {
  return textureSampleLevel(older, smoothly, at / vec2f(textureDimensions(older)), 0.0).r;
}
fn differs(at: vec2f, way: vec2f) -> f32 {
  var sum = 0.0;
  var squares = 0.0;
  for (var y = -1; y < 2; y++) {
    for (var x = -1; x < 2; x++) {
      let off = 2 * vec2i(x, y);
      let gap = now(vec2i(at) + off).x - before(at + vec2f(off) + way);
      sum += gap;
      squares += gap * gap;
    }
  }
  return squares / 9.0 - sum * sum / 81.0;
}
fn draw(at: vec2f) -> vec4f {
  var way = vec2f(0);
${first ? "" : `  var least = differs(at, way);
  let small = vec2f(textureDimensions(coarse));
  let ratio = size / small;
  for (var i = 0; i < 5; i++) {
    let off = array(vec2f(0), vec2f(-1), vec2f(1, -1), vec2f(-1, 1), vec2f(1))[i];
    let guess = ratio * textureSampleLevel(coarse, smoothly, (at / ratio + 0.75 * off) / small, 0.0).xy;
    let cost = differs(at, guess);
    if (cost < least) {
      least = cost;
      way = guess;
    }
  }
`}  for (var turn = 0; turn < 3; turn++) {
    var m = vec3f(0);
    var v = vec2f(0);
    var slopes = vec2f(0);
    var gaps = 0.0;
    var total = 0.0;
    for (var y = -3; y < 4; y++) {
      for (var x = -3; x < 4; x++) {
        let off = vec2i(x, y);
        let weight = exp(-0.16 * f32(x * x + y * y));
        let c = now(vec2i(at) + off);
        let gap = c.x - before(at + vec2f(off) + way);
        m += weight * vec3f(c.y * c.y, c.y * c.z, c.z * c.z);
        v += weight * c.yz * gap;
        slopes += weight * c.yz;
        gaps += weight * gap;
        total += weight;
      }
    }
    m = m / total - vec3f(slopes.x * slopes.x, slopes.x * slopes.y, slopes.y * slopes.y) / (total * total) + vec3f(2e-6, 0, 2e-6);
    v = v / total - slopes * gaps / (total * total);
    let jump = vec2f(m.z * v.x - m.y * v.y, m.x * v.y - m.y * v.x) / (m.x * m.z - m.y * m.y);
    way += clamp(jump, vec2f(-2), vec2f(2));
  }
${last ? `  var means = vec2f(0);
  var gaps = vec2f(0);
  var total = 0.0;
  for (var y = -3; y < 4; y++) {
    for (var x = -3; x < 4; x++) {
      let off = vec2i(x, y);
      let weight = exp(-0.16 * f32(x * x + y * y));
      let gap = now(vec2i(at) + off).x - vec2f(before(at + vec2f(off)), before(at + vec2f(off) + way));
      means += weight * gap;
      gaps += weight * gap * gap;
      total += weight;
    }
  }
  gaps = gaps / total - means * means / (total * total);
  way *= smoothstep(5e-7, 1.5e-6, gaps.x - gaps.y) * smoothstep(0.3, 0.55, 1.0 - gaps.y / max(gaps.x, 1e-9));
` : ""}  return vec4f(way, 0, 1);
}`;
const steps: Table<string> = Object.fromEntries([true, false].flatMap(first => [true, false].map(last => [`${first} ${last}`, follow(first, last)])));

const agree = `input found: texture;
fn draw(at: vec2f) -> vec4f {
  let way = textureLoad(found, vec2i(at), 0).xy;
  let far = length(way);
  let last = vec2i(size) - 1;
  var sum = vec2f(0);
  var count = 0.0;
  if (far == 0.0) { return vec4f(0, 0, 0, 1); }
  for (var y = -3; y < 4; y++) {
    for (var x = -3; x < 4; x++) {
      let there = vec2i(at) + 3 * vec2i(x, y);
      if (any(there < vec2i(0)) || any(there > last)) { continue; }
      let other = textureLoad(found, there, 0).xy;
      let near = smoothstep(0.7, 0.35, length(other - way) / far);
      sum += near * other;
      count += near;
    }
  }
  return vec4f(sum / count * smoothstep(5.0, 10.0, count), 0, 1);
}`;
const spread = `@group(0) @binding(0) var motion: texture_storage_2d<rg32float, write>;
@group(0) @binding(1) var found: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let whole = textureDimensions(motion);
  if (any(id.xy >= whole)) { return; }
  let size = textureDimensions(found);
  let ratio = vec2f(whole) / vec2f(size);
  let place = max(vec2f(0), (vec2f(id.xy) + 0.5) / ratio - 0.5);
  let a = vec2u(place);
  let b = min(a + 1u, size - 1u);
  let part = place - vec2f(a);
  let top = mix(textureLoad(found, a, 0).xy, textureLoad(found, vec2u(b.x, a.y), 0).xy, part.x);
  let bottom = mix(textureLoad(found, vec2u(a.x, b.y), 0).xy, textureLoad(found, b, 0).xy, part.x);
  textureStore(motion, id.xy, vec4f(ratio * mix(top, bottom, part.y), 0, 0));
}`;
const nothing = `@group(0) @binding(0) var motion: texture_storage_2d<rg32float, write>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) { textureStore(motion, id.xy, vec4f(0)); }`;

const { ceil, hypot, max, min } = Math;
const most = 640, least = 12, patience = 0.2, near = 1e-9;

function levelsOf(image: Picture) {
  const levels: Picture[] = [];
  let from = image, { width, height } = image;
  for (let first = true; first || min(width, height) > least; first = false) {
    const size = first && max(width, height) <= most / 2 ? [width, height] : [ceil(width / 2), ceil(height / 2)];
    const given = { size, image: from, far: [width / size[0], height / size[1]] };
    from = first ? later({ width: size[0], height: size[1] }, [image], () => pass(shrink(toneOf(image)), given).image) : pass(shrink("c.r"), given).image;
    [width, height] = size;
    if (max(width, height) <= most) levels.push(from);
  }
  return levels;
}

function motionOf(now: readonly Picture[], before: readonly Picture[] | null, { width, height }: Size) {
  const targets = { motionMap: "rg32f" } as const;
  const found = before?.reduceRight<Picture | null>((coarse, older, i) => pass(steps[`${!coarse} ${!i}`], { newer: now[i], older, coarse }).image, null);
  if (!found) return compute({ width, height, code: nothing, targets });
  const calm = pass(agree, { found }).image;
  return compute({ width, height, code: spread, images: [calm], targets });
}

const cell = 14;

function arrows(motion: Picture, seen: NonNullable<ReturnType<typeof sampled>>, [left, top, w, h]: Vector4) {
  const { width, height, data } = seen;
  const columns = max(1, Math.round(w / cell)), rows = max(1, Math.round(h / cell));
  let path = "";
  for (let row = 0; row < rows; row++) for (let column = 0; column < columns; column++) {
    const sum = [0, 0];
    for (let i = 0; i < 16; i++) {
      const x = Math.floor((column + (i % 4 + 0.5) / 4) * width / columns), y = Math.floor((row + ((i >> 2) + 0.5) / 4) * height / rows), at = 2 * (y * width + x);
      sum[0] -= data[at] / 16, sum[1] -= data[at + 1] / 16;
    }
    const share = hypot(...sum) / motion.width, length = hypot(...sum);
    if (share < 2.5e-4) continue;
    const reach = 0.95 * cell * min(1, 0.25 + (share / 0.02) ** 0.5 * 0.75), [x, y] = sum.map(n => n / length * reach / 2);
    const a = left + (column + 0.5) * w / columns, b = top + (row + 0.5) * h / rows;
    const tip: Vector2 = [a + x, b + y], u = a + 0.3 * x, v = b + 0.3 * y;
    path += gp.trail([[a - x, b - y], tip]) + gp.trail([[u - 0.45 * y, v + 0.45 * x], tip, [u + 0.45 * y, v - 0.45 * x]]);
  }
  return path;
}

interface Frame {
  image: Picture;
  levels: readonly Picture[];
  at: number;
  moving: boolean;
  motionMap: Picture;
}

type Row = {
  /** The moving picture to watch. */
  image: Picture | null;
};

type Result = {
  /** Offset to the previous picture in pixels, with red pointing right and green down. */
  motionMap: Picture | null;
};

export default class FindMotion {
  static meta = {
    name: "Find Motion",
    description: "Find how far every part of a picture moved since the last picture",
    tags: ["motion", "flow", "velocity", "movement", "motion vectors", "detect motion", "camera", "video", "tracking", "optical flow", "direction"],
    accent: "#7fd3ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 5h5m-1.8-1.8L7 5 5.2 6.8M2 13h5m-1.8-1.8L7 13l-1.8 1.8M10.5 5H16m-1.8-1.8L16 5l-1.8 1.8M10.5 13H16m-1.8-1.8L16 13l-1.8 1.8M6 9h6m-1.8-1.8L12 9l-1.8 1.8"/>
    </svg>`,
  };
  private frames: (Frame | undefined)[] = [];

  execute(given: readonly Row[]): Result[] {
    foreseePass(() => [...tonesOf().map(shrink), ...Object.values(steps), agree]);
    foresee(() => [nothing, spread]);
    this.frames.length = given.length;
    const now = performance.now() / 1000;
    return given.map(({ image }, i) => {
      let frame = this.frames[i];
      if (!image) {
        this.frames[i] = undefined;
        return { motionMap: null };
      }
      if (image !== frame?.image) {
        const older = frame && alike(frame.image, image) ? frame.levels : null, levels = levelsOf(image);
        const { motionMap } = motionOf(levels, older, image);
        this.frames[i] = frame = { image, levels, at: now, moving: !!older, motionMap };
      } else if (frame.moving && now - frame.at >= patience - near) {
        frame.motionMap = motionOf(frame.levels, null, image).motionMap;
        frame.moving = false;
      }
      return { motionMap: frame.motionMap };
    });
  }

  display({ image }: Row) {
    const { outputs, index } = all<FindMotion>(), motionMap = outputs[index]?.motionMap;
    const seen = motionMap && sampled(motionMap);
    return plate(canvas(266, 154, p => {
      p.rect(0, 0, 266, 154, "glass");
      const frame = p.show(!motionMap ? null : seen === undefined ? motionMap : image, 5, 5, 256, 144);
      if (!seen || !motionMap) return;
      const path = arrows(motionMap, seen, frame.box);
      if (path) {
        p.path(path, { stroke: "#0b1013c0", width: 3.4 });
        p.path(path, { stroke: "hand", width: 1.5 });
      }
    }).ports({ input: "image", output: "motionMap" }));
  }
}
