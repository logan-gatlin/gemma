name Breeze;
input wind: vec3f = 100, 0, 0, "Where the wind goes, and how far in a second.";

fn push(p: Particle) -> vec3f {
  return wind - p.velocity;
}
