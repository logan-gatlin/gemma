name Board;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = peach;
  c = over(c, navy, pill(p, vec2f(-20, 220), vec2f(200, 220), 22));
  c = over(c, blue, box(p, vec2f(190, 90), vec2f(960, 590), 34));
  c = over(c, white, box(p, vec2f(140, 160), vec2f(300, 280), 10));
  for (var i = 0; i < 12; i++) {
    let x = 380 + 46 * f32(i);
    c = over(c, navy, box(p, vec2f(x - 17, 118), vec2f(x + 17, 152), 4));
    c = over(c, yellow, ball(p, vec2f(x, 135), 8));
    c = over(c, navy, box(p, vec2f(x - 17, 528), vec2f(x + 17, 562), 4));
    c = over(c, yellow, ball(p, vec2f(x, 545), 8));
  }
  for (var i = 0; i < 6; i++) {
    let x = 500 + 60 * f32(i);
    c = over(c, pale, box(p, vec2f(x - 13, 236), vec2f(x + 13, 460), 4));
  }
  c = over(c, navy, box(p, vec2f(450, 264), vec2f(850, 432), 14));
  c = over(c, blue, ball(p, vec2f(490, 304), 14));
  c = over(c, pale, box(p, vec2f(240, 380), vec2f(340, 480), 12));
  c = over(c, navy, ball(p, vec2f(290, 430), 32));
  c = over(c, coral, ball(p, vec2f(890, 220), 24));
  c = over(c, yellow, ball(p, vec2f(890, 290), 24));
  return toLight(vec4f(c, 1));
}
