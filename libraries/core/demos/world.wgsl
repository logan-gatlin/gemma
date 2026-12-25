
const white = vec3f(1, 0.98, 0.95);
const cream = vec3f(0.976, 0.925, 0.851);
const peach = vec3f(0.984, 0.863, 0.769);
const coral = vec3f(1, 0.337, 0.22);
const yellow = vec3f(1, 0.773, 0.18);
const pale = vec3f(0.565, 0.718, 0.878);
const blue = vec3f(0.247, 0.447, 0.706);
const deep = vec3f(0.11, 0.294, 0.49);
const navy = vec3f(0.067, 0.161, 0.282);
const ink = vec3f(0.043, 0.114, 0.208);
var<private> soft: f32;

fn edge(far: f32) -> f32 { return saturate(0.5 - far / soft); }
fn pill(p: vec2f, a: vec2f, b: vec2f, r: f32) -> f32 {
  let way = b - a;
  return length(p - a - way * saturate(dot(p - a, way) / max(dot(way, way), 1e-4))) - r;
}
fn wedge(p: vec2f, a: vec2f, b: vec2f, c: vec2f) -> f32 {
  let one = b - a; let two = c - b; let three = a - c;
  let u = p - a; let v = p - b; let w = p - c;
  let x = u - one * saturate(dot(u, one) / dot(one, one));
  let y = v - two * saturate(dot(v, two) / dot(two, two));
  let z = w - three * saturate(dot(w, three) / dot(three, three));
  let turn = sign(one.x * three.y - one.y * three.x);
  let d = min(min(vec2f(dot(x, x), turn * (u.x * one.y - u.y * one.x)), vec2f(dot(y, y), turn * (v.x * two.y - v.y * two.x))),
    vec2f(dot(z, z), turn * (w.x * three.y - w.y * three.x)));
  return -sqrt(d.x) * sign(d.y);
}
fn tree(p: vec2f, foot: vec2f, tall: f32) -> f32 {
  let q = (p - foot) / tall;
  let far = min(min(wedge(q, vec2f(0, -1), vec2f(0.2, -0.58), vec2f(-0.2, -0.58)), wedge(q, vec2f(0, -0.78), vec2f(0.27, -0.3), vec2f(-0.27, -0.3))),
    wedge(q, vec2f(0, -0.54), vec2f(0.34, 0.02), vec2f(-0.34, 0.02)));
  return far * tall;
}
fn over(under: vec3f, over: vec3f, far: f32) -> vec3f { return mix(under, over, edge(far)); }
fn settle(at: vec2f) -> vec2f {
  let scale = max(size.x / 1020, size.y / 680);
  soft = 1 / scale;
  return (at - 0.5 * size) / scale + vec2f(510, 340);
}
fn sky(p: vec2f) -> vec3f { return over(cream, peach, 200 - p.y); }
fn box(p: vec2f, low: vec2f, high: vec2f, r: f32) -> f32 {
  let q = abs(p - 0.5 * (low + high)) - 0.5 * (high - low) + r;
  return length(max(q, vec2f())) + min(max(q.x, q.y), 0) - r;
}
fn paint(c: vec4f) -> vec3f { return displayRGB(c.rgb); }
fn ball(p: vec2f, at: vec2f, r: f32) -> f32 { return length(p - at) - r; }
fn ring(p: vec2f, at: vec2f, r: f32, wide: f32) -> f32 { return abs(length(p - at) - r) - 0.5 * wide; }
fn square(p: vec2f, at: vec2f, half: f32) -> f32 { return box(p, at - half, at + half, 0.25 * half); }
fn arrow(p: vec2f, a: vec2f, b: vec2f, wide: f32) -> f32 {
  let way = normalize(b - a);
  let side = vec2f(-way.y, way.x) * 2 * wide;
  let neck = b - way * 3.2 * wide;
  return min(pill(p, a, neck, 0.5 * wide), wedge(p, b, neck + side, neck - side) - 1);
}
fn shape(p: vec2f, at: vec2f, r: f32, kind: i32) -> f32 {
  if (kind == 1) { return square(p, at, 0.88 * r); }
  if (kind == 2) { return tree(p, at + vec2f(0, 1.5 * r), 3 * r); }
  return ball(p, at, r);
}
fn flat(far: f32) -> f32 { return max(far, 0) * 1e4 - 1; }
