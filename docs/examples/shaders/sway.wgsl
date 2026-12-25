name Sway;
input amount: f32 = 30, 0 to 100, "How far the points move up and down.";
input time: f32, "The seconds, for example from the node Clock.";

fn place(v: Vertex) -> vec3f {
  let up = amount * sin(v.position.x / 40.0 + 2.0 * time);
  return v.position + vec3f(0.0, up, 0.0);
}
