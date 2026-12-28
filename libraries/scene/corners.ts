const reach = 0.12, slices = 2, steps = 8, halvings = 3;

export const cornering = `
struct View { matrix: mat4x4f, eye: vec3f, perspective: f32, forward: vec3f, count: f32, size: vec2f, near: f32, far: f32, shift: vec4f, least: f32, across: f32, corner: vec2f }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var drawn: texture_depth_multisampled_2d;
@group(0) @binding(2) var given: texture_2d<f32>;
@group(0) @binding(3) var deep: texture_storage_2d<r32float, write>;
@group(0) @binding(4) var dark: texture_storage_2d<rg32float, write>;
fn scaleOf() -> f32 { return 0.5 * view.size.x * length(vec3f(view.matrix[0].x, view.matrix[1].x, view.matrix[2].x) + 2.0 * view.shift.x * view.forward); }
fn reachAt(depth: f32) -> f32 { return ${reach} * view.size.y / scaleOf() * select(1.0, depth, view.perspective > 0.0); }
@compute @workgroup_size(8, 8) fn deepen(@builtin(global_invocation_id) id: vec3u) {
  let corner = vec2u(view.corner) / 2u;
  if (any(id.xy < corner) || any(id.xy >= textureDimensions(deep))) { return; }
  let at = 2u * (id.xy - corner);
  if (any(at >= textureDimensions(drawn))) { return; }
  let z = textureLoad(drawn, at, 0);
  let fall = -dot(vec3f(view.matrix[0].z, view.matrix[1].z, view.matrix[2].z), view.forward);
  let start = view.matrix[3].z;
  let depth = select((start - z) / fall, start / (z + fall), view.perspective > 0.0);
  textureStore(deep, id.xy, vec4f(select(depth, 0.0, z <= 0.0)));
}
fn placed(p: vec2f, depth: f32) -> vec3f {
  let at = 2.0 * p + vec2f(0.375, 0.125) - (0.5 - view.shift.xy * vec2f(1, -1)) * view.size;
  return vec3f(at * vec2f(1, -1) * select(1.0, depth, view.perspective > 0.0) / scaleOf(), depth);
}
fn sideOf(p: vec2i, step: vec2i, here: vec3f) -> vec3f {
  let last = vec2i(textureDimensions(given)) - 1;
  let a = textureLoad(given, min(p + step, last), 0).r;
  let b = textureLoad(given, max(p - step, vec2i(0)), 0).r;
  let after = placed(vec2f(p + step), a) - here;
  let before = here - placed(vec2f(p - step), b);
  let one = a > 0.0 && all(p + step <= last);
  let other = b > 0.0 && all(p - step >= vec2i(0));
  return select(before, after, one && (!other || abs(after.z) < abs(before.z)));
}
fn riseAt(at: vec2f, from_: vec3f, v: vec3f, axis: vec3f, lean: vec3f, room: f32, least: f32) -> f32 {
  let to = vec2i(floor(at));
  if (any(to < vec2i(0)) || any(to >= vec2i(textureDimensions(given)))) { return least; }
  let depth = textureLoad(given, to, 0).r;
  if (depth <= 0.0) { return least; }
  var ray = placed(vec2f(to), depth) - from_;
  ray -= dot(ray, axis) * lean;
  let away = length(ray);
  return max(least, mix(least, dot(ray / away, v), saturate((1.0 - away / room) / 0.6)));
}
@compute @workgroup_size(8, 8) fn darken(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(dark))) { return; }
  let p = vec2i(id.xy);
  let depth = textureLoad(given, p, 0).r;
  if (depth <= 0.0) {
    textureStore(dark, id.xy, vec4f(1, 0, 0, 0));
    return;
  }
  let own = placed(vec2f(p), depth);
  let v = select(vec3f(0, 0, -1), -normalize(own), view.perspective > 0.0);
  var n = normalize(cross(sideOf(p, vec2i(1, 0), own), sideOf(p, vec2i(0, 1), own)));
  if (dot(n, v) < 0.0) { n = -n; }
  let q = id.xy;
  let b = q.x ^ q.y;
  let one = ((b & 1u) << 3u) | ((q.y & 1u) << 2u) | (b & 2u) | ((q.y & 2u) >> 1u);
  let turn = f32(one) / 16.0;
  let shift = fract(0.618034 * f32(one) + 0.5);
  let wide = 0.5 * ${reach} * view.size.y;
  let room = reachAt(depth);
  let here = own + 0.01 * room * v;
  var open = 0.0;
  var whole = 0.0;
  for (var s = 0; s < ${slices}; s++) {
    let phi = 3.14159265 / ${slices}.0 * (f32(s) + turn);
    let way = vec2f(cos(phi), sin(phi));
    let line = vec3f(way.x, -way.y, 0);
    let along = line - dot(line, v) * v;
    let axis = normalize(cross(line, v));
    let shown = n - axis * dot(n, axis);
    let lean = axis - v * dot(n, axis) / max(dot(n, v), 0.1);
    let long = max(length(shown), 1e-6);
    let level = saturate(dot(shown, v) / long);
    let bent = sign(dot(along, shown)) * acos(level);
    let least = vec2f(cos(bent - 1.5707963), cos(bent + 1.5707963));
    var ends = least;
    for (var side = 0; side < 2; side++) {
      let go = f32(2 * side - 1) * way;
      var best = 0.0;
      var step = 1.0 / ${steps}.0;
      for (var k = 0; k < ${steps + halvings}; k++) {
        var r = (f32(k) + shift) * step;
        if (k >= ${steps}) {
          step *= 0.5;
          r = best - step;
        }
        if (r <= 0.0) { continue; }
        let rise = riseAt(vec2f(p) + 0.5 + max(1.0, wide * r * r) * go, here, v, axis, lean, room, least[side]);
        if (rise > ends[side]) {
          ends[side] = rise;
          best = r;
        }
      }
    }
    let low = bent + max(-acos(clamp(ends.x, -1.0, 1.0)) - bent, -1.5707963);
    let high = bent + min(acos(clamp(ends.y, -1.0, 1.0)) - bent, 1.5707963);
    open += long * (2.0 * level + 2.0 * (low + high) * sin(bent) - cos(2.0 * low - bent) - cos(2.0 * high - bent));
    whole += 4.0 * long * (level + bent * sin(bent));
  }
  textureStore(dark, id.xy, vec4f(saturate(open / whole), depth, 0, 0));
}
@compute @workgroup_size(8, 8) fn calm(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(dark))) { return; }
  let p = vec2i(id.xy);
  let last = vec2i(textureDimensions(given)) - 1;
  let own = textureLoad(given, p, 0).rg;
  var near = array<f32, 4>();
  var steps = array<vec2i, 4>(vec2i(-1, 0), vec2i(1, 0), vec2i(0, -1), vec2i(0, 1));
  for (var k = 0; k < 4; k++) { near[k] = textureLoad(given, clamp(p + steps[k], vec2i(0), last), 0).g; }
  let before = vec2f(own.g - near[0], own.g - near[2]);
  let after = vec2f(near[1] - own.g, near[3] - own.g);
  let slope = select(before, after, abs(after) < abs(before));
  let slack = 0.1 * reachAt(own.g);
  var sum = 0.0;
  var total = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let c = textureLoad(given, clamp(p + vec2i(x, y), vec2i(0), last), 0).rg;
      let edge = select(1.0, 0.5, abs(x) == 2) * select(1.0, 0.5, abs(y) == 2);
      let w = edge * saturate(1.5 - abs(c.g - own.g - dot(slope, vec2f(vec2i(x, y)))) / slack);
      sum += w * c.r;
      total += w;
    }
  }
  textureStore(dark, id.xy, vec4f(select(1.0, sum / max(total, 1e-6), own.g > 0.0), own.g, 0, 0));
}`;

