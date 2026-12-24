import { createTexture, light, transforms } from "@gemma/core";
import { scaleAt } from "./view.js";
import { previews } from "./preview.js";
import { compute } from "@gemma/graphics/pass.js";
import { materials } from "./artwork.js";
import { gpuFrame } from "./wgsl.js";
import { standard } from "./shapes.js";

function pattern(order) {
  const places = order.length, all = (1 << places) - 1, center = 1 << (places >> 1);
  const across = order.map(n => (n + 0.5) / places), down = order.map((_, n) => (n + 0.5) / places);
  const countOf = Uint8Array.from({ length: all + 1 }, (_, mask) => mask.toString(2).replaceAll("0", "").length);
  const middle = offsets => Float64Array.from(countOf, (count, mask) =>
    offsets.reduce((sum, n, i) => mask >> i & 1 ? sum + n / count : sum, 0));
  return { places, all, center, across, down, countOf, middleX: middle(across), middleY: middle(down),
    reach: 0.5 - 0.5 / places, offsets: across.map((x, i) => [x, down[i]]) };
}
const patterns = { Off: pattern([0]), "5×": pattern([1, 4, 2, 0, 3]), "9×": pattern([3, 6, 0, 7, 4, 1, 8, 2, 5]) };
let places, all, center, across, down, countOf, middleX, middleY, reach, gpu, lights;
const touching = 1e-9;
const edgeOn = 1e-9;
const farthest = (2 - 2 ** -23) * 2 ** 127;

let width = 0, height = 0;
let shown = new Int32Array(0), lists = 0, parts = new Int32Array(64 * 9);
export const mostTriangles = 2 ** (31 - 9) - 1;
let count = 0, planes = new Float64Array(0), bends = new Float64Array(0);
let smooth = new Uint8Array(0), inked = new Int32Array(0), owners = new Int32Array(0);
let turns = new Int32Array(0);

let near = 0, far = 0, perspective = false;

function grown(old, length) {
  const next = new old.constructor(Math.max(length, 2 * old.length));
  next.set(old);
  return next;
}

function reserve(more) {
  if (count + more <= inked.length) return;
  inked = grown(inked, count + more);
  smooth = grown(smooth, inked.length);
  owners = grown(owners, inked.length);
  planes = grown(planes, 3 * inked.length);
  bends = grown(bends, 9 * inked.length);
}

let red, green, blue;
function colorAt(t, x, y) {
  const o = 9 * t, nx = bends[o] * x + bends[o + 1] * y + bends[o + 2];
  const ny = bends[o + 3] * x + bends[o + 4] * y + bends[o + 5], nz = bends[o + 6] * x + bends[o + 7] * y + bends[o + 8];
  const length = Math.sqrt(nx * nx + ny * ny + nz * nz) || 1;
  red = green = blue = 0;
  for (const { mode, toward, color, intensity } of lights) {
    const level = mode === "Ambient" ? intensity :
      intensity * Math.max(0, nx * toward[0] + ny * toward[1] + nz * toward[2]) / length;
    red += level * color[0];
    green += level * color[1];
    blue += level * color[2];
  }
  const ink = 3 * inked[t];
  red *= inks[ink];
  green *= inks[ink + 1];
  blue *= inks[ink + 2];
}

