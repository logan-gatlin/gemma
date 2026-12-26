import { input, instruments, node, number, output, texture, ui, union, vector, type Numbers, type Picture, type Table, type Vector2 } from "@gemma/core";
import { foreseePass, pass } from "./shading.ts";
import { pull, ring } from "./ring.ts";

export const fold = `var<private> whole: vec2f;
fn fold(at: vec2f) -> vec2f {
  return 1.0 - abs(1.0 - 2.0 * fract(0.5 * abs(at / whole)));
}
`;
const shrink = fold + `input image: texture;
input scale: vec2f;
fn draw(at: vec2f) -> vec4f {
  whole = vec2f(textureDimensions(image));
  let middle = at * scale;
  let first = floor(middle - scale - 0.5) + 1.5;
  var sum = vec4f(0);
  var total = 0.0;
  for (var y = first.y; y < middle.y + scale.y; y += 2.0) {
    for (var x = first.x; x < middle.x + scale.x; x += 2.0) {
      let away = vec2f(x, y) - middle;
      let near = 1.0 - abs(away) / scale;
      let next = max(vec2f(0), 1.0 - abs(away + 1.0) / scale);
      let both = near + next;
      sum += both.x * both.y * textureSampleLevel(image, smoothly, fold(vec2f(x, y) + next / both), 0.0);
      total += both.x * both.y;
    }
  }
  return sum / total;
}`;
const soften = fold + `input image: texture;
input scale: f32;
input spread: f32;
input reach: f32;
input way: vec2f;
fn draw(at: vec2f) -> vec4f {
  whole = vec2f(textureDimensions(image));
  let middle = at / mix(vec2f(1), vec2f(scale), way);
  let place = dot(middle, way);
  let first = floor(place - reach) + 0.5;
  var sum = vec4f(0);
  var total = 0.0;
  for (var i = first; i <= place + reach; i += 2.0) {
    let away = i - place;
    let near = exp(-0.5 * away * away / spread);
    let both = near + exp(-0.5 * (away + 1.0) * (away + 1.0) / spread);
    let to = middle + (away + 1.0 - near / max(both, 1e-20)) * way;
    sum += both * textureSampleLevel(image, smoothly, fold(to), 0.0);
    total += both;
  }
  return sum / total;
}`;

function reduced(size: number, radius: number) {
  const reach = Math.max(0, Math.min(2 * size, radius)), sizes = [size];
  let spread = reach * reach / 4;
  const least = Math.max(1, Math.round(size / 2 ** Math.max(0, Math.floor(Math.log2(spread / 3) / 2)))), scale = size / least;
  for (let last = size, next; last > least; last = next) {
    sizes.push(next = Math.max(least, Math.ceil(last / 8)));
    spread -= (size / next) ** 2 / 6 + (size / last) ** 2 / 12;
  }
  spread = Math.max(1e-6, spread / scale ** 2);
  return { sizes, least, settings: { scale, spread, reach: Math.ceil(3.5 * Math.sqrt(spread)) } };
}

export function blur(image: Picture, radius: Vector2) {
  const { width, height } = image.texture, [x, y] = [width, height].map((size, i) => reduced(size, radius[i]));
  let soft = image;
  const draw = (size: Numbers, code: string, inputs: Table<number | Numbers>) => { soft = pass(code, { ...inputs, image: soft, size }).image; };
  for (let i = 1; i < Math.max(x.sizes.length, y.sizes.length); i++) {
    const [across, down] = [x, y].map(({ sizes, least }) => sizes[i] ?? least), last = soft.texture;
    draw([across, down], shrink, { scale: [last.width / across, last.height / down] });
  }
  draw([width, y.least], soften, { ...x.settings, way: [1, 0] });
  draw([width, height], soften, { ...y.settings, way: [0, 1] });
  return soft;
}

const sides = (radius: number | Vector2): Vector2 => typeof radius === "number" ? [radius, radius] : radius;

export default node({
  name: "Blur",
  description: "Soften a picture",
  tags: ["gaussian blur", "fast box blur", "smooth", "soft", "glow", "low pass", "feather", "drop shadow", "out of focus", "fog", "haze"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6">
    <circle cx="9" cy="9" r="2.4" fill="currentColor" stroke="none"/><circle cx="9" cy="9" r="4.8" stroke-opacity=".6"/><circle cx="9" cy="9" r="7.6" stroke-opacity=".28"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to soften."),
    radius: input(union(number({ min: 0, unit: "px" }), vector(2, { names: ["Across", "Up"], min: 0, unit: "px" })), 20, "How far each pixel spreads, in pixels."),
  },
  outputs: { image: output(texture(), "The softened picture.") },
  execute({ image, radius }) {
    foreseePass(() => [shrink, soften]);
    if (!image || radius === null) return null;
    return { image: blur(image, sides(radius)) };
  },
  actions: { pull },
  display(context) {
    const { ports, outputs } = context, radius = instruments.sample(context, "radius");
    return [
      ui.ports(instruments.picturePanel(outputs.image, ring(ports, radius === null ? null : sides(radius))), { input: "image", output: "image" }),
      typeof radius === "object" && radius ? ui.vector("radius")
        : ui.number("radius", { step: 1 }),
    ];
  },
});
