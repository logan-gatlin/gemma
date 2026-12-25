name Spotted;

fn shade(s: Surface) -> vec3f {
  let n = normalize(s.normal);
  let p = s.position / 62;
  let cell = fract(p) - 0.5;
  let far = length(cell) - 0.34;
  let on = saturate(0.5 - far / max(fwidth(far), 0.001));
  let light = brightnessOf(vec4f(s.lit, 1)) / max(brightnessOf(vec4f(s.color, 1)), 0.001);
  return mix(s.color, vec3f(1, 0.83, 0.68), on) * light;
}
