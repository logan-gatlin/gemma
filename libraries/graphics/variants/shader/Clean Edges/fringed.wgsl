name Fringed;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = p - vec2f(510, 350);
  let slice = 6.2831853 / 5;
  let turned = atan2(q.x, -q.y);
  let a = abs(turned - slice * round(turned / slice));
  let s = length(q) * vec2f(sin(a), cos(a));
  let far = wedge(s, vec2f(0, 330), vec2f(100, 138), vec2f(-100, 138)) ;
  let star = min(far, max(length(q) - 172, -1e3)) - 26;
  let cover = saturate(0.5 - star / 30);
  let c = mix(vec3f(0.35, 0.9, 0.3), coral, smoothstep(2, -26, star));
  return toLight(vec4f(c, 1)) * cover;
}
