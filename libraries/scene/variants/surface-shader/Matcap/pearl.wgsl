name Pearl;

fn draw(at: vec2f) -> vec4f {
  let q = (at / size - 0.5) * 2;
  let r = length(q);
  var c = mix(blue, navy, smoothstep(-0.9, 0.9, q.y));
  c = mix(c, coral, smoothstep(0.5, 0, length(q - vec2f(0.45, 0.35))));
  c = mix(c, peach, smoothstep(0.7, 0, length(q - vec2f(-0.35, -0.4))));
  c = mix(c, white, smoothstep(0.28, 0.12, length(q - vec2f(-0.35, -0.45))));
  c = mix(c, yellow, 0.8 * smoothstep(0.72, 0.98, r) * smoothstep(-0.2, 0.8, q.x));
  return toLight(vec4f(c, 1));
}
