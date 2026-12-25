import { fold } from "./blur.js";
import { pass } from "./pass.js";

const taps = 24, tiles = 64;
const field = `const far = 16384.0;
fn motion(at: vec2f) -> vec2f {
  return clamp(settings.amount * textureSampleLevel(image1, smoothly, at / settings.size, 0.0).rg, vec2f(-far), vec2f(far));
}
`;
const largest = `const far = 16384.0;
fn draw(at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image0));
  let start = vec2i(floor(floor(at) / settings.tiles * size));
  let end = max(start + 1, vec2i(ceil((floor(at) + 1.0) / settings.tiles * size)));
  var most = vec2f(0);
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let v = clamp(settings.amount * textureLoad(image0, vec2i(x, y), 0).rg, vec2f(-far), vec2f(far));
      if (dot(v, v) > dot(most, most)) { most = v; }
    }
  }
  return vec4f(most, 0, 1);
}`;
const spread = `fn draw(at: vec2f) -> vec4f {
  let cell = settings.size / settings.tiles;
  let wide = length(cell);
  var most = vec2f(0);
  for (var y = 0; y < i32(settings.tiles.y); y++) {
    for (var x = 0; x < i32(settings.tiles.x); x++) {
      let v = textureLoad(image0, vec2i(x, y), 0).rg;
      let long = length(v);
      if (long <= length(most)) { continue; }
      let away = (vec2f(vec2i(x, y)) + 0.5 - at) * cell;
      let way = v / long;
      if (abs(dot(away, way)) > 0.5 * long + 1.2 * wide || abs(away.x * way.y - away.y * way.x) > 1.2 * wide) { continue; }
      most = v;
    }
  }
  let long = length(most);
  return vec4f(vec2f(most.x * most.x - most.y * most.y, 2.0 * most.x * most.y) / max(long, 1e-6), 0, 1);
}`;
const fine = fold + field + `fn draw(at: vec2f) -> vec4f {
  whole = settings.size;
  let own = motion(at);
  let long = length(own);
  let count = min(${taps}.0, ceil(long / ${taps}.0));
  if (count < 2.0) { return textureLoad(image0, vec2i(at), 0); }
  var sum = vec4f(0);
  var total = 0.0;
  for (var i = 0.5; i < count; i += 1.0) {
    let to = fold(at + own / ${taps}.0 * (i / count - 0.5));
    let weight = 1e-3 + saturate(1.5 - 4.0 * distance(motion(to * whole), own) / long);
    sum += weight * textureSampleLevel(image0, smoothly, to, 0.0);
    total += weight;
  }
  return sum / total;
}`;
const gather = fold + field + `fn doubled(v: vec2f) -> vec2f { return vec2f(v.x * v.x - v.y * v.y, 2.0 * v.x * v.y) / max(length(v), 1e-6); }
fn halved(v: vec2f) -> vec2f {
  let long = length(v);
  if (long < 1e-4) { return vec2f(0); }
  let x = sqrt(max(0.0, 0.5 * long * (long + v.x)));
  return select(vec2f(x, 0.5 * long * v.y / max(x, 1e-6)), vec2f(0, long), x < 1e-3 * long);
}
fn draw(at: vec2f) -> vec4f {
  whole = settings.size;
  let here = textureSampleLevel(image0, smoothly, at / whole, 0.0);
  let widest = textureSampleLevel(image2, smoothly, at / whole, 0.0).rg;
  if (length(widest) < 0.5) { return here; }
  let own = motion(at);
  let slow = length(own);
  let line = halved(mix(widest, doubled(own), smoothstep(0.5, 0.8, slow / length(widest))));
  let long = length(line);
  if (long < 0.5) { return here; }
  let step = long / ${taps}.0;
  var front = vec4f(0);
  var cover = 0.0;
  var back = vec4f(0);
  var behind = 0.0;
  for (var i = 0.5; i < ${taps}.0; i += 1.0) {
    let place = (i / ${taps}.0 - 0.5) * line;
    let to = fold(at + place);
    let c = textureSampleLevel(image0, smoothly, to, 0.0);
    let v = motion(to * whole);
    let speed = length(v);
    let away = length(place);
    let fast = smoothstep(0.25, 0.5, speed / long);
    let aside = abs(place.x * v.y - place.y * v.x) / max(speed, 1e-6);
    let part = fast * saturate((0.5 * speed - away) / step + 0.5) * saturate(2.0 - aside / (1.0 + 0.03 * long)) * step / max(speed, step);
    front += part * c;
    cover += part;
    let rest = (1.0 - fast) * (1.05 - 2.0 * away / long);
    back += rest * c;
    behind += rest;
  }
  var mine = here;
  if (slow > 1.0 && cover < 0.99) {
    var total = 1e-3;
    mine *= total;
    for (var i = 0.5; i < ${taps}.0; i += 1.0) {
      let to = fold(at + (i / ${taps}.0 - 0.5) * own);
      let weight = 1.0 - smoothstep(0.5, 1.0, distance(motion(to * whole), own) / slow);
      mine += weight * textureSampleLevel(image0, smoothly, to, 0.0);
      total += weight;
    }
    mine /= total;
  }
  let own_fast = smoothstep(0.25, 0.5, slow / long);
  let under = mix(mine, back / max(behind, 1e-6), own_fast * saturate(behind));
  return front / max(1.0, cover) + (1.0 - min(1.0, cover)) * under;
}`;

export function stream(image, map, amount) {
  const { width, height } = image.texture, size = [width, height], most = Math.max(width, height);
  const cells = size.map(n => Math.max(1, Math.round(tiles * n / most))), [across, down] = cells, settings = { size, amount, tiles: cells };
  const wide = pass({ width: across, height: down, images: [map], code: largest, settings });
  const widest = pass({ width: across, height: down, images: [wide], code: spread, settings });
  const soft = pass({ width, height, images: [image, map], code: fine, settings });
  return pass({ width, height, images: [soft, map, widest], code: gather, settings });
}
