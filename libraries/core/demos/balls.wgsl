name Balls;

fn lit(c: vec3f, p: vec2f, at: vec2f, r: f32, color: vec3f) -> vec3f {
  let q = (p - at) / r;
  let far = dot(q, q);
  if (far > 1.1) { return c; }
  let n = vec3f(q.x, -q.y, sqrt(max(1 - far, 0)));
  let light = saturate(dot(n, normalize(vec3f(-0.6, 0.7, 0.55))));
  var shade = mix(color * 0.12, color, smoothstep(0, 0.75, light));
  shade = mix(shade, white, smoothstep(0.86, 1, light));
  return mix(c, shade, edge(length(p - at) - r));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(peach, cream, saturate(p.y / 430));
  c = mix(c, mix(pale, white, saturate((p.y - 430) / 300)), edge(430 - p.y));
  let shadow = array<vec3f, 3>(vec3f(390, 590, 250), vec3f(830, 610, 170), vec3f(660, 520, 120));
  for (var i = 0; i < 3; i++) { c = mix(c, deep, 0.75 * smoothstep(1, 0.3, length((p - shadow[i].xy) / vec2f(1, 0.2)) / shadow[i].z)); }
  c = lit(c, p, vec2f(630, 400), 116, yellow);
  c = lit(c, p, vec2f(330, 330), 250, coral);
  c = lit(c, p, vec2f(790, 470), 136, blue);
  return toLight(vec4f(c, 1));
}
