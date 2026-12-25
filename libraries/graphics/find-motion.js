import { glance, gp, instruments, mediaError, texture, ui } from "@gemma/core";
import { compute, pass } from "./pass.js";

const shrink = first => `fn level(at: vec2f) -> f32 {
  let c = textureSampleLevel(image0, smoothly, at / vec2f(textureDimensions(image0)), 0.0);
  return ${first ? "c.a * brightnessOf(vec4f(displayRGB(c.rgb / max(c.a, 1e-5)), 1))" : "c.r"};
}
fn draw(at: vec2f) -> vec4f {
  let far = settings.step;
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

const follow = (first, last) => `fn now(at: vec2i) -> vec3f {
  return textureLoad(image0, clamp(at, vec2i(0), vec2i(textureDimensions(image0)) - 1), 0).rgb;
}
fn before(at: vec2f) -> f32 {
  return textureSampleLevel(image1, smoothly, at / vec2f(textureDimensions(image1)), 0.0).r;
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
  let size = vec2f(textureDimensions(image2));
  let ratio = vec2f(textureDimensions(image0)) / size;
  for (var i = 0; i < 5; i++) {
    let off = array(vec2f(0), vec2f(-1), vec2f(1, -1), vec2f(-1, 1), vec2f(1))[i];
    let guess = ratio * textureSampleLevel(image2, smoothly, (at / ratio + 0.75 * off) / size, 0.0).xy;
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
const steps = new Map([true, false].flatMap(first => [true, false].map(last => [`${first} ${last}`, follow(first, last)])));

const agree = `fn draw(at: vec2f) -> vec4f {
  let way = textureLoad(image0, vec2i(at), 0).xy;
  let far = length(way);
  let last = vec2i(textureDimensions(image0)) - 1;
  var sum = vec2f(0);
  var count = 0.0;
  if (far == 0.0) { return vec4f(0, 0, 0, 1); }
  for (var y = -3; y < 4; y++) {
    for (var x = -3; x < 4; x++) {
      let there = vec2i(at) + 3 * vec2i(x, y);
      if (any(there < vec2i(0)) || any(there > last)) { continue; }
      let other = textureLoad(image0, there, 0).xy;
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
const most = 640, least = 12, patience = 0.2;

function levelsOf(image) {
  const levels = [];
  let from = image, { width, height } = image.texture;
  for (let first = true; first || min(width, height) > least; first = false) {
    const size = first && max(width, height) <= most / 2 ? [width, height] : [ceil(width / 2), ceil(height / 2)];
    from = pass({ width: size[0], height: size[1], images: [from], code: shrink(first), settings: { step: [width / size[0], height / size[1]] } });
    [width, height] = size;
    if (max(width, height) <= most) levels.push(from);
  }
  return levels;
}

function motionOf(now, before, { width, height }) {
  const targets = { motionMap: "rg32f" };
  if (!before) return compute({ width, height, code: nothing, targets });
  let found = null;
  for (let i = now.length - 1; i >= 0; i--)
    found = pass({ width: now[i].texture.width, height: now[i].texture.height, images: [now[i], before[i], ...found ? [found] : []], code: steps.get(`${!found} ${!i}`) });
  const calm = pass({ width: found.texture.width, height: found.texture.height, images: [found], code: agree });
  return compute({ width, height, code: spread, images: [calm], targets });
}

const alike = (a, b) => a && a.texture.width === b.texture.width && a.texture.height === b.texture.height;
const face = { width: 266, height: 154 }, rim = 5, cell = 14;

function arrows(motion) {
  const seen = glance(motion, "rg32f");
  if (!seen) return [];
  const { width, height, data } = seen, scale = min((face.width - 2 * rim) / width, (face.height - 2 * rim) / height);
  const [w, h] = [width * scale, height * scale], [left, top] = [(face.width - w) / 2, (face.height - h) / 2];
  const columns = max(1, Math.round(w / cell)), rows = max(1, Math.round(h / cell)), found = [];
  for (let row = 0; row < rows; row++) for (let column = 0; column < columns; column++) {
    const sum = [0, 0];
    for (let i = 0; i < 16; i++) {
      const x = Math.floor((column + (i % 4 + 0.5) / 4) * width / columns), y = Math.floor((row + ((i >> 2) + 0.5) / 4) * height / rows), at = 2 * (y * width + x);
      sum[0] -= data[at] / 16, sum[1] -= data[at + 1] / 16;
    }
    const share = hypot(...sum) / motion.texture.width, length = hypot(...sum);
    if (share < 2.5e-4) continue;
    const reach = 0.95 * cell * min(1, 0.25 + (share / 0.02) ** 0.5 * 0.75), [x, y] = sum.map(n => n / length * reach / 2);
    found.push([left + (column + 0.5) * w / columns, top + (row + 0.5) * h / rows, x, y]);
  }
  return found;
}

export default {
  name: "Find Motion",
  description: "Find how far every part of a picture moved since the last picture",
  tags: ["optical flow", "motion", "velocity", "movement", "motion vectors", "motion detection", "camera", "video", "flow", "tracking", "direction"],
  accent: "#7fd3ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5h5m-1.8-1.8L7 5 5.2 6.8M2 13h5m-1.8-1.8L7 13l-1.8 1.8M10.5 5H16m-1.8-1.8L16 5l-1.8 1.8M10.5 13H16m-1.8-1.8L16 13l-1.8 1.8M6 9h6m-1.8-1.8L12 9l-1.8 1.8"/>
  </svg>`,
  stateful: true,
  inputs: { image: [texture(), "The moving picture to watch."] },
  outputs: { motionMap: [texture(), "How far and which way each pixel moved."] },
  execute({ inputs: { image }, tick, simulationHz, previous, saveState, rest }) {
    if (!image) return null;
    const old = alike(previous?.inputs.image, image) ? previous.state : null;
    if (old && previous.inputs.image === image) {
      saveState(old);
      if (!old.moving) rest();
      else if (tick - old.tick < patience * simulationHz) return previous.outputs;
      else saveState({ ...old, moving: false });
      return old.moving ? motionOf(old.levels, null, image.texture) : previous.outputs;
    }
    const levels = levelsOf(image);
    saveState({ levels, tick, moving: !!old });
    return motionOf(levels, old?.levels, image.texture);
  },
  display({ ports, output, error }) {
    const image = ports.image.value, motion = output("motionMap"), fault = motion ? mediaError(motion) : error;
    const marks = motion && !fault ? arrows(motion) : [];
    return [
      ui.ports(instruments.picturePanel(image, {
        ...face, ...fault && { fault },
        paint(p) {
          for (const [color, width] of [["#0b1013c0", 3.4], [instruments.amber, 1.5]]) {
            const line = marks.map(([x, y, a, b]) => {
              const tip = [x + a, y + b], back = [-0.7 * a, -0.7 * b], wing = [-0.45 * b, 0.45 * a];
              return gp.trail([[x - a, y - b], tip]) + gp.trail([[tip[0] + back[0] + wing[0], tip[1] + back[1] + wing[1]], tip, [tip[0] + back[0] - wing[0], tip[1] + back[1] - wing[1]]]);
            }).join("");
            if (line) p.path(line, color, width);
          }
        },
      }), { input: "image", output: "motionMap" }),
    ];
  },
};