function touch(t, row, x, mask) {
  const at = row * width + x, held = shown[at];
  if (held === 0) {
    shown[at] = t << places | mask;
    return;
  }
  const ax = planes[3 * t], ay = planes[3 * t + 1], a0 = planes[3 * t + 2];
  let start = places * (-1 - held);
  if (held > 0) {
    const other = held >> places, had = held & all;
    if (had & mask) {
      const px = x + 0.5, py = row + 0.5, dx = ax - planes[3 * other], dy = ay - planes[3 * other + 1];
      const ahead = dx * px + dy * py + a0 - planes[3 * other + 2], tie = touching * Math.abs(ax * px + ay * py + a0);
      const within = reach * (Math.abs(dx) + Math.abs(dy)) + tie;
      if (Math.abs(ahead) > within) {
        if (ahead < 0 && !(mask & ~had)) return;
        if (ahead > 0 && !(had & ~mask)) {
          shown[at] = t << places | mask;
          return;
        }
      }
    }
    start = places * lists;
    if (start + places > parts.length) parts = grown(parts, start + places);
    parts[start] = held;
    for (let i = 1; i < places; i++) parts[start + i] = 0;
    shown[at] = -1 - lists++;
  }
  let won = mask, spot = -1;
  for (let i = start; i < start + places; i++) {
    const part = parts[i], both = part & mask;
    if (both) {
      const other = 3 * (part >> places);
      let lost = 0;
      for (let k = 0; k < places; k++) if (both >> k & 1) {
        const px = x + across[k], py = row + down[k], mine = ax * px + ay * py + a0;
        if (mine - planes[other] * px - planes[other + 1] * py - planes[other + 2] > touching * Math.abs(mine)) lost |= 1 << k;
      }
      won &= ~(both & ~lost);
      parts[i] = part & ~lost;
    }
    if (spot < 0 && !(parts[i] & all)) spot = i;
    if (part === 0) break;
  }
  if (won) parts[spot] = t << places | won;
}

function cover(t, row, start, end) {
  const line = row * width, y = row + 0.5, mine = t << places | all;
  const ax = planes[3 * t], ay = planes[3 * t + 1], a0 = planes[3 * t + 2];
  for (let x = start; x < end;) {
    const held = shown[line + x];
    if (held === 0) {
      do shown[line + x++] = mine; while (x < end && shown[line + x] === 0);
      continue;
    }
    if (held < 0 || (held & all) !== all) {
      touch(t, row, x++, all);
      continue;
    }
    const begin = x, other = held >> places;
    do x++; while (x < end && shown[line + x] === held);
    const dx = ax - planes[3 * other], dy = ay - planes[3 * other + 1], rest = dy * y + a0 - planes[3 * other + 2];
    const within = reach * (Math.abs(dx) + Math.abs(dy)) + touching * Math.abs(ax * (begin + 0.5) + ay * y + a0);
    const one = dx * (begin + 0.5) + rest, two = dx * (x - 0.5) + rest;
    if (one < -within && two < -within) continue;
    if (one > within && two > within) for (let i = begin; i < x; i++) shown[line + i] = mine;
    else for (let i = begin; i < x; i++) touch(t, row, i, all);
  }
}

const pixelAt = (n, size) => n > 0 ? n < size ? Math.ceil(n) | 0 : size : 0;

function trace(t, ax, ay, bx, by, cx, cy) {
  let swap = 0;
  if (ay > by) swap = ax, ax = bx, bx = swap, swap = ay, ay = by, by = swap;
  if (by > cy) swap = bx, bx = cx, cx = swap, swap = by, by = cy, cy = swap;
  if (ay > by) swap = ax, ax = bx, bx = swap, swap = ay, ay = by, by = swap;
  if (!(ay < cy)) return;
  if (gpu) return gpu.triangle(t, ax, ay, bx, by, cx, cy);
  const long = (cx - ax) / (cy - ay), upper = by > ay ? (bx - ax) / (by - ay) : 0, lower = cy > by ? (cx - bx) / (cy - by) : 0;
  const right = bx > ax + (by - ay) * long, bottom = pixelAt(cy, height);
  for (let row = pixelAt(ay - 1, height); row < bottom; row++) {
    let left = width, end = 0, stop = width;
    for (let i = 0; i < places; i++) {
      const y = row + down[i];
      let l = 0, r = 0;
      if (y >= ay && y < cy) {
        const one = ax + (y - ay) * long - across[i], two = (y < by ? ax + (y - ay) * upper : bx + (y - by) * lower) - across[i];
        l = pixelAt(right ? one : two, width);
        r = pixelAt(right ? two : one, width);
      }
      if (r < stop) stop = r;
      if (l < r) {
        turns[l] ^= 1 << i;
        turns[r] ^= 1 << i;
        if (l < left) left = l;
        if (r > end) end = r;
      }
    }
    let mask = 0;
    for (let x = left; x < end;) {
      mask ^= turns[x];
      turns[x] = 0;
      if (mask === all) {
        cover(t, row, x, stop);
        x = stop;
      } else {
        if (mask) touch(t, row, x, mask);
        x++;
      }
    }
    turns[end] = 0;
  }
}

