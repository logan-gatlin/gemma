import { triangles } from "./triangles.js";

const damaged = "This file is damaged", empty = "This file holds no triangles";
const text = bytes => new TextDecoder().decode(bytes);
const viewOf = bytes => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);

export function readStl(bytes, name) {
  const view = viewOf(bytes), count = bytes.length >= 84 ? view.getUint32(80, true) : -1;
  if (84 + 50 * count !== bytes.length && /^\s*solid/.test(text(bytes.subarray(0, 100)))) return written(text(bytes), name);
  if (count < 0 || 84 + 50 * count > bytes.length) throw damaged;
  const position = new Float32Array(9 * count);
  for (let i = 0, to = 0; i < count; i++) for (let k = 0; k < 9; k++) position[to++] = view.getFloat32(96 + 50 * i + 4 * k, true);
  return [{ name, geometry: triangles(3 * count, { position: { data: position, width: 3 } }, { unit: 1 }) }];
}

function written(all, name) {
  return all.split(/^\s*endsolid.*$/m).flatMap(solid => {
    const data = Float32Array.from([...solid.matchAll(/vertex\s+(\S+)\s+(\S+)\s+(\S+)/g)].flatMap(([, ...point]) => point.map(Number)));
    return data.length ? [{ name: /^\s*solid[ \t]+(\S.*)$/m.exec(solid)?.[1].trim() ?? name, geometry: triangles(data.length / 3, { position: { data, width: 3 } }, { unit: 1 }) }] : [];
  });
}

const kinds = {
  char: ["getInt8", 1], int8: ["getInt8", 1], uchar: ["getUint8", 1], uint8: ["getUint8", 1], short: ["getInt16", 2], int16: ["getInt16", 2], ushort: ["getUint16", 2], uint16: ["getUint16", 2],
  int: ["getInt32", 4], int32: ["getInt32", 4], uint: ["getUint32", 4], uint32: ["getUint32", 4], float: ["getFloat32", 4], float32: ["getFloat32", 4], double: ["getFloat64", 8], float64: ["getFloat64", 8],
};

export function readPly(bytes, name) {
  const mark = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).indexOf("end_header"), from = bytes.indexOf(10, mark) + 1;
  if (mark < 0 || !from || text(bytes.subarray(0, 3)) !== "ply") throw damaged;
  const elements = [];
  let format;
  for (const line of text(bytes.subarray(0, mark)).split(/\r?\n/)) {
    const [word, a, b, c, d] = line.trim().split(/\s+/);
    if (word === "format") format = a;
    if (word === "element") elements.push({ name: a, count: Number(b), fields: [] });
    if (word === "property") elements.at(-1).fields.push(a === "list" ? { name: d, size: kinds[b], kind: kinds[c] } : { name: b, kind: kinds[a] });
  }
  const view = viewOf(bytes), little = format === "binary_little_endian";
  let at = from, words = 0;
  const all = format === "ascii" ? text(bytes.subarray(from)).trim().split(/\s+/) : null;
  const next = all ? () => Number(all[words++]) : ([read, size]) => {
    at += size;
    return view[read](at - size, little);
  };
  const columns = {}, index = [];
  try {
    for (const { name, count, fields } of elements) {
      if (!fields.every(({ kind }) => kind)) throw damaged;
      const own = name === "vertex" ? fields.map(field => field.size ? null : columns[field.name] = new Float32Array(count)) : [];
      for (let i = 0; i < count; i++) for (let f = 0; f < fields.length; f++) {
        const { name: property, size, kind } = fields[f];
        if (!size) {
          const n = next(kind);
          if (own[f]) own[f][i] = n;
          continue;
        }
        const length = next(size), sides = name === "face" && /^vertex_ind/.test(property);
        for (let k = 0, first, last; k < length; k++) {
          const n = next(kind);
          if (!sides) continue;
          if (k > 1) index.push(first, last, n);
          first ??= n;
          last = n;
        }
      }
    }
  } catch { throw damaged; }
  if (!columns.x || !columns.y || !columns.z) throw damaged;
  if (!index.length) throw "This file holds only points, no triangles";
  const put = (...names) => {
    const found = names.map(options => options.map(name => columns[name]).find(Boolean)), width = found.length;
    if (!found.every(Boolean)) return null;
    const data = new Float32Array(width * found[0].length);
    found.forEach((column, k) => column.forEach((n, i) => { data[width * i + k] = n; }));
    return { data, width, index };
  };
  const color = put(["red", "r", "diffuse_red"], ["green", "g", "diffuse_green"], ["blue", "b", "diffuse_blue"], ...columns.alpha ? [["alpha"]] : []);
  const whole = elements.find(({ name }) => name === "vertex").fields.find(({ name }) => /^(diffuse_)?r(ed)?$/.test(name))?.kind[1] === 1 ? 255 : 1;
  if (color) color.data = color.data.map(n => Math.max(0, Math.min(1, n / whole)));
  return [{ name, geometry: triangles(index.length, {
    position: put(["x"], ["y"], ["z"]), normal: put(["nx"], ["ny"], ["nz"]), uv: put(["s", "u", "texture_u"], ["t", "v", "texture_v"]), color,
  }, { smooth: true }) }];
}

