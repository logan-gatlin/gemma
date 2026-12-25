name Rim;
input ink: color = #ffb45a, "The color of the rim.";

fn shade(s: Surface) -> vec3f {
  let rim = pow(1.0 - saturate(dot(s.normal, s.toEye)), 3.0);
  return s.lit + ink.rgb * rim;
}
