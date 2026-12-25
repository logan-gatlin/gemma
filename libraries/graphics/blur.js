import { input, instruments, number, output, texture, ui, union, vector } from "@gemma/core";
import { pass } from "./pass.js";
import { pull, ring } from "./ring.js";

export const fold = `var<private> whole: vec2f;
fn fold(at: vec2f) -> vec2f {
  return 1.0 - abs(1.0 - 2.0 * fract(0.5 * abs(at / whole)));
}
`;
const shrink = fold + `fn draw(at: vec2f) -> vec4f {
  whole = vec2f(textureDimensions(image0));
  let middle = at * settings.scale;
  let first = floor(middle - settings.scale - 0.5) + 1.5;
  var sum = vec4f(0);
  var total = 0.0;
  for (var y = first.y; y < middle.y + settings.scale.y; y += 2.0) {
    for (var x = first.x; x < middle.x + settings.scale.x; x += 2.0) {
      let away = vec2f(x, y) - middle;
      let near = 1.0 - abs(away) / settings.scale;
      let next = max(vec2f(0), 1.0 - abs(away + 1.0) / settings.scale);
      let both = near + next;
      sum += both.x * both.y * textureSampleLevel(image0, smoothly, fold(vec2f(x, y) + next / both), 0.0);
      total += both.x * both.y;
    }
  }
  return sum / total;
}`;
const soften = fold + `fn draw(at: vec2f) -> vec4f {
  whole = vec2f(textureDimensions(image0));
  let middle = at / mix(vec2f(1), vec2f(settings.scale), settings.way);
  let place = dot(middle, settings.way);
  let first = floor(place - settings.reach) + 0.5;
  var sum = vec4f(0);
  var total = 0.0;
  for (var i = first; i <= place + settings.reach; i += 2.0) {
    let away = i - place;
    let near = exp(-0.5 * away * away / settings.spread);
    let both = near + exp(-0.5 * (away + 1.0) * (away + 1.0) / settings.spread);
    let to = middle + (away + 1.0 - near / max(both, 1e-20)) * settings.way;
    sum += both * textureSampleLevel(image0, smoothly, fold(to), 0.0);
    total += both;
  }
  return sum / total;
}`;

function reduced(size, radius) {
  const reach = Math.max(0, Math.min(2 * size, radius)), sizes = [size];
  let spread = reach * reach / 4;
  const least = Math.max(1, Math.round(size / 2 ** Math.max(0, Math.floor(Math.log2(spread / 3) / 2)))), scale = size / least;
  for (let last = size; last > least; last = sizes.at(-1)) {
    sizes.push(Math.max(least, Math.ceil(last / 8)));
    spread -= (size / sizes.at(-1)) ** 2 / 6 + (size / last) ** 2 / 12;
  }
  spread = Math.max(1e-6, spread / scale ** 2);
  return { sizes, settings: { scale, spread, reach: Math.ceil(3.5 * Math.sqrt(spread)) } };
}

export function blur(image, radius) {
  const { width, height } = image.texture, [x, y] = [width, height].map((size, i) => reduced(size, radius[i]));
  let soft = image;
  const draw = (width, height, code, settings) => { soft = pass({ width, height, images: [soft], code, settings }); };
  for (let i = 1; i < Math.max(x.sizes.length, y.sizes.length); i++) {
    const [across, down] = [x, y].map(({ sizes }) => sizes[i] ?? sizes.at(-1)), last = soft.texture;
    draw(across, down, shrink, { scale: [last.width / across, last.height / down] });
  }
  draw(width, y.sizes.at(-1), soften, { ...x.settings, way: [1, 0] });
  draw(width, height, soften, { ...y.settings, way: [0, 1] });
  return soft;
}

const sides = radius => typeof radius === "number" ? [radius, radius] : radius;

export default {
  name: "Blur",
  description: "Soften a picture",
  tags: ["gaussian blur", "fast box blur", "smooth", "soft", "glow", "low pass", "feather"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6">
    <circle cx="9" cy="9" r="2.4" fill="currentColor" stroke="none"/><circle cx="9" cy="9" r="4.8" stroke-opacity=".6"/><circle cx="9" cy="9" r="7.6" stroke-opacity=".28"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to soften."),
    radius: input(union(number(), vector(2)), 20, "How far each pixel spreads, in pixels."),
  },
  validate: { radius: number() },
  outputs: { image: output(texture(), "The softened picture.") },
  pixels: ["image"],
  execute({ inputs: { image, radius } }) {
    if (!image || radius === null) return null;
    return { image: blur(image, sides(radius)) };
  },
  actions: { pull },
  display(context) {
    const { ports, output } = context, radius = instruments.sample(context, "radius");
    return [
      ui.ports(instruments.picturePanel(output("image"), ring(ports, radius === null ? null : sides(radius))), { input: "image", output: "image" }),
      radius?.length ? ui.vector("radius", ["Across", "Up"], { unit: "px" })
        : ui.number("radius", { unit: "px", min: 0, step: 1 }),
    ];
  },
};
