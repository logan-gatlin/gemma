export const lining = (least: string | number, fine: string | number) => `
@group(1) @binding(2) var<storage, read> gemmaKnots: array<f32>;
@group(1) @binding(3) var<storage, read> gemmaSizes: array<f32>;
@group(1) @binding(4) var<storage, read> gemmaPaints: array<vec4f>;
@group(1) @binding(5) var<storage, read> gemmaStarts: array<f32>;
@group(1) @binding(6) var<storage, read> gemmaStops: array<f32>;
@group(1) @binding(7) var<storage, read> gemmaFades: array<f32>;
struct GemmaLine {
  @builtin(position) at: vec4f,
  @location(0) pixel: vec2f,
  @location(1) @interpolate(flat) ends: vec4f,
  @location(2) @interpolate(flat) radii: vec2f,
  @location(3) @interpolate(flat) span: vec2f,
  @location(4) @interpolate(flat) start: vec4f,
  @location(5) @interpolate(flat) stop: vec4f,
  @location(6) @interpolate(flat) first: vec4f,
  @location(7) @interpolate(flat) last: vec4f,
  @location(8) @interpolate(flat) before: vec4f,
  @location(9) @interpolate(flat) after: vec4f,
  @location(10) @interpolate(flat) thing: u32,
  @location(11) @interpolate(flat) fine: u32,
  @location(12) @interpolate(flat) row: u32,
}
fn gemmaFade(i: u32) -> f32 { return saturate(gemmaFades[min(i, arrayLength(&gemmaFades) - 1u)]); }
fn gemmaLink(t: GemmaThing, i: u32) -> vec2u {
  if (f32(i) >= t.line.z || gemmaFade(i) <= 0.0) { return vec2u(0); }
  let link = vec2f(gemmaStarts[i], gemmaStops[i]);
  return select(vec2u(0), vec2u(link), all(link >= vec2f(0)) && all(link < vec2f(t.line.y)) && all(link == floor(link)));
}
fn gemmaKnot(t: GemmaThing, i: u32) -> vec4f {
  let p = vec3f(gemmaKnots[3u * i], gemmaKnots[3u * i + 1u], gemmaKnots[3u * i + 2u]);
  let size = abs(gemmaSizes[min(i, arrayLength(&gemmaSizes) - 1u)]) * sqrt(length(cross(t.x, t.y)));
  let at = mat3x3f(t.x, t.y, t.z) * p + t.origin;
  return vec4f(at, 0.5 * gemmaBroad(2.0 * t.line.x * size, 0.5, at));
}
fn gemmaInk(t: GemmaThing, i: u32) -> vec4f {
  let paint = gemmaPaints[min(i, arrayLength(&gemmaPaints) - 1u)];
  return vec4f(min(vec3f(1), t.tint.rgb * linearRGB(max(vec3f(0), paint.rgb))), t.tint.a * paint.a);
}
fn gemmaAhead(p: vec3f) -> f32 { return select(1.0, dot(p, gemmaView.forward), gemmaView.perspective > 0.0); }
fn gemmaSeen(p: vec3f) -> vec3f {
  let c = gemmaView.matrix * vec4f(p, 1);
  return vec3f((0.5 + vec2f(0.5, -0.5) * c.xy / c.w) * gemmaView.size, c.z / c.w);
}
fn gemmaWide(p: vec4f) -> f32 { return max(p.w / gemmaPixel(p.xyz), ${least} * 0.5); }
fn gemmaBeside(t: GemmaThing, i: u32, here: vec4f, near: f32) -> vec4f {
  let there = gemmaKnot(t, i);
  if (!gemmaReal(there.xyz)) { return vec4f(0); }
  let seen = mix(here, there, saturate((gemmaAhead(here.xyz) - near) / max(gemmaAhead(here.xyz) - gemmaAhead(there.xyz), 1e-30)));
  let p = select(seen, there, gemmaAhead(there.xyz) >= near);
  return vec4f(gemmaSeen(p.xyz).xy, gemmaWide(p), 1);
}
@vertex fn gemmaStroke(@builtin(vertex_index) index: u32, @location(3) used: f32, @location(5) thing: u32) -> GemmaLine {
  let row = u32(used);
  let t = gemmaThings[thing];
  var line: GemmaLine;
  line.at = vec4f(0, 0, 2, 1);
  let link = gemmaLink(t, row);
  if (link.x == link.y) { return line; }
  var a = gemmaKnot(t, link.x);
  var b = gemmaKnot(t, link.y);
  if (!gemmaReal(a.xyz) || !gemmaReal(b.xyz) || a.w + b.w <= 0.0) { return line; }
  if (distance(a.xyz, b.xyz) < 0.1 * gemmaPixel(a.xyz)) {
    a.w = 0.5 * gemmaBroad(2.0 * a.w, 1.0, a.xyz);
    b.w = 0.5 * gemmaBroad(2.0 * b.w, 1.0, b.xyz);
  }
  let ahead = vec2f(gemmaAhead(a.xyz), gemmaAhead(b.xyz));
  let near = select(0.0, max(gemmaView.near, 1e-6 * max(ahead.x, ahead.y)), gemmaView.perspective > 0.0);
  if (max(ahead.x, ahead.y) <= near) { return line; }
  let cut = (near - ahead.x) / select(ahead.y - ahead.x, 1.0, ahead.x == ahead.y);
  var span = vec2f(select(0.0, cut, ahead.x < near), select(1.0, cut, ahead.y < near));
  let p = select(mix(a, b, span.x), a, span.x == 0.0);
  let q = select(mix(a, b, span.y), b, span.y == 1.0);
  let wide = max(gemmaWide(p), gemmaWide(q));
  let s = gemmaSeen(p.xyz);
  let e = gemmaSeen(q.xyz);
  let room = max(gemmaView.size.x, gemmaView.size.y) + wide;
  let way = select(e.xy - s.xy, vec2f(1e-6), abs(e.xy - s.xy) < vec2f(1e-6));
  let one = (vec2f(-room) - s.xy) / way;
  let two = (gemmaView.size + room - s.xy) / way;
  let enters = min(one, two);
  let leaves = max(one, two);
  let part = vec2f(max(0.0, max(enters.x, enters.y)), min(1.0, min(leaves.x, leaves.y)));
  if (part.x >= part.y) { return line; }
  let sides = vec2f(gemmaAhead(p.xyz), gemmaAhead(q.xyz));
  let real = select(part * sides.x / ((1.0 - part) * sides.y + part * sides.x), part, part == vec2f(0, 1));
  line.start = select(mix(p, q, real.x), p, part.x == 0.0);
  line.stop = select(mix(p, q, real.y), q, part.y == 1.0);
  span = select(mix(span.xx, span.yy, real), span, part == vec2f(0, 1));
  let from_ = select(mix(s, e, part.x), s, part.x == 0.0);
  let to_ = select(mix(s, e, part.y), e, part.y == 1.0);
  line.radii = vec2f(gemmaWide(line.start), gemmaWide(line.stop));
  line.ends = vec4f(from_.xy, to_.xy);
  line.span = span;
  let fade = vec4f(1, 1, 1, gemmaFade(row));
  let inks = array<vec4f, 2>(gemmaInk(t, link.x) * fade, gemmaInk(t, link.y) * fade);
  line.first = mix(inks[0], inks[1], span.x);
  line.last = mix(inks[0], inks[1], span.y);
  let left = gemmaLink(t, row - 1u);
  let right = gemmaLink(t, row + 1u);
  if (span.x > 0.0) { line.before = vec4f(0, 0, 0, 2); }
  else if (left.x != left.y && left.y == link.x) { line.before = gemmaBeside(t, left.x, a, near); }
  if (span.y < 1.0) { line.after = vec4f(0, 0, 0, 2); }
  else if (right.x != right.y && right.x == link.y) { line.after = gemmaBeside(t, right.y, b, near); }
  line.thing = thing;
  line.row = row;
  line.fine = u32(2.0 * min(line.radii.x, line.radii.y) < ${fine});
  let reach = max(line.radii.x, line.radii.y) + 1.0;
  let long = distance(from_.xy, to_.xy);
  let dir = select(vec2f(1, 0), (to_.xy - from_.xy) / long, long > 1e-4);
  let corner = select(index, 6u - index, index > 2u);
  let along = f32(corner & 1u);
  line.pixel = mix(from_.xy, to_.xy, along) + dir * (2.0 * along - 1.0) * reach + vec2f(-dir.y, dir.x) * (2.0 * f32(corner >> 1u) - 1.0) * reach;
  line.at = vec4f((line.pixel / gemmaView.size * 2.0 - 1.0) * vec2f(1, -1), 0.5, 1);
  return line;
}
fn gemmaAlong(at: vec2f, ends: vec4f, radii: vec2f) -> f32 {
  let long = distance(ends.xy, ends.zw);
  let lean = (radii.x - radii.y) / max(long, 1e-6);
  if (long < 1e-4 || abs(lean) > 0.99) { return select(0.0, 1.0, radii.y > radii.x); }
  let way = (ends.zw - ends.xy) / long;
  let from_ = at - ends.xy;
  return saturate((dot(from_, way) - abs(dot(from_, vec2f(-way.y, way.x))) * lean / sqrt(1.0 - lean * lean)) / long);
}
fn gemmaCovers(at: vec2f, ends: vec4f, radii: vec2f, more: f32) -> bool {
  let along = gemmaAlong(at, ends, radii);
  return distance(at, mix(ends.xy, ends.zw, along)) <= mix(radii.x, radii.y, along) + more;
}
fn gemmaThin(l: GemmaLine, wide: f32) -> f32 {
  let from_ = l.pixel - l.ends.xy;
  let long = distance(l.ends.xy, l.ends.zw);
  let way = select(vec2f(1, 0), (l.ends.zw - l.ends.xy) / long, long > 1e-4);
  let x = dot(from_, way);
  let open = vec2<bool>(l.before.w == 0.0, l.after.w == 0.0);
  let start = select(-1e9, -${Math.PI / 8} * wide, open.x);
  let stop = select(1e9, long + ${Math.PI / 8} * wide, open.y);
  let away = distance(from_, way * clamp(x, select(0.0, -1e9, open.x), select(long, 1e9, open.y)));
  return clamp(0.5 * wide + 0.5 - away, 0.0, min(1.0, wide)) * saturate(min(x + 0.5, stop) - max(x - 0.5, start));
}
fn gemmaTo(way: vec2f) -> vec2f { return way / max(length(way), 1e-6); }
fn gemmaHalfway(a: vec2f, b: vec2f, c: vec2f) -> vec2f {
  let one = gemmaTo(b - a);
  let sum = one + gemmaTo(c - b);
  return select(sum, vec2f(-one.y, one.x), dot(sum, sum) < 1e-6);
}
fn gemmaOwns(l: GemmaLine, at: vec2f, more: f32) -> bool {
  let a = l.ends.xy;
  let b = l.ends.zw;
  if (l.before.w == 2.0 && dot(at - a, b - a) < 0.0) { return false; }
  if (l.after.w == 2.0 && dot(at - b, b - a) > 0.0) { return false; }
  if (l.before.w == 1.0 && dot(at - a, gemmaHalfway(l.before.xy, a, b)) < 0.0 && gemmaCovers(at, vec4f(l.before.xy, a), vec2f(l.before.z, l.radii.x), more)) { return false; }
  return !(l.after.w == 1.0 && dot(at - b, gemmaHalfway(a, b, l.after.xy)) >= 0.0 && gemmaCovers(at, vec4f(b, l.after.xy), vec2f(l.radii.y, l.after.z), more));
}
fn gemmaTube(l: GemmaLine, whole: bool) -> GemmaForm {
  let part = gemmaAlong(l.pixel, l.ends, l.radii);
  let sides = vec2f(gemmaAhead(l.start.xyz), gemmaAhead(l.stop.xyz));
  let real = part * sides.x / ((1.0 - part) * sides.y + part * sides.x);
  let core = mix(l.start, l.stop, real);
  let through = l.start.xyz + gemmaTurned((l.pixel - l.ends.xy) * vec2f(1, -1)) * gemmaPixel(l.start.xyz);
  let toEye = gemmaToEye(through);
  let long = distance(l.start.xyz, l.stop.xyz);
  let way = (l.stop.xyz - l.start.xyz) / max(long, 1e-30);
  let up = toEye - way * dot(way, toEye);
  let steep = max(length(up), 1e-6);
  let top = up / steep;
  let side = cross(way, top);
  let from_ = through - l.start.xyz;
  let across = clamp(dot(from_, side) / max(core.w, 1e-30), -1.0, 1.0);
  let high = sqrt(1.0 - across * across);
  var normal = side * across + top * high;
  var position = from_ + toEye * (core.w * high - dot(from_, top)) / steep;
  position += l.start.xyz + way * (clamp(dot(position, way), 0.0, long) - dot(position, way));
  for (var k = 0u; k < 2u; k++) {
    if (!whole && select(l.before.w, l.after.w, k == 1u) == 1.0) { continue; }
    let end = select(l.start, l.stop, k == 1u);
    let away = through - end.xyz;
    let off = away - toEye * dot(away, toEye);
    let room = end.w * end.w - dot(off, off);
    if (room < 0.0 && part != f32(k)) { continue; }
    let ball = off * min(1.0, end.w / max(length(off), 1e-30)) + toEye * sqrt(max(0.0, room));
    if (dot(ball, way) * (2.0 * f32(k) - 1.0) < 0.0) { continue; }
    normal = ball / max(end.w, 1e-30);
    position = end.xyz + ball;
  }
  var form: GemmaForm;
  form.small = 1.0 - smoothstep(2.0, 4.0, 2.0 * mix(l.radii.x, l.radii.y, part));
  form.position = position;
  form.normal = normalize(mix(normal, top, form.small));
  form.plain = form.normal;
  form.toEye = toEye;
  form.core = core.xyz;
  form.radius = core.w;
  form.depth = clamp(dot(position, gemmaView.forward), gemmaView.near, gemmaView.far);
  form.flat = form.depth;
  form.ways = mat4x3f(-0.75 * side + 0.6614 * top, -0.25 * side + 0.9682 * top, 0.25 * side + 0.9682 * top, 0.75 * side + 0.6614 * top);
  form.color = mix(l.first, l.last, real);
  form.uv = vec2f(mix(l.span.x, l.span.y, real), 0.5 + 0.5 * across);
  form.thing = l.thing;
  form.at = l.at.xy + gemmaView.corner;
  return form;
}
`;
