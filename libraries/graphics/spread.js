import { pass } from "./pass.js";

const { abs, atan2, ceil, floor, hypot, max, min, PI, sqrt } = Math;
const load = "textureLoad(image0, clamp(vec2i(at) + vec2i(way), vec2i(0), vec2i(textureDimensions(image0)) - 1), 0)";
const rim = best => `fn draw(at: vec2f) -> vec4f {
  let long = i32(ceil(settings.radius));
  var most = vec4f(0);
  var best = textureLoad(image0, vec2i(at), 0);
  for (var turn = 0; turn < 2; turn++) {
    for (var y = -long; y <= long; y++) {
      for (var x = -long; x <= long; x++) {
        let way = vec2f(f32(x), f32(y));
        let past = max(0.0, length(way) - settings.radius);
        if (past >= 1.0) { continue; }
        let c = ${load};
        if (turn == 0) { most = max(most, c); } else { best = ${best}; }
      }
    }
  }
  return best;
}`;
const wide = (best, count) => `fn draw(at: vec2f) -> vec4f {
  var best = textureLoad(image0, vec2i(at), 0);
  for (var i = 0; i < ${count}; i++) {
    for (var side = 0; side < 2; side++) {
      let way = select(settings.ways[i].xy, settings.ways[i].zw, side == 1);
      best = ${best}(best, ${load});
    }
  }
  return best;
}`;

const reach = `fn draw(at: vec2f) -> vec4f {
  let last = vec2i(textureDimensions(image0)) - 1;
  let here = vec2i(at) - vec2i(i32(settings.pad), 0);
  return BEST(textureLoad(image0, clamp(here, vec2i(0), last), 0), textureLoad(image0, clamp(here + vec2i(i32(settings.step), 0), vec2i(0), last), 0));
}`;
const rows = (best, count) => `fn draw(at: vec2f) -> vec4f {
  let here = vec2i(at);
  let bottom = i32(textureDimensions(image0).y) - 1;
  let pad = i32(settings.pad);
  var best = textureLoad(image0, here, 0);
${Array.from({ length: count }, (_, i) => `  for (var down = i32(settings.rows[${i}].x); down < i32(settings.rows[${i}].y); down++) {
    let wide = i32(sqrt(settings.square - f32(down * down)));
    for (var side = -1; side < 2; side += 2) {
      let y = clamp(here.y + side * down, 0, bottom);
      best = ${best}(best, ${best}(textureLoad(image${i + 1}, vec2i(here.x + pad - wide, y), 0), textureLoad(image${i + 1}, vec2i(here.x + pad + wide + 1 - ${2 << i}, y), 0)));
    }
  }`).join("\n")}
  return best;
}`;

function disc(image, radius, best) {
  const { width, height } = image.texture, square = radius * radius + 2 * plump * radius, pad = min(radius + 1, 8192 - width), images = [image], ranges = [];
  const wide = down => floor(sqrt(square - down * down)), last = floor(Math.log2(2 * wide(0) + 1));
  for (let i = 1; i <= last; i++) {
    images.push(pass({ width: width + pad, height, images: [images.at(-1)], code: reach.replace("BEST", best), settings: { pad: i > 1 ? 0 : pad, step: 2 ** (i - 1) } }));
    const fits = Array.from({ length: radius + 1 }, (_, down) => down).filter(down => floor(Math.log2(2 * wide(down) + 1)) === i);
    ranges.push(fits.length ? [fits[0], fits.at(-1) + 1] : [0, 0]);
  }
  return pass({ width, height, images, code: rows(best, last), settings: { rows: ranges, square, pad } });
}

const share = 0.5, growth = 1.35, largest = 64, plump = 0.2, rings = [];
function around(radius, off, dip) {
  const spots = [], step = sqrt(8 * dip * (1 - share) / share ** 2 / radius), ways = [];
  for (let x = -ceil(radius); x <= radius; x++) for (const y of [0, 1].map(n => n + floor(sqrt(max(0, radius * radius - x * x)))))
    if (abs(hypot(x, y) - radius) <= off) for (const [a, b] of [[x, y], [x, -y], [y, x], [-y, x]]) spots.push({ way: [a, b], angle: atan2(b, a) });
  spots.sort((a, b) => a.angle - b.angle);
  for (let i = 0, last = spots[0]?.angle - step / 2; last < PI - step;) {
    let next;
    for (; spots[i]?.angle <= last + step; i++) next = spots[i];
    if (!next || next.angle <= last) return null;
    ways.push(next.way);
    last = next.angle;
  }
  return ways.length && { radius, ways };
}
function ringOf(i) {
  if (rings[i]) return rings[i];
  const middle = 24 * growth ** i, tries = 40;
  for (const slack of [0.05, 0.08, 0.12, 0.17, 0.25, 0.4, 1]) for (let k = 0; k <= tries; k++) {
    const ring = around(sqrt(ceil((middle * (0.9 + 0.2 * k / tries)) ** 2)), 0.4 * slack, 0.6 * slack);
    if (ring) return rings[i] = { ...ring, slack };
  }
}

export function spread(image, amount) {
  const { width, height } = image.texture, wider = amount > 0, best = wider ? "max" : "min", steps = [];
  let radius = min(abs(amount), 2 * max(width, height)), result = image;
  for (let i = ceil(max(0, Math.log(radius / 48) / Math.log(growth))); i >= 0; i--) while (radius > largest && ringOf(i).radius <= share * radius) {
    steps.push(ringOf(i).ways);
    radius -= ringOf(i).radius - 0.3 * ringOf(i).slack;
  }
  const draw = (code, settings) => { result = pass({ width, height, images: [result], code, settings }); };
  const whole = radius < 7 ? 0 : floor(radius - 1);
  draw(rim(wider ? "max(best, c - past * most)" : "min(best, c + past * most)"), { radius: radius - whole });
  if (whole) result = disc(result, whole, best);
  for (const ways of steps) {
    const count = ceil(ways.length / 16) * 8;
    draw(wide(best, count), { ways: Array.from({ length: count }, (_, i) => [0, 1].flatMap(side => ways[2 * i + side] ?? ways[0])) });
  }
  return result;
}
