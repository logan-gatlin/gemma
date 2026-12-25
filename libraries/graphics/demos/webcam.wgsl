name Webcam;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = peach;
  c = over(c, navy, pill(p, vec2f(510, 560), vec2f(1040, 640), 13));
  c = over(c, blue, box(p, vec2f(440, 470), vec2f(580, 610), 20));
  c = over(c, navy, box(p, vec2f(330, 580), vec2f(690, 630), 25));
  c = over(c, navy, ball(p, vec2f(510, 280), 226));
  c = over(c, blue, ball(p, vec2f(510, 280), 164));
  c = over(c, ink, ball(p, vec2f(510, 280), 120));
  c = over(c, deep, ball(p, vec2f(510, 280), 76));
  c = over(c, white, ball(p, vec2f(466, 232), 28));
  c = over(c, pale, ball(p, vec2f(556, 330), 13));
  c = over(c, coral, ball(p, vec2f(510, 84), 15));
  return toLight(vec4f(c, 1));
}