export const cornered = `
@group(0) @binding(10) var gemmaCorners: texture_2d<f32>;
var<private> gemmaOpen = 1.0;
fn gemmaOpened(at: vec2f, depth: f32, pixel: f32) -> f32 {
  let last = vec2i(textureDimensions(gemmaCorners)) - 1;
  if (all(last == vec2i(0))) { return 1.0; }
  let q = 0.5 * at - 0.25;
  let low = floor(q);
  let room = ${reach} * gemmaView.size.y * pixel;
  var sum = 0.0;
  var total = 0.0;
  var away = 1.0;
  for (var i = 0; i < 4; i++) {
    let step = vec2f(f32(i & 1), f32(i >> 1));
    let c = textureLoad(gemmaCorners, clamp(vec2i(low + step), vec2i(0), last), 0);
    let share = abs(1.0 - step - (q - low));
    let off = abs(c.g - depth) / room;
    let w = (share.x * share.y + 0.01) / (0.01 + off);
    sum += w * c.r;
    total += w;
    away = min(away, off);
  }
  return mix(sum / total, 1.0, smoothstep(0.3, 1.0, away));
}
fn gemmaBounced(open: f32, color: vec3f) -> vec3f {
  let c = min(color, vec3f(1));
  return max(vec3f(open), ((open * (2.0404 * c - 0.3324) - 4.7951 * c + 0.6417) * open + 2.7552 * c + 0.6903) * open);
}`;
