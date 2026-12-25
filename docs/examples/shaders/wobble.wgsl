name Wobble;
input image: picture, "The picture to bend.";
input strength: f32 = 40, 0 to 200 px, "How far the picture is pushed to the side.";
input time: f32, "The seconds, for example from the node Clock.";

fn draw(at: vec2f) -> vec4f {
  let push = strength * sin(at.y / 60.0 + 3.0 * time);
  return look(image, at + vec2f(push, 0.0));
}
