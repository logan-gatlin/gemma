import { pass } from "./pass.js";

const weights = {
  bt709: [0.2126, 0.0722], smpte170m: [0.299, 0.114], bt470bg: [0.299, 0.114], fcc: [0.3, 0.11],
  smpte240m: [0.212, 0.087], bt2020nc: [0.2627, 0.0593], bt2020c: [0.2627, 0.0593],
};
const corners = {
  smpte170m: [0.63, 0.34, 0.31, 0.595, 0.155, 0.07], smpte240m: [0.63, 0.34, 0.31, 0.595, 0.155, 0.07],
  bt470bg: [0.64, 0.33, 0.29, 0.6, 0.15, 0.06], bt709: [0.64, 0.33, 0.3, 0.6, 0.15, 0.06],
  smpte432: [0.68, 0.32, 0.265, 0.69, 0.15, 0.06], bt2020: [0.708, 0.292, 0.17, 0.797, 0.131, 0.046],
};
const white = [0.3127, 0.329];
const curves = { linear: 1, smpte2084: 2, "arib-std-b67": 3 };

const cross = ([a, b, c], [d, e, f]) => [b * f - c * e, c * d - a * f, a * e - b * d];
const dot = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
const columns = rows => [0, 1, 2].map(i => rows.map(row => row[i]));
const times = (a, b) => a.map(row => columns(b).map(column => dot(row, column)));

function inverse([a, b, c]) {
  const whole = dot(a, cross(b, c));
  return columns([cross(b, c), cross(c, a), cross(a, b)].map(row => row.map(n => n / whole)));
}

function toXYZ(name) {
  const xyz = (x, y) => [x / y, 1, (1 - x - y) / y], [rx, ry, gx, gy, bx, by] = corners[name];
  const primaries = columns([xyz(rx, ry), xyz(gx, gy), xyz(bx, by)]), shares = inverse(primaries).map(row => dot(row, xyz(...white)));
  return primaries.map(row => row.map((n, i) => n * shares[i]));
}

const gamuts = new Map();
function gamut(name) {
  if (!gamuts.has(name)) gamuts.set(name, times(inverse(toXYZ("bt709")), toXYZ(name)));
  return gamuts.get(name);
}