const numbers = new Int32Array(1), real = new Float32Array(numbers.buffer);
export function isClosed(position) {
  const mark = at => {
    let mix = 0;
    for (let k = 0; k < 3; k++) {
      real[0] = position[at + k] + 0;
      mix = Math.imul(mix ^ numbers[0], 0x9e3779b1);
      mix ^= mix >>> 15;
    }
    return Math.imul(mix ^ mix >>> 13, 0x85ebca6b);
  };
  let one = 0, two = 0;
  const edge = (a, b) => {
    const c = Math.imul(a ^ a >>> 16, 0xc2b2ae35), d = Math.imul(b ^ b >>> 16, 0xc2b2ae35);
    one = one + Math.imul(a, d) - Math.imul(b, c) | 0;
    two = two + Math.imul(a ^ a >>> 11, b) - Math.imul(b ^ b >>> 11, a) | 0;
  };
  for (let i = 0; i < position.length; i += 9) {
    const a = mark(i), b = mark(i + 3), c = mark(i + 6);
    edge(a, b);
    edge(b, c);
    edge(c, a);
  }
  return one === 0 && two === 0;
}

function clipped(points, inside, limit) {
  return points.flatMap((a, i) => {
    const b = points[(i + 1) % points.length];
    if (inside(a) === inside(b)) return inside(a) ? [a] : [];
    const [kept, lost] = inside(a) ? [a, b] : [b, a], share = (limit - kept[2]) / (lost[2] - kept[2]);
    const cut = [kept[0] + (lost[0] - kept[0]) * share, kept[1] + (lost[1] - kept[1]) * share, limit];
    return inside(a) ? [a, cut] : [cut];
  });
}

export function lightFrom(around, above) {
  const [a, b] = [around, above].map(n => n * Math.PI / 180);
  return [Math.sin(a) * Math.cos(b), Math.sin(b), Math.cos(a) * Math.cos(b)];
}

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

let corners = new Float64Array(0);
let backs = new Float64Array(0), backCount = 0;

function later(t, ax, ay, bx, by, cx, cy) {
  if (7 * backCount === backs.length) backs = grown(backs, 7 * 256);
  const o = 7 * backCount++;
  backs[o] = t;
  backs[o + 1] = ax;
  backs[o + 2] = ay;
  backs[o + 3] = bx;
  backs[o + 4] = by;
  backs[o + 5] = cx;
  backs[o + 6] = cy;
}

