name Open Folder;
input files: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  c = over(c, mix(yellow, coral, 0.45), min(box(p, vec2f(170, 190), vec2f(850, 590), 36), box(p, vec2f(170, 140), vec2f(450, 300), 36)));
  let count = i32(files);
  for (var i = 0; i < count; i++) {
    let k = f32(i) - 0.5 * f32(count - 1);
    let turn = 0.14 * k;
    let q = mat2x2f(cos(turn), -sin(turn), sin(turn), cos(turn)) * (p - vec2f(510 + 150 * k, 330 + 18 * abs(k)));
    let sheet = box(q, vec2f(-95, -230), vec2f(95, 200), 14);
    c = over(c, navy, sheet - 7);
    c = over(c, white, sheet);
    c = over(c, select(select(coral, blue, i % 3 == 1), pale, i % 3 == 2), box(q, vec2f(-68, -200), vec2f(68, -100), 8));
  }
  let lean = 0.16 * (590 - p.y);
  c = over(c, yellow, box(vec2f(p.x + select(-lean, lean, p.x > 510) * 0.4, p.y), vec2f(130, 360), vec2f(890, 610), 36));
  return toLight(vec4f(c, 1));
}