const code = `fn byteAt(i: u32) -> u32 {
  return u32(textureLoad(image0, vec2u(i % 8192u, i / 8192u), 0).r * 255.0 + 0.5);
}
fn stored(k: u32, x: i32, y: i32) -> f32 {
  let place = vec4u(settings.places[k]);
  let kind = vec4u(settings.kinds[k]);
  let i = place.x * 8192u + place.y + u32(y) * place.z + u32(x) * place.w;
  var bits = byteAt(i);
  if (kind.x + kind.y > 8u) { bits |= byteAt(i + 1u) << 8u; }
  return f32((bits >> kind.x) & ((1u << kind.y) - 1u));
}
fn part(k: u32, spot: vec2f) -> f32 {
  let step = exp2(settings.kinds[k].zw);
  let most = vec2i(ceil(settings.film / step)) - 1;
  let at = (spot - 0.5 - settings.siting * (step - 1.0)) / step;
  let near = vec2i(floor(at + 0.001));
  let rest = max(at - vec2f(near), vec2f(0.0));
  let a = clamp(near, vec2i(0), most);
  let first = stored(k, a.x, a.y);
  if (all(rest < vec2f(0.01))) { return first; }
  let b = clamp(near + 1, vec2i(0), most);
  return mix(mix(first, stored(k, b.x, a.y), rest.x), mix(stored(k, a.x, b.y), stored(k, b.x, b.y), rest.x), rest.y);
}
fn whole(k: u32, spot: vec2f) -> f32 {
  return part(k, spot) / (exp2(settings.kinds[k].y) - 1.0);
}
fn perceived(c: vec3f) -> vec3f {
  let p = pow(max(c, vec3f(0.0)), vec3f(1.0 / 78.84375));
  return pow(max(p - 0.8359375, vec3f(0.0)) / (18.8515625 - 18.6875 * p), vec3f(1.0 / 0.1593017578125)) * 10000.0 / 203.0;
}
fn broadcast(c: vec3f) -> vec3f {
  let scene = select((exp((c - 0.55991073) / 0.17883277) + 0.28466892) / 12.0, c * c / 3.0, c <= vec3f(0.5));
  return scene * pow(max(dot(scene, vec3f(0.2627, 0.678, 0.0593)), 1e-6), 0.2) * 1000.0 / 203.0;
}
fn draw(at: vec2f) -> vec4f {
  let uv = at / settings.size;
  let turned = array(uv, vec2f(uv.y, 1.0 - uv.x), 1.0 - uv, vec2f(1.0 - uv.y, uv.x));
  let spot = turned[u32(settings.turn)] * settings.film;
  let count = u32(settings.colors);
  var c = vec3f(whole(0u, spot));
  if (settings.mixed > 0.0) {
    let unit = exp2(settings.kinds[0].y - 8.0);
    let most = exp2(settings.kinds[0].y) - 1.0;
    let scale = select(vec4f(16.0, 219.0, 128.0, 224.0) * unit, vec4f(0.0, most, 128.0 * unit, most), settings.full > 0.0);
    let light = (part(0u, spot) - scale.x) / scale.y;
    let tint = select(vec2f(0.0), (vec2f(part(1u, spot), part(2u, spot)) - scale.z) / scale.w, count == 3u);
    let red = light + 2.0 * (1.0 - settings.weights.x) * tint.y;
    let blue = light + 2.0 * (1.0 - settings.weights.y) * tint.x;
    c = vec3f(red, (light - settings.weights.x * red - settings.weights.y * blue) / (1.0 - settings.weights.x - settings.weights.y), blue);
  } else if (count == 3u) {
    c = vec3f(c.r, whole(1u, spot), whole(2u, spot));
  }
  var shine = linearRGB(c);
  switch u32(settings.curve) {
    case 1u: { shine = c; }
    case 2u: { shine = perceived(c); }
    case 3u: { shine = broadcast(c); }
    default: {}
  }
  shine = max(vec3f(dot(shine, settings.gamut[0].xyz), dot(shine, settings.gamut[1].xyz), dot(shine, settings.gamut[2].xyz)), vec3f(0.0));
  let alpha = select(1.0, whole(count, spot), settings.alpha > 0.0);
  return vec4f(shine * alpha, alpha);
}`;

const developed = new WeakMap();

function settingsOf(film) {
  const { width, height, aspect, turn, parts, alpha, full, matrix, primaries, curve, siting } = film, none = [0, 0, 0, 0];
  const size = [Math.max(1, Math.round(width * aspect)), height], mixed = matrix !== "gbr";
  const four = row => [0, 1, 2, 3].map(i => parts[i] ? row(parts[i]) : none);
  return {
    size: turn % 2 ? size.reverse() : size, film: [width, height], siting, turn, colors: parts.length - alpha,
    alpha: Number(alpha), full: Number(full), mixed: Number(mixed), curve: curves[curve] ?? 0,
    weights: weights[matrix] ?? weights[height < 720 ? "smpte170m" : "bt709"],
    places: four(({ start, row, step }) => [Math.floor(start / 8192), start % 8192, row, step]),
    kinds: four(({ shift, depth, across, down }) => [shift, depth, across, down]),
    gamut: gamut(corners[primaries] ? primaries : "bt709").map(row => [...row, 0]),
  };
}

export function develop(film, picture) {
  if (!developed.has(picture)) {
    const settings = settingsOf(film), [width, height] = settings.size;
    developed.set(picture, pass({ width, height, images: [picture], code, settings }));
  }
  return developed.get(picture);
}