function place(camera, { position, normal, transform, closed, inks: own, uv, face, fades }, first, object) {
  const { eye, frame } = camera, scale = scaleAt(camera, 1);
  const held = transforms.solid(transform ?? transforms.identity(3)), start = held.origin.map((n, i) => n - eye[i]);
  const [xx, xy, xz, x0, yx, yy, yz, y0, zx, zy, zz, z0] = [camera.right, camera.up, camera.forward].flatMap(axis =>
    [dot(axis, held.x), dot(axis, held.y), dot(axis, held.z), dot(axis, start)]);
  const sides = [cross(held.y, held.z), cross(held.z, held.x), cross(held.x, held.y)];
  const mirror = dot(held.x, sides[0]) < 0 ? -1 : 1, turn = Float64Array.from(sides.flat(), n => n * mirror);
  const sx = scale * width / frame[0], sy = scale * height / frame[1], cx = width / 2, cy = height / 2;
  const length = position.length;
  if (corners.length < 5 * length / 3) corners = grown(corners, 5 * length / 3);
  const at = corners;
  let least = Infinity;
  for (let i = 0, o = 0; i < length; i += 3, o += 5) {
    const px = position[i], py = position[i + 1], pz = position[i + 2];
    const x = xx * px + xy * py + xz * pz + x0, y = yx * px + yy * py + yz * pz + y0, depth = zx * px + zy * py + zz * pz + z0;
    const share = perspective ? 1 / depth : 1;
    at[o] = x;
    at[o + 1] = y;
    at[o + 2] = depth;
    at[o + 3] = cx + x * sx * share;
    at[o + 4] = cy - y * sy * share;
    if (depth < least) least = depth;
  }
  const hollow = !closed || least < near;
  reserve(length / 9);
  for (let i = 0, o = 0; i < length; i += 9, o += 15) {
    const ad = at[o + 2], bd = at[o + 7], cd = at[o + 12];
    if (ad < near && bd < near && cd < near || ad > far && bd > far && cd > far) continue;
    const cut = ad < near || bd < near || cd < near || ad > far || bd > far || cd > far;
    const x1 = at[o + 3], y1 = at[o + 4], x2 = at[o + 8], y2 = at[o + 9], x3 = at[o + 13], y3 = at[o + 14];
    if (!cut && (x1 <= 0 && x2 <= 0 && x3 <= 0 || y1 <= 0 && y2 <= 0 && y3 <= 0 ||
      x1 >= width && x2 >= width && x3 >= width || y1 >= height && y2 >= height && y3 >= height)) continue;

    const ax = at[o], ay = at[o + 1], ex = at[o + 5] - ax, ey = at[o + 6] - ay, ez = bd - ad;
    const fx = at[o + 10] - ax, fy = at[o + 11] - ay, fz = cd - ad;
    const nx = ey * fz - ez * fy, ny = ez * fx - ex * fz, nz = ex * fy - ey * fx, lie = nx * ax + ny * ay + nz * ad;
    const facing = perspective ? lie : nz, front = facing * mirror > 0;
    if (!front && !hollow) continue;
    const long = (nx * nx + ny * ny + nz * nz) * (perspective ? ax * ax + ay * ay + ad * ad : 1);
    if (!(facing * facing > edgeOn * edgeOn * long)) continue;

    const t = count++, gx = nx / (facing * sx), gy = -ny / (facing * sy);
    planes[3 * t] = gx;
    planes[3 * t + 1] = gy;
    planes[3 * t + 2] = (perspective ? nz : -lie) / facing - gx * cx - gy * cy;
    if (gpu) gpu.attributes(t, object, face?.[i / 3] ?? 0, fades?.[i / 9] ?? 1, uv, i / 9 * 6, at, o, sx, sy);
    inked[t] = own ? first + own[i / 9] : first;
    owners[t] = object + 1;
    const k0 = normal[i], k1 = normal[i + 1], k2 = normal[i + 2];
    if (k0 === normal[i + 3] && k1 === normal[i + 4] && k2 === normal[i + 5] &&
      k0 === normal[i + 6] && k1 === normal[i + 7] && k2 === normal[i + 8]) {
      const mx = turn[0] * k0 + turn[3] * k1 + turn[6] * k2, my = turn[1] * k0 + turn[4] * k1 + turn[7] * k2;
      const mz = turn[2] * k0 + turn[5] * k1 + turn[8] * k2, size = Math.sqrt(mx * mx + my * my + mz * mz);
      const sign = (front ? 1 : -1) / (size || 1), b = 9 * t;
      bends.fill(0, b, b + 9);
      bends[b + 2] = mx * sign;
      bends[b + 5] = my * sign;
      bends[b + 8] = mz * sign;
      smooth[t] = 0;
    } else {
      smooth[t] = 1;
      bend(t, normal, i, o, turn, mirror, sx, sy);
    }

    if (cut) {
      let shape = [o, o + 5, o + 10].map(k => [at[k], at[k + 1], at[k + 2]]);
      shape = clipped(clipped(shape, p => p[2] >= near, near), p => p[2] <= far, far);
      const flat = shape.map(([x, y, depth]) => [cx + x * sx / (perspective ? depth : 1), cy - y * sy / (perspective ? depth : 1)]);
      for (let k = 2; k < flat.length; k++) (front ? trace : later)(t, ...flat[0], ...flat[k - 1], ...flat[k]);
    } else if (front) trace(t, x1, y1, x2, y2, x3, y3);
    else later(t, x1, y1, x2, y2, x3, y3);
  }
}

