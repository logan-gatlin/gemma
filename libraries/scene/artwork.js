import { standard } from "./material.js";

export function materials(objects, source) {
  const programs = [], images = [];
  const index = (list, item) => list.includes(item) ? list.indexOf(item) : list.push(item) - 1;
  let uv = false, alpha = false;
  const styles = objects.map(({ material, uv: coords }, id) => {
    const code = material?.shader?.source ?? source;
    const image = material?.image, opacity = Math.max(0, Math.min(1, material?.tint[3] ?? 1));
    if (image || /\bmeshUV\b/.test(code)) {
      if (!coords?.length) throw Error("Object " + (id + 1) + " needs mesh UVs for its material.");
      uv = true;
    }
    if (image || opacity < 1) alpha = true;
    return {
      roughness: material?.roughness == null ? -1 : Math.max(0.045, Math.min(1, material.roughness)),
      metal: Math.max(0, Math.min(1, material?.metal ?? 0)),
      blend: material?.alpha === "Blend",
      environment: material?.environment ? index(images, material.environment) + 1 : 0,
      shader: index(programs, code), image: image ? index(images, image) + 1 : 0, opacity };
  });
  if (images.length > 16) throw Error("Render supports up to 16 distinct material images per scene.");
  if (!programs.length) programs.push(source);
  const physical = styles.some(s => s.roughness >= 0), blend = styles.some(s => s.blend);
  const basic = !alpha && !physical && !blend && programs.every(code => code === standard);
  return { styles, programs, images, basic, uv, alpha, physical, blend, linear: objects.some(o => o.material) };
}

export function shaders(programs) {
  if (programs.length === 1) return programs[0];
  const unique = programs.map((code, id) => {
    const declarations = /\b(?:fn|const|override|alias|struct|var(?:\s*<[^>]+>)?)\s+(\w+)/g;
    const names = new Set();
    let braces = 0;
    for (const [token, name] of code.matchAll(new RegExp(declarations.source + "|[{}]|//[^\\n]*|/\\*[\\s\\S]*?\\*/", "g"))) {
      if (token === "{") braces++;
      else if (token === "}") braces--;
      else if (name && !braces) names.add(name);
    }
    return code.replace(/\b\w+\b/g, word => names.has(word) ? "material" + id + "_" + word : word);
  });
  return unique.join("\n") + `
fn selectShader(id: u32, s: Surface) -> vec3f {
  switch id {
    ${programs.map((_, i) => `case ${i}u: { return material${i}_shade(s); }`).join("\n    ")}
    default: { return s.lit; }
  }
}`;
}

export function coordinates(data, b, uv, start, points, o, sx, sy, cx, cy, perspective) {
  for (let k = 0; k < 3; k++) {
    const p = o + ((k + 1) % 3) * 5, q = o + ((k + 2) % 3) * 5;
    const px = points[p], py = points[p + 1], pd = perspective ? points[p + 2] : 1;
    const qx = points[q], qy = points[q + 1], qd = perspective ? points[q + 2] : 1;
    const x = (py * qd - pd * qy) / sx, y = (px * qd - pd * qx) / sy;
    const rest = px * qy - py * qx - x * cx - y * cy;
    for (let j = 0; j < 3; j++) {
      const c = j === 2 ? 1 : uv[start + k * 2 + j], at = b + j * 4;
      data[at] += x * c;
      data[at + 1] += y * c;
      data[at + 2] += rest * c;
    }
  }
}

export function artwork({ images, uv }, first) {
  const bindings = images.map((_, i) => `@group(0) @binding(${first + i}) var art${i}: texture_2d<f32>;`);
  return `${bindings.join("\n")}
fn coordinates(t: Triangle, p: vec3f) -> vec2f {
  ${uv ? `let w = dot(t.w, p);
  return select(vec2f(0), vec2f(dot(t.u, p), dot(t.v, p)) / w, abs(w) > 1e-20);` : "return vec2f(0);"}
}
fn artwork(t: Triangle, p: vec3f) -> vec4f {
  ${images.length ? `let uv = coordinates(t, p);
  let at = vec2f(uv.x, 1.0 - uv.y);
  switch u32(t.style) % 32u {
    ${images.map((_, i) => `case ${i + 1}u: {
      let size = vec2f(textureDimensions(art${i}));
      let dx = (coordinates(t, p + vec3f(1,0,0)) - uv) * size;
      let dy = (coordinates(t, p + vec3f(0,1,0)) - uv) * size;
      let lod = max(0.0, 0.5 * log2(max(dot(dx,dx), dot(dy,dy))));
      let c = textureSampleLevel(art${i}, artSampler, at, lod);
      return vec4f(c.rgb / max(1e-6, c.a), c.a * t.opacity);
    }`).join("\n    ")}
    default: {}
  }` : ""}
  return vec4f(1,1,1,t.opacity);
}`;
}
