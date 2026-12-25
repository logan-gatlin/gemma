name Bend;
input amount: f32;

fn place(v: Vertex) -> vec3f {
  let turn = radians(amount) * (v.position.y + 210) / 420;
  let r = 420 / max(radians(amount), 0.001);
  return vec3f(r - (r - v.position.x) * cos(turn), (r - v.position.x) * sin(turn) - 210, v.position.z);
}
