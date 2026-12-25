name Balloon;
input clear: bool = false;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = p - vec2f(510, 262);
  var c = over(pale, white, min(min(pill(p, vec2f(90, 210), vec2f(260, 210), 38), pill(p, vec2f(200, 160), vec2f(230, 160), 44)), min(pill(p, vec2f(780, 440), vec2f(960, 440), 38), pill(p, vec2f(850, 395), vec2f(880, 395), 44))));
  c = over(c, blue, 610 - p.y + 26 * sin(p.x / 120));
  let low = select(length(q), length(vec2f(q.x * (1 + 0.0030 * max(q.y, 0)), q.y * 0.86)), q.y > 0);
  let bag = max(low - 222, q.y - 236);
  let part = q.x / max(sqrt(max(222 * 222 - q.y * q.y * select(1.0, 0.74, q.y > 0), 1)) / select(1.0, 1 + 0.003 * q.y, q.y > 0), 1);
  let stripe = i32(floor(asin(clamp(part, -1, 1)) / 3.14159 * 7 + 3.5));
  let tones = array<vec3f, 7>(coral, yellow, coral, cream, coral, yellow, coral);
  let ropes = min(pill(q, vec2f(-64, 230), vec2f(-40, 316), 4), pill(q, vec2f(64, 230), vec2f(40, 316), 4));
  let basket = box(q, vec2f(-52, 312), vec2f(52, 388), 12);
  let all_ = min(min(bag, ropes), basket);
  c = over(c, navy, ropes);
  c = over(c, navy, basket);
  c = over(c, yellow, box(q, vec2f(-52, 326), vec2f(52, 340), 0));
  c = over(c, tones[clamp(stripe, 0, 6)], bag);
  c = over(c, navy, max(bag, 218 - q.y));
  let whole = toLight(vec4f(c, 1));
  if (!clear) { return whole; }
  return whole * edge(all_);
}
