name File;

fn sheet(p: vec2f, low: vec2f, high: vec2f, fold: f32) -> f32 {
  return max(box(p, low, high, 20), dot(p - vec2f(high.x - fold, low.y), normalize(vec2f(1, -1))));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = pale;
  c = over(c, navy, sheet(p, vec2f(50, 190), vec2f(310, 510), 80));
  c = over(c, coral, max(sheet(p, vec2f(50, 190), vec2f(310, 510), 80), 430 - p.y));
  c = over(c, blue, wedge(p, vec2f(230, 190), vec2f(230, 270), vec2f(310, 270)));
  c = over(c, white, arrow(p, vec2f(335, 340), vec2f(465, 340), 24));
  c = over(c, white, box(p, vec2f(480, 40), vec2f(980, 640), 40));
  return toLight(vec4f(c, 1));
}
