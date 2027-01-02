import { byte, clean, face, inPlace, linearSize, painted, png, textured, verticesOf, type Beside, type Snapshot } from "./model-output.ts";

export function writeStl({ parts, warnings }: Snapshot) {
  const count = linearSize(parts) / 3, bytes = Buffer.alloc(84 + 50 * count);
  bytes.write("Gemma");
  bytes.writeUInt32LE(count, 80);
  let at = 84;
  for (const part of parts) {
    const { position } = inPlace(part);
    for (let i = 0; i < position.length; i += 9) {
      for (const n of face(position, i)) at = bytes.writeFloatLE(n, at);
      for (let k = i; k < i + 9; k++) at = bytes.writeFloatLE(position[k], at);
      at += 2;
    }
  }
  warnings.add("STL saves only the triangles, in Gemma units.");
  return bytes;
}

export function writePly({ parts, warnings }: Snapshot) {
  const count = linearSize(parts), color = parts.some(painted), uv = parts.some(part => part.uv);
  const header = Buffer.from(["ply", "format binary_little_endian 1.0", "element vertex " + count,
    ...["x", "y", "z", "nx", "ny", "nz", ...uv ? ["s", "t"] : []].map(name => "property float " + name),
    ...color ? ["red", "green", "blue", "alpha"].map(name => "property uchar " + name) : [],
    "element face " + count / 3, "property list uchar int vertex_indices", "end_header", ""].join("\n"));
  const bytes = Buffer.alloc(header.length + count * (24 + Number(uv) * 8 + Number(color) * 4) + count / 3 * 13);
  bytes.set(header);
  let at = header.length;
  for (const part of parts) {
    const model = inPlace(part), { position, normal } = model, tint = color && model.color();
    for (let i = 0; i < verticesOf(part); i++) {
      for (let k = 0; k < 3; k++) at = bytes.writeFloatLE(position[3 * i + k] / 100, at);
      for (let k = 0; k < 3; k++) at = bytes.writeFloatLE(normal[3 * i + k], at);
      if (uv) for (let k = 0; k < 2; k++) at = bytes.writeFloatLE(model.uv?.[2 * i + k] ?? 0, at);
      if (tint) for (let k = 0; k < 4; k++) bytes[at++] = byte(tint[4 * i + k]);
    }
  }
  for (let i = 0; i < count; i++) {
    if (i % 3 === 0) bytes[at++] = 3;
    at = bytes.writeInt32LE(i, at);
  }
  if (parts.length > 1 || parts.some(part => textured(part) || part.material.metal !== 0 || part.material.roughness !== 1))
    warnings.add("PLY combines parts and keeps vertex colors in place of materials.");
  return bytes;
}

export function writeObj({ parts, warnings }: Snapshot, beside: Beside) {
  const lines: string[] = [], looks: string[] = [], painted = parts.some(part => part.color);
  let vertex = 1, texture = 1;
  for (const [id, part] of parts.entries()) {
    const model = inPlace(part), { position, normal, uv } = model, color = painted && model.color(false);
    const { tint: [r, g, b, a], roughness, metal, image, normalMap } = part.material, look = "Surface_" + (id + 1);
    looks.push("newmtl " + look, "Kd " + [r, g, b].join(" "), "d " + a);
    for (const [word, value] of [["Kd", image], ["norm", normalMap], ["Pr", roughness], ["Pm", metal]] as const) {
      if (typeof value === "number") looks.push(word + " " + value);
      else if (value) looks.push((word === "norm" ? word : "map_" + word) + " " + beside("png", png(value)));
    }
    lines.push("o " + clean(part.name), "usemtl " + look);
    for (let i = 0; i < verticesOf(part); i++) {
      const rgb = color ? " " + color.subarray(4 * i, 4 * i + 3).join(" ") : "";
      if (color && color[4 * i + 3] !== 1) warnings.add("OBJ leaves out vertex transparency.");
      lines.push("v " + [position[3 * i] / 100, position[3 * i + 1] / 100, position[3 * i + 2] / 100].join(" ") + rgb);
      if (uv) lines.push("vt " + uv[2 * i] + " " + uv[2 * i + 1]);
      lines.push("vn " + normal.subarray(3 * i, 3 * i + 3).join(" "));
    }
    for (let i = 0; i < verticesOf(part); i += 3) {
      lines.push("f " + [0, 1, 2].map(k => [vertex + k, uv ? texture + k : "", vertex + k].join("/")).join(" "));
      vertex += 3;
      if (uv) texture += 3;
    }
  }
  return "mtllib " + beside("mtl", looks.join("\n") + "\n") + "\n" + lines.join("\n") + "\n";
}

