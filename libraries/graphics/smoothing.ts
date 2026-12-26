import { corner } from "./corner.ts";

const spots = [[-0.125, -0.375], [0.375, -0.125], [-0.375, 0.125], [0.125, 0.375]], around = [-1, 0, 1];
const near = (n: number) => Math.max(0, 1 - Math.abs(n));
const taps = around.flatMap(y => around.flatMap(x => spots.map(([right, down], k) => ({ x, y, k, right: x + right, down: y + down }))))
  .map(tap => ({ ...tap, weight: near(tap.right) * near(tap.down) })).filter(({ weight }) => weight > 0);
const [own, others] = [true, false].map(inside => taps.filter(({ x, y }) => (x === 0 && y === 0) === inside));

export const smoothing = `${corner}@group(0) @binding(0) var drawn: texture_multisampled_2d<f32>;
@group(0) @binding(1) var depths: texture_depth_multisampled_2d;
@group(0) @binding(2) var<uniform> part: Part;
struct Part { corner: vec2i, last: vec2i }
struct Sum { light: vec3f, weight: f32, cover: f32 }
struct Face { color: vec4f, depth: f32, slope: vec2f, slack: f32, level: bool }
fn add(sum: ptr<function, Sum>, color: vec4f, near: f32) {
  let light = min(color.rgb, vec3f(65504));
  let share = near / max(1.0, max(light.r, max(light.g, light.b)));
  (*sum).light += share * light;
  (*sum).weight += share;
  (*sum).cover += near * color.a;
}
fn spot(at: vec2i) -> vec2i { return clamp(at, vec2i(0), part.last); }
fn look(face: Face, at: vec2i, step: vec2i, k: i32, away: vec2f) -> vec4f {
  let there = textureLoad(depths, spot(at + step), k);
  if (abs(there - face.depth - dot(face.slope, away)) <= face.slack) { return face.color; }
  if (face.level) {
    let across = textureLoad(depths, spot(at - step), k);
    if (abs(there + across - 2.0 * face.depth) <= 0.05 * abs(there - across) + 2e-4 * face.depth) { return face.color; }
  }
  return textureLoad(drawn, spot(at + step), k);
}
@fragment fn soften(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2i(at.xy) - part.corner;
${spots.map((_, k) => `  let c${k} = textureLoad(drawn, p, ${k});
  let d${k} = textureLoad(depths, p, ${k});`).join("\n")}
  let turn = vec2f(d1 - d2, d3 - d0);
  let slope = vec2f(1.2 * turn.x + 0.4 * turn.y, 1.2 * turn.y - 0.4 * turn.x);
  let color = 0.25 * (c0 + c1 + c2 + c3);
  let spread = max(max(abs(c0 - color), abs(c1 - color)), max(abs(c2 - color), abs(c3 - color)));
  let whole = all(spread <= 0.01 + 0.01 * abs(color)) && d0 < 0.9999999;
  let level = whole && d0 == d1 && d0 == d2 && d0 == d3;
  let slack = 0.05 * (abs(slope.x) + abs(slope.y)) + 1e-4 * d0;
  let face = Face(color, 0.25 * (d0 + d1 + d2 + d3), slope, select(-1.0, slack, whole && abs(d0 + d3 - d1 - d2) <= slack), level);
  var sum = Sum();
${own.map(({ k, weight }) => `  add(&sum, c${k}, ${weight});`).join("\n")}
${others.map(({ x, y, k, right, down, weight }) => `  add(&sum, look(face, p, vec2i(${x}, ${y}), ${k}, vec2f(${right}, ${down})), ${weight});`).join("\n")}
  return vec4f(sum.light / sum.weight, sum.cover / ${spots.length}.0);
}`;
