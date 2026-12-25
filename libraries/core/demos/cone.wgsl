name Cone;
input tall: f32 = 100;

fn place(v: Vertex) -> vec3f {
  let share = saturate(v.position.y / tall + 0.5);
  let way = v.position.xz / max(length(v.position.xz), 0.001);
  let wide = 0.4 * tall * (1 - share);
  return vec3f(way.x * wide, v.position.y, way.y * wide);
}
