name Thirds;
input which: map;
input far: map;
input image: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let place = p.x + 0.25 * (p.y - 340);
  let id = i32(round(look(which, at).r));
  let tones = array<vec3f, 5>(coral, yellow, pale, white, blue);
  let flat_ = select(tones[abs(id) % 5], ink, id < 0);
  let deep_ = look(far, at).r;
  let gray = vec3f(select(0.0, saturate(1.15 - (deep_ - 650) / 900), deep_ > 0));
  var c = mix(ink, paint(look(image, at)), 1);
  c = over(c, mix(ink, white, gray), place - 680);
  c = over(c, flat_, place - 340);
  c = over(c, cream, min(abs(place - 340), abs(place - 680)) - 4);
  return toLight(vec4f(c, 1));
}