const partOf = () => ({ position: [], uv: [], normal: [], groups: [] });

export async function readObj(bytes, name, { fetch, picture, lacks }) {
  const places = [], uvs = [], normals = [], colors = [], parts = new Map(), libraries = [];
  let title = "", look = "", part, group = 0;
  const all = text(bytes).replaceAll("\\\n", " ").replaceAll("\\\r\n", " ");
  const at = (word, count) => word ? word > 0 ? word - 1 : count + Number(word) : -1;
  for (let from = 0, to; from < all.length; from = to + 1) {
    to = all.indexOf("\n", from);
    if (to < 0) to = all.length;
    const line = all.slice(from, to).trim(), words = line.split(/\s+/), [word] = words;
    if (word === "v") {
      for (let k = 1; k < 4; k++) places.push(Number(words[k]));
      if (words.length > 6) for (let k = 4; k < 7; k++) colors[places.length - 7 + k] = Number(words[k]);
    } else if (word === "vt") uvs.push(Number(words[1]), Number(words[2] ?? 0));
    else if (word === "vn") normals.push(Number(words[1]), Number(words[2]), Number(words[3]));
    else if (word === "f") {
      if (!part) {
        const key = title + "\n" + look;
        if (!parts.has(key)) parts.set(key, { title, look, ...partOf() });
        part = parts.get(key);
      }
      const corners = words.slice(1).map(corner => {
        const [p, t, n] = corner.split("/");
        return [at(p, places.length / 3), at(t, uvs.length / 2), at(n, normals.length / 3)];
      });
      for (let k = 2; k < corners.length; k++) for (const [p, t, n] of [corners[0], corners[k - 1], corners[k]]) {
        part.position.push(p);
        part.uv.push(t);
        part.normal.push(n);
        part.groups.push(group);
      }
    } else if (word === "o" || word === "g") title = words.slice(1).join(" "), part = null;
    else if (word === "usemtl") look = line.slice(6).trim(), part = null;
    else if (word === "s") group = Number(words[1]) || 0;
    else if (word === "mtllib") libraries.push(line.slice(6).trim());
  }
  if (!parts.size) throw empty;
  const looks = await looksOf(libraries, { fetch, picture, lacks }), titles = [...parts.values()].map(({ title }) => title);
  const painted = colors.length === places.length && colors.length > 0;
  return [...parts.values()].map(({ title, look, position, uv, normal, groups }) => ({
    name: (title || name) + (titles.filter(other => other === title).length > 1 ? ", " + look : ""),
    geometry: triangles(position.length, {
      position: { data: places, width: 3, index: position },
      ...(!normal.includes(-1) && { normal: { data: normals, width: 3, index: normal } }),
      ...(!uv.includes(-1) && { uv: { data: uvs, width: 2, index: uv } }),
      ...(painted && { color: { data: colors, width: 3, index: position } }),
    }, { smooth: groups.some(Boolean), groups }),
    ...(looks.has(look) && { material: looks.get(look) }),
  }));
}

async function looksOf(libraries, { fetch, picture, lacks }) {
  const looks = new Map(), waits = [];
  for (const library of libraries) {
    let all, look;
    try { all = text(await fetch(library)); } catch (reason) { lacks.add(reason); continue; }
    for (const line of all.split(/\r?\n/)) {
      const [word, ...rest] = line.trim().split(/\s+/), [n] = rest.map(Number);
      if (word === "newmtl") looks.set(rest.join(" "), look = { tint: [1, 1, 1, 1], alpha: "Cutout" });
      if (!look) continue;
      if (word === "Kd") look.tint = [...rest.slice(0, 3).map(n => Math.max(0, Math.min(1, Number(n) || 0))), look.tint[3]];
      if (word === "d" || word === "Tr") look.tint = look.tint.with(3, Math.max(0, Math.min(1, word === "d" ? Number(rest.at(-1)) : 1 - n)));
      if (word === "Pr") look.roughness = n;
      if (word === "Pm") look.metal = n;
      if (word === "map_Kd") {
        const file = line.trim().replace(/^map_Kd\s+/, "").replace(/^(-(o|s|t)(\s+-?[\d.]+)+\s+|-(mm\s+\S+\s+\S+|\w+\s+\S+)\s+)*/, ""), own = look;
        waits.push(picture(file, () => fetch(file)).then(image => { if (image) own.image = image; }));
      }
    }
  }
  await Promise.all(waits);
  return looks;
}
