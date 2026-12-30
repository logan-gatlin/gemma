import { type Picture, all } from "@gemma/core";
import { plate, screen } from "@gemma/ui";
import { alike, budget, pictureOf } from "./pass.ts";
import { foreseePass, pass } from "./shading.ts";

const detail = `input image: texture;
fn light(p: vec2i) -> vec4f {
  let c = textureLoad(image, clamp(p, vec2i(0), vec2i(textureDimensions(image)) - 1), 0);
  return vec4f(log(max(c.rgb / max(c.a, 1e-6), vec3f(0.003))), c.a);
}
fn draw(at: vec2f) -> vec4f {
  let p = vec2i(at) * 2;
  var sum = 0.0;
  var noise = 0.0;
  for (var y = 0; y < 2; y++) {
    for (var x = 0; x < 2; x++) {
      let q = p + vec2i(x, y);
      let c = light(q);
      let l = light(q - vec2i(1, 0));
      let r = light(q + vec2i(1, 0));
      let t = light(q - vec2i(0, 1));
      let b = light(q + vec2i(0, 1));
      let d = light(q + vec2i(1, 1));
      let u = l.rgb + r.rgb - 2 * c.rgb;
      let v = t.rgb + b.rgb - 2 * c.rgb;
      let w = c.rgb + d.rgb - r.rgb - b.rgb;
      let cover = min(min(c.a, d.a), min(min(l.a, r.a), min(t.a, b.a)));
      sum += cover * (dot(u, u) + dot(v, v));
      noise += cover * dot(w, w);
    }
  }
  return vec4f(sum * (256.0 / 144), noise * (256.0 / 48), 0, 1);
}`;

const pool = `input energy: texture;
fn draw(at: vec2f) -> vec4f {
  let p = vec2i(at) * 4;
  let limit = vec2i(textureDimensions(energy)) - 1;
  var avg = vec2f(0);
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      avg += textureLoad(energy, min(p + vec2i(x,y), limit), 0).rg;
    }
  }
  return vec4f(avg / 16, 0, 1);
}`;

const judge = `input detail: texture;
input regions: texture;
input field: texture;
fn draw(at: vec2f) -> vec4f {
  let small = textureLoad(detail, vec2i(at), 0).rg;
  let medium = textureSampleLevel(regions, smoothly, at / (4 * vec2f(textureDimensions(regions))), 0).rg;
  let large = textureSampleLevel(field, smoothly, at / (16 * vec2f(textureDimensions(field))), 0).rg;
  let floorNoise = min(large.g, medium.g);
  let signal = max(0.0, small.r - min(1.9 * small.g, 2.4 * floorNoise));
  let structure = max(0.0, medium.r - min(1.6 * medium.g, 2.0 * large.g));
  let quiet = 0.0005 / (1 + 5 * floorNoise);
  return vec4f(signal + quiet, structure + quiet, 0, 1);
}`;

const spread = `input energy: texture;
input direction: vec2f;
fn draw(at: vec2f) -> vec4f {
  var peak = vec2f(0);
  for (var i = -16; i <= 16; i++) {
    let q = clamp(at + f32(i) * direction, vec2f(0), size - 1);
    let value = textureLoad(energy, vec2i(q), 0).rg;
    let weight = exp(-vec2f(0.45, 0.032) * f32(i * i));
    peak = max(peak, vec2f(value.r, max(value.g, 0.04 * value.r)) * weight);
  }
  return vec4f(peak, 0, 1);
}`;

