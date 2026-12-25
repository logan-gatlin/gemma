name Edges and Light;
input image: picture, "The picture to look at.";
output light: gray, "How bright the picture is.";
output edges: gray, "Where it changes from dark to bright.";

fn bright(at: vec2f) -> f32 {
  return brightnessOf(look(image, at));
}

fn draw(at: vec2f) -> vec4f {
  light = bright(at);
  let right = bright(at + vec2f(2.0, 0.0));
  let below = bright(at + vec2f(0.0, 2.0));
  edges = length(vec2f(right - light, below - light));
  return look(image, at);
}