function bend(t, normal, i, o, turn, mirror, sx, sy) {
  const cx = width / 2, cy = height / 2, b = 9 * t;
  for (let k = 0; k < 9; k++) bends[b + k] = 0;
  for (let corner = 0; corner < 3; corner++) {
    const j = i + 3 * corner, n0 = normal[j], n1 = normal[j + 1], n2 = normal[j + 2];
    const mx = turn[0] * n0 + turn[3] * n1 + turn[6] * n2, my = turn[1] * n0 + turn[4] * n1 + turn[7] * n2;
    const mz = turn[2] * n0 + turn[5] * n1 + turn[8] * n2, long = Math.sqrt(mx * mx + my * my + mz * mz);
    const p = o + (corner === 0 ? 5 : corner === 1 ? 10 : 0), q = o + (corner === 0 ? 10 : corner === 1 ? 0 : 5);
    const px = corners[p], py = corners[p + 1], pd = perspective ? corners[p + 2] : 1;
    const qx = corners[q], qy = corners[q + 1], qd = perspective ? corners[q + 2] : 1;
    const size = long > 0 ? mirror / long : 0, x = (py * qd - pd * qy) * size / sx, y = (px * qd - pd * qx) * size / sy;
    const rest = (px * qy - py * qx) * size - x * cx - y * cy;
    bends[b] += x * mx;
    bends[b + 1] += y * mx;
    bends[b + 2] += rest * mx;
    bends[b + 3] += x * my;
    bends[b + 4] += y * my;
    bends[b + 5] += rest * my;
    bends[b + 6] += x * mz;
    bends[b + 7] += y * mz;
    bends[b + 8] += rest * mz;
  }
}

let picture = new Float16Array(0), whole = new BigUint64Array(0), depths = new Float32Array(0), ids = new Float32Array(0);
let inks = new Float64Array(0);
const steps = 65536, shades = Float16Array.from({ length: steps + 1 }, (_, i) => light.fromLight(i / steps));
const shade = n => n >= 0 && n <= 1 ? shades[n * steps + 0.5 | 0] : light.fromLight(Math.min(65504, n));
function put(at, r, g, b, alpha) {
  picture[4 * at] = shade(r);
  picture[4 * at + 1] = shade(g);
  picture[4 * at + 2] = shade(b);
  picture[4 * at + 3] = alpha;
}

function blend(at, start, x, y) {
  let r = 0, g = 0, b = 0, covered = 0;
  for (let i = start; i < start + places && parts[i] !== 0; i++) {
    const t = parts[i] >> places, mask = parts[i] & all;
    colorAt(t, x + middleX[mask], y + middleY[mask]);
    r += red * countOf[mask];
    g += green * countOf[mask];
    b += blue * countOf[mask];
    covered += countOf[mask];
  }
  put(at, r / covered, g / covered, b / covered, covered / places);
}

function sound(t, at, end, x, y) {
  const a = planes[3 * t], rest = a * (x - at) + planes[3 * t + 1] * y + planes[3 * t + 2], low = near, high = far, deep = perspective;
  for (let i = at; i < end; i++) {
    const nearness = a * i + rest, depth = deep ? 1 / nearness : -nearness;
    depths[i] = depth < low ? low : depth > high ? high : depth;
  }
  ids.fill(owners[t], at, end);
}

