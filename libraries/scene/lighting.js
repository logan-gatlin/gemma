export function physical(images) {
  return `
fn reflection(t: Triangle, v: vec3f, n: vec3f, color: vec3f) -> vec3f {
  let ray = reflect(-v, n);
  let st = vec2f(0.5 + atan2(ray.x, ray.z) / 6.2831853, acos(clamp(ray.y,-1.0,1.0)) / 3.14159265);
  let f0 = mix(vec3f(0.04), color, t.metal);
  let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
  switch u32(t.environment) {
    ${images.map((_, i) => `case ${i + 1}u: {
      let lod = t.roughness * f32(textureNumLevels(art${i}) - 1u);
      let sky = lightOf(textureSampleLevel(art${i}, artSampler, st, lod));
      return fresnel * sky.rgb * sky.a;
    }`).join("\n")}
    default: { return vec3f(0); }
  }
}
fn brdf(t: Triangle, n: vec3f, l: vec3f, v: vec3f, color: vec3f) -> vec3f {
  let nl = clamp(dot(n,l), 0.0, 1.0);
  let nv = clamp(dot(n,v), 0.0001, 1.0);
  if (nl <= 0.0) { return vec3f(0); }
  let h = normalize(l + v);
  let nh = clamp(dot(n,h), 0.0, 1.0);
  let vh = clamp(dot(v,h), 0.0, 1.0);
  let a = t.roughness * t.roughness;
  let d = nh * nh * (a*a - 1.0) + 1.0;
  let distribution = a*a / (d * d);
  let k = (t.roughness + 1.0) * (t.roughness + 1.0) / 8.0;
  let geometry = nl / mix(nl, 1.0, k) * nv / mix(nv, 1.0, k);
  let f0 = mix(vec3f(0.04), color, t.metal);
  let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
  let diffuse = (1.0 - f) * color * (1.0 - t.metal);
  return diffuse * nl + distribution * geometry * f / (4.0 * nv);
}`;
}

export const transparency = `
fn over(tile: u32, p: vec2f, corner: vec2f, tap: vec2f, opaque: u32, floorDepth: f32) -> vec4f {
  var result = vec4f(0);
  var before = 3.402823e38;
  var previous = 0u;
  for (var layer = 0; layer < 32; layer++) {
    var best = 0u;
    var distance = -3.402823e38;
    for (var j = lists[tile]; j < lists[tile + 1u]; j++) {
      let spot = tileFaces[j];
      let face = faces[spot.face & 0x3fffffu];
      let t = u32(face.id);
      if (triangles[t].blend == 0.0 || !inside(spot, face.slopes, corner + tap)) { continue; }
      let d = gemmaNear(spot, t, corner) + gemmaStep(t, tap - 0.5);
      if (opaque != 0u && d <= floorDepth) { continue; }
      if (d > before || (d == before && t <= previous)) { continue; }
      if (d > distance || (d == distance && t < best)) {
        best = t;
        distance = d;
      }
    }
    if (best == 0u) { break; }
    before = distance;
    previous = best;
    let art = artwork(triangles[best], vec3f(p,1)).a;
    let a = triangles[best].opacity * select(step(0.5, art), art, triangles[best].blend > 1.0);
    result += (1.0 - result.a) * a * vec4f(paintSurface(best, p, distance), 1.0);
    if (result.a >= 1.0) { return result; }
  }
  if (opaque != 0u) { result += (1.0 - result.a) * vec4f(paintSurface(opaque, p, floorDepth), 1.0); }
  return result;
}`;