export function writeOff({ parts, warnings }: Snapshot) {
  const count = linearSize(parts), lines = ["OFF", [count, count / 3, 0].join(" ")];
  for (const part of parts) {
    const { position } = inPlace(part);
    for (let i = 0; i < position.length; i += 3) lines.push([position[i] / 100, position[i + 1] / 100, position[i + 2] / 100].join(" "));
  }
  for (let i = 0; i < count; i += 3) lines.push([3, i, i + 1, i + 2].join(" "));
  warnings.add("OFF saves only the triangles.");
  return lines.join("\n") + "\n";
}

export function writeVrml({ parts, warnings }: Snapshot, beside: Beside, xml: boolean) {
  const lines = [xml ? '<?xml version="1.0" encoding="UTF-8"?><X3D profile="Interchange" version="3.3"><Scene>' : "#VRML V2.0 utf8"];
  for (const [id, part] of parts.entries()) {
    const { position, normal, uv, color } = inPlace(part), { tint, image } = part.material;
    const points = position.map(n => n / 100).join(" "), names = "Part" + id + "_" + part.name.replace(/[^A-Za-z0-9_]/g, "_");
    const indices = Array.from({ length: verticesOf(part) / 3 }, (_, i) => [i * 3, i * 3 + 1, i * 3 + 2, -1].join(" ")).join(" ");
    const tex = image && uv ? beside("png", png(image)) : undefined;
    const diffuse = tint.slice(0, 3).join(" "), transparency = 1 - tint[3];
    const rgb = part.color && color(false);
    if (xml) {
      lines.push(`<Shape DEF="${names}"><Appearance><Material diffuseColor="${diffuse}" transparency="${transparency}"/>`);
      if (tex) lines.push(`<ImageTexture url="${tex}"/>`);
      lines.push(`</Appearance><IndexedFaceSet coordIndex="${indices}" solid="false"><Coordinate point="${points}"/><Normal vector="${normal.join(" ")}"/>`);
      if (uv) lines.push(`<TextureCoordinate point="${uv.join(" ")}"/>`);
      if (rgb) lines.push(`<ColorRGBA color="${rgb.join(" ")}"/>`);
      lines.push("</IndexedFaceSet></Shape>");
    } else {
      lines.push(`DEF ${names} Shape { appearance Appearance { material Material { diffuseColor ${diffuse} transparency ${transparency} }`);
      if (tex) lines.push(`texture ImageTexture { url [ "${tex}" ] }`);
      lines.push(`} geometry IndexedFaceSet { solid FALSE coordIndex [ ${indices} ] coord Coordinate { point [ ${points} ] } normal Normal { vector [ ${normal.join(" ")} ] }`);
      if (uv) lines.push(`texCoord TextureCoordinate { point [ ${uv.join(" ")} ] }`);
      if (rgb && rgb.some((n, i) => i % 4 === 3 && n < 1)) warnings.add("VRML leaves out vertex transparency.");
      if (rgb) lines.push(`color Color { color [ ${rgb.filter((_, i) => i % 4 !== 3).join(" ")} ] }`);
      lines.push("} }");
    }
  }
  if (xml) lines.push("</Scene></X3D>");
  warnings.add("The material keeps its color and picture but loses surface detail.");
  return lines.join("\n") + "\n";
}
