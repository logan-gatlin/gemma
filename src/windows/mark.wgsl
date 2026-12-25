struct Place {
  room: vec2f,
  middle: vec2f,
  round: f32,
  lit: f32,
}

@group(0) @binding(0) var<uniform> place: Place;

struct Corner {
  @builtin(position) at: vec4f,
  @location(0) away: vec2f,
}

@vertex fn corner(@builtin(vertex_index) i: u32) -> Corner {
  var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0));
  let away = corners[i] * (place.round + 2.0);
  let at = (place.middle + away) / place.room;
  return Corner(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), away);
}

fn bar(at: vec2f, half: vec2f) -> f32 {
  let past = abs(at) - half;
  return clamp(0.5 - max(past.x, past.y), 0.0, 1.0);
}

@fragment fn paint(corner: Corner) -> @location(0) vec4f {
  let far = length(corner.away);
  let unit = place.round / 47.0;
  let turn = radians(45.0 + 90.0 * place.lit);
  let at = vec2f(cos(turn) * corner.away.x + sin(turn) * corner.away.y, cos(turn) * corner.away.y - sin(turn) * corner.away.x);
  let inner = clamp(place.round - 2.5 * unit - far + 0.5, 0.0, 1.0);
  var color = mix(vec3f(0.969, 0.929, 0.847), vec3f(0.078, 0.086, 0.106), inner);
  color = mix(color, vec3f(1.0, 0.337, 0.22), bar(at, vec2f(3.5, 17.5) * unit));
  color = mix(color, vec3f(0.169, 0.361, 0.941), bar(at, vec2f(17.5, 3.5) * unit));
  return vec4f(color, clamp(place.round - far + 0.5, 0.0, 1.0));
}