function paint() {
  picture.fill(0, 0, 4 * width * height);
  depths.fill(far, 0, width * height);
  ids.fill(0, 0, width * height);
  for (let row = 0; row < height; row++) {
    const line = row * width, y = row + 0.5, end = line + width;
    for (let i = line; i < end;) {
      const held = shown[i], at = i++, x = at - line + 0.5;
      if (held === 0) continue;
      if (held < 0) {
        const start = places * (-1 - held);
        blend(at, start, x - 0.5, row);
        for (let k = start; k < start + places; k++) if (parts[k] & center) sound(parts[k] >> places, at, i, x, y);
        continue;
      }
      const t = held >> places, mask = held & all;
      if (mask === all) while (i < end && shown[i] === held) i++;
      if (mask & center) sound(t, at, i, x, y);
      if (smooth[t] && i > at + 1) {
        for (let k = at; k < i; k++) {
          colorAt(t, x + k - at, y);
          put(k, red, green, blue, 1);
        }
        continue;
      }
      colorAt(t, x - 0.5 + middleX[mask], row + middleY[mask]);
      put(at, red, green, blue, countOf[mask] / places);
      whole.fill(whole[at], at, i);
    }
  }
}

const one = [1, 1, 1], lit = n => light.linear(Math.max(0, n));
const brightness = 4 ** 2;
const shining = ({ color, intensity, ...lamp }) => ({
  ...lamp, color: color.map(lit), intensity: lamp.position ? intensity * brightness : intensity,
});
export function draw(camera, size, objects, lamps, { source = standard, aa = "9×", maps = [], solid = false } = {}, cpu = false) {
  ({ width, height } = size);
  lights = lamps.map(shining);
  ({ places, all, center, across, down, countOf, middleX, middleY, reach } = patterns[aa]);
  const palette = materials(objects, source, solid);
  palette.maps = maps;
  if (maps.length || lights.some(l => l.position)) palette.basic = false;
  gpu = cpu ? null : gpuFrame(camera, width, height, lights, palette, patterns[aa].offsets);
  ({ near } = camera);
  far = Math.min(camera.far, farthest);
  perspective = camera.angle > 0;
  const pixels = width * height;
  if (!gpu) {
    if (shown.length < pixels) {
      shown = new Int32Array(pixels);
      picture = new Float16Array(4 * pixels);
      whole = new BigUint64Array(picture.buffer);
      depths = new Float32Array(pixels);
      ids = new Float32Array(pixels);
    } else shown.fill(0, 0, pixels);
    if (turns.length <= width) turns = new Int32Array(width + 1);
  }
  lists = backCount = 0;
  count = 1;
  inks = Float64Array.from(objects.flatMap(({ color, tints = one }) =>
    tints.map((n, k) => Math.min(1, lit(n) * lit(color[k % 3])))));
  let first = 0;
  for (const [index, object] of objects.entries()) {
    place(camera, object, first, index);
    first += (object.tints ?? one).length / 3;
  }
  for (let i = 0; i < 7 * backCount; i += 7)
    trace(backs[i] | 0, backs[i + 1], backs[i + 2], backs[i + 3], backs[i + 4], backs[i + 5], backs[i + 6]);
  if (gpu) {
    const frame = gpu;
    gpu = null;
    const result = frame.finish(count, planes, bends, inked, inks);
    if (result) {
      return compute({
        ...size, ...result, previews: previews(far), entry: "gemmaRender", targets: { image: "rgba16f", depth: "r32f", ids: "r32f" },
        fallback: palette.basic && process.env.GEMMA_RENDER !== "gpu" ? {
          names: ["image", "depth", "ids"], draw: () => draw(camera, size, objects, lamps, { source, aa }, true),
        } : undefined,
      });
    }
    return draw(camera, size, objects, lamps, { source, aa }, true);
  }
  paint();
  return {
    image: createTexture({ ...size, format: "rgba16f" }, picture.subarray(0, 4 * pixels)),
    depth: createTexture({ ...size, format: "r32f" }, depths.subarray(0, pixels)),
    ids: createTexture({ ...size, format: "r32f" }, ids.subarray(0, pixels)),
  };
}
