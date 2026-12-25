name Snip;
input image: picture;
input shape_: picture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  let v = vec2f(look(shape_, at).a, look(shape_, at + vec2f(7, 0)).a);
  let step = 8.0;
  let up = max(max(look(shape_, at + vec2f(step, 0)).a, look(shape_, at - vec2f(step, 0)).a), max(look(shape_, at + vec2f(0, step)).a, look(shape_, at - vec2f(0, step)).a));
  let turned = atan2(p.y - 400, p.x - 510) / 6.2831853 * 40;
  c = mix(c, white, up * (1 - v.x) * smoothstep(0.24, 0.2, abs(fract(turned) - 0.5)) );
  let spot = vec2f(190, 440);
  let a = vec2f(0.5, -0.87); let b = vec2f(0.87, -0.5);
  c = over(c, navy, min(pill(p, spot - 20 * a, spot + 130 * a, 13), pill(p, spot - 20 * b, spot + 130 * b, 13)));
  c = over(c, coral, min(ring(p, spot - 78 * a, 42, 22), ring(p, spot - 78 * b + vec2f(-14, 6), 42, 22)));
  c = over(c, white, ball(p, spot + 14 * a, 7));
  return toLight(vec4f(c, 1));
}
