@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_: sampler;

struct Corner {
  @builtin(position) at: vec4f,
  @location(0) uv: vec2f,
}

@vertex fn corner(@builtin(vertex_index) i: u32) -> Corner {
  let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Corner(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment fn paint(corner: Corner) -> @location(0) vec4f {
  return vec4f(textureSampleLevel(picture, smooth_, corner.uv, 0.0).rgb, 1.0);
}