const merge = (first: boolean) => `input image: texture;
input sharp: texture;
${first ? "" : "input previous: texture;\ninput strength: map;\ninput low: texture;"}
output total: vec2f;
output smoothBand: texture;
fn draw(at: vec2f) -> vec4f {
  let p = vec2i(at);
  let c = textureLoad(image, p, 0);
  let local = textureSampleLevel(sharp, smoothly, at / (8 * vec2f(textureDimensions(sharp))), 0).rg;
  let power = vec2f(max(local.r, local.g * 0.025), max(local.r, local.g * 0.18)) * c.a;
  let weight = power * power * power;
  let a = textureSampleLevel(image, smoothly, (at + vec2f(-0.5,-0.5)) / size, 0);
  let b = textureSampleLevel(image, smoothly, (at + vec2f(0.5,-0.5)) / size, 0);
  let d = textureSampleLevel(image, smoothly, (at + vec2f(-0.5,0.5)) / size, 0);
  let e = textureSampleLevel(image, smoothly, (at + vec2f(0.5,0.5)) / size, 0);
  let sum = a + b + d + e;
  let base = sum.rgb / max(sum.a, 1e-6);
  ${first ? `total = weight;
  smoothBand = vec4f(base, c.a);
  return c;` : `total = textureLoad(strength, p, 0).rg + weight;
  let blend = weight / max(total, vec2f(1e-30));
  let old = textureLoad(previous, p, 0);
  let prior = textureLoad(low, p, 0).rgb;
  let alpha = max(c.a, old.a);
  smoothBand = vec4f(mix(prior, base, blend.y), alpha);
  let high = mix(old.rgb / max(old.a, 1e-6) - prior, c.rgb / max(c.a, 1e-6) - base, blend.x);
  return vec4f((smoothBand.rgb + high) * alpha, alpha);`}
}`;

type Row = {
  /** Aligned pictures with the same exposure and size. */
  images: readonly (Picture | null)[] | null;
};

type Result = {
  /** One picture in focus from front to back. */
  image: Picture | null;
};

export default class FocusStack {
  static meta = {
    name: "Focus Stack", accent: "#8ed6cd",
    description: "Keep the sharp parts of a series of photographs taken at different focus distances",
    tags: ["depth of field", "focus stacking", "macro", "sharpness", "photography", "blend"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-width="1.5">
      <path d="M1.5 6 9 2l7.5 4L9 10zM1.5 9.4l7.5 4 7.5-4M1.5 12.8l7.5 4 7.5-4"/><circle cx="9" cy="6" r="1" fill="currentColor"/>
    </svg>`,
  };

  execute(rows: readonly Row[]): Result[] {
    foreseePass(() => [detail, pool, judge, spread, merge(true), merge(false)]);
    return rows.map(({ images }) => {
      const frames = images?.filter(image => image !== null);
      if (!frames?.length) return { image: null };
      const first = frames[0];
      if (frames.length === 1) return { image: first };
      if (frames.some(frame => !alike(first, frame))) throw "Give Focus Stack pictures of the same size";
      const reduced = (n: number) => [Math.ceil(first.width / n), Math.ceil(first.height / n)];
      const size = reduced(8);
      const stream = first.width * first.height * frames.length * 36 > budget.card / 2;
      let result: Picture = first, strength: Picture = first, low: Picture = first;
      for (const [i, image] of frames.entries()) {
        const raw = pass(detail, { image, size: reduced(2) }).image;
        const small = pass(pool, { energy: raw, size }).image;
        const regions = pass(pool, { energy: small, size: reduced(32) }).image;
        const field = pass(pool, { energy: regions, size: reduced(128) }).image;
        const energy = pass(judge, { detail: small, regions, field }).image;
        const across = pass(spread, { energy, direction: [1, 0] }).image;
        const sharp = pass(spread, { energy: across, direction: [0, 1] }).image;
        const next = pass(merge(!i), { image, sharp, previous: result, strength, low });
        result = next.image;
        strength = next.total;
        low = next.smoothBand;
        if (stream) {
          const sheet = pictureOf(result);
          sheet.recipe!.retain = i + 1 < frames.length;
          sheet.keep();
        }
      }
      return { image: result };
    });
  }

  display() {
    const { outputs, index } = all<FocusStack>(), image = outputs[index]?.image;
    return plate(screen(image, { width: 320, height: 192 }).ports({ input: "images", output: "image" }));
  }
}
