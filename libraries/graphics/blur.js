import { input, instruments, number, texture, ui, union, vector } from "@gemma/core";
import { grip, pin } from "./board.js";
import { pass } from "./pass.js";

const lit = `fn draw(at: vec2f) -> vec4f {
  let light = lightOf(textureLoad(image0, vec2i(at), 0));
  return vec4f(light.rgb * light.a, light.a);
}`;
const fold = `fn fold(at: vec2f) -> vec2f {
  return 1.0 - abs(1.0 - 2.0 * fract(0.5 * abs(at / vec2f(textureDimensions(image0)))));
}
`;
const shrink = fold + `fn draw(at: vec2f) -> vec4f {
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
const soften = fold + `fn soften(at: vec2f) -> vec4f {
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
}
`;
const across = soften + "fn draw(at: vec2f) -> vec4f { return soften(at); }";
const down = soften + `fn draw(at: vec2f) -> vec4f {
  let light = soften(at);
  return pictureOf(vec4f(light.rgb / max(light.a, 1e-5), light.a));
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
  let soft = pass({ width, height, images: [image], code: lit, deep: true });
  const draw = (width, height, code, settings) => { soft = pass({ width, height, images: [soft], code, settings }); };
  for (let i = 1; i < Math.max(x.sizes.length, y.sizes.length); i++) {
    const [across, down] = [x, y].map(({ sizes }) => sizes[i] ?? sizes.at(-1)), last = soft.texture;
    draw(across, down, shrink, { scale: [last.width / across, last.height / down] });
  }
  draw(width, y.sizes.at(-1), across, { ...x.settings, way: [1, 0] });
  draw(width, height, down, { ...y.settings, way: [0, 1] });
  return soft;
}

const width = 266, height = 154, arm = width / 2 - 14;
const sides = radius => typeof radius === "number" ? [radius, radius] : radius;
const largest = image => Math.max(...image ? [image.texture.width, image.texture.height] : [1920]) / 2;

export default {
  name: "Blur",
  description: "Soften a picture",
  tags: ["gaussian blur", "fast box blur", "smooth", "defocus", "soft", "glow", "directional blur", "low pass"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6">
    <circle cx="9" cy="9" r="2.4" fill="currentColor" stroke="none"/><circle cx="9" cy="9" r="4.8" stroke-opacity=".6"/><circle cx="9" cy="9" r="7.6" stroke-opacity=".28"/>
  </svg>`,
  inputs: { image: texture(), radius: input(union(number(), vector(2)), 20) },
  validate: { radius: number() },
  outputs: { image: texture() },
  pixels: ["image"],
  execute({ inputs: { image, radius } }) {
    if (!image || radius === null) return null;
    return { image: blur(image, sides(radius)) };
  },
  actions: {
    pull({ start, inputs, dx, shift }) {
      if (!dx) return {};
      const most = largest(inputs.image), at = Math.sqrt(Math.max(0, start.radius) / most) + dx * 26 / arm * (shift ? 0.1 : 1);
      const radius = most * Math.max(0, Math.min(1, at)) ** 2;
      return { radius: Number(radius.toFixed(radius < 10 ? 1 : 0)) };
    },
  },
  display(context) {
    const { ports, output } = context, radius = instruments.sample(context, "radius");
    const most = largest(ports.image.value), locked = ports.radius.connected;
    const [across, up] = (radius === null ? [] : sides(radius)).map(n => arm * Math.sqrt(Math.max(0, Math.min(1, n / most))));
    const [x, y] = [width / 2, height / 2];
    const ring = radius === null || !ports.image.value ? {} : {
      paint(p) {
        const oval = `M${x - across} ${y}a${across} ${up} 0 0 1 ${2 * across} 0a${across} ${up} 0 0 1 ${-2 * across} 0Z`;
        const spokes = `M${x + across} ${y}H${x}` + (radius.length ? `V${y - up}` : "");
        p.path(oval + spokes, "#0b1013a0", 4);
        p.path(oval + spokes, instruments.ivory, 1.8);
        p.draw.circle(x, y, 3.4, { fill: "#0b1013a0" });
        p.draw.circle(x, y, 2.4, { fill: instruments.ivory });
        pin(p, [x + across, y], { locked });
      },
      grips: locked ? [] : [grip([x + across, y], "pull", 13)],
    };
    return [
      ui.ports(instruments.picturePanel(output("image"), instruments.lacking(ports) ?? "—", ring), { input: "image", output: "image" }),
      radius?.length ? ui.ports(ui.labelValue("", radius.map(n => instruments.formatNumber("default", n, { compact: true }).text).join(" × ") + " px"), { input: "radius" })
        : instruments.number(context, "radius", { min: 0, step: 1, unit: "px" }),
    ];
  },
};
