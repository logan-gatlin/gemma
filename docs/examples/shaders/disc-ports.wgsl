name Disc;
input radius: f32 = 400, 0 to 900 px, "How far the disc reaches from its middle.";
input ink: color = #59b0ff, "The color of the disc.";

fn draw(at: vec2f) -> vec4f {
  let far = length(fromMiddle(at));
  let inside = saturate(radius - far);
  return ink * inside;
}
