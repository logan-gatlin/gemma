name Bars;
input numbers: array<f32>, "One bar for each number, from 0 to 1.";
input ink: color = #78edcb, "The color of the bars.";

fn draw(at: vec2f) -> vec4f {
  let place = at.x / size.x * f32(numbersCount);
  let i = i32(place);
  if (i >= numbersCount || fract(place) > 0.8) { return vec4f(0.0); }
  let height = numbers[i] * size.y;
  return ink * saturate(at.y - (size.y - height));
}
