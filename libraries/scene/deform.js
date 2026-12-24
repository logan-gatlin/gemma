import { createMesh, input, instruments, number, plural, readBuffer, string, ui } from "@gemma/core";
import { geometry } from "./shapes.js";
import { compute } from "@gemma/graphics/pass.js";
import { reading } from "./rows.js";

const initial = `fn place(v: Vertex, amount: f32) -> Vertex {
  var result = v;
  let x = v.position.x * 3.141593;
  result.position.z += amount * sin(x);
  result.normal.x -= v.normal.z * amount * 3.141593 * cos(x);
  return result;
}`;
const suffix = `
struct Vertex { position: vec3f, normal: vec3f, uv: vec2f, face: u32 }
struct Parameters { amount: f32, count: f32 }
@group(0) @binding(0) var<storage, read> params: Parameters;
@group(0) @binding(1) var<storage, read> attributes: array<f32>;
@group(0) @binding(2) var vertices: texture_storage_2d<r32float, write>;
fn triple(i: u32) -> vec3f { return vec3f(attributes[i], attributes[i+1], attributes[i+2]); }
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let width = textureDimensions(vertices).x;
  let i = id.y * width + id.x;
  if (id.x >= width || i >= u32(params.count)) { return; }
  let a = i * 9u;
  let v = place(Vertex(triple(a), triple(a+3), vec2f(attributes[a+6],attributes[a+7]), u32(attributes[a+8])), params.amount);
  let normal = v.normal / max(length(v.normal), 1e-20);
  let pixel = vec2u(id.x, 6u * id.y);
  for (var k = 0u; k < 3; k++) {
    textureStore(vertices, pixel + vec2u(0, k), vec4f(v.position[k]));
    textureStore(vertices, pixel + vec2u(0, k + 3u), vec4f(normal[k]));
  }
}`;

const streams = new WeakMap();
function stream(mesh) {
  if (streams.has(mesh)) return streams.get(mesh);
  const packed = new Float32Array(9 * mesh.vertices);
  const position = readBuffer(mesh, "position"), normal = readBuffer(mesh, "normal");
  const uv = mesh.mesh.uv?.length === 2 && readBuffer(mesh, "uv");
  const face = mesh.mesh.face === "number" && readBuffer(mesh, "face");
  for (let i = 0; i < mesh.vertices; i++) {
    for (let k = 0; k < 3; k++) {
      packed[i * 9 + k] = position[i * 3 + k];
      packed[i * 9 + 3 + k] = normal[i * 3 + k];
    }
    if (uv) {
      packed[i * 9 + 6] = uv[i * 2];
      packed[i * 9 + 7] = uv[i * 2 + 1];
    }
    if (face) packed[i * 9 + 8] = face[i];
  }
  streams.set(mesh, packed);
  return packed;
}

function deform(mesh, source, amount) {
  const count = mesh.vertices, width = Math.min(count, 4096);
  if (count > 3_700_000) throw "The mesh has too many points. The limit is 3.7 million.";
  const { vertices } = compute({ width, height: 6 * Math.ceil(count / width), targets: { vertices: "r32f" },
    code: source + suffix, buffers: [new Float32Array([amount, count]), stream(mesh)] });
  const values = readBuffer(vertices, "r32f"), position = new Float32Array(3 * count), normal = new Float32Array(3 * count);
  for (let i = 0; i < count; i++) {
    const at = Math.floor(i / width) * 6 * width + i % width;
    for (let k = 0; k < 3; k++) {
      position[3 * i + k] = values[at + k * width];
      normal[3 * i + k] = values[at + (k + 3) * width];
    }
  }
  const columns = { position, normal };
  for (const name of Object.keys(mesh.mesh)) if (!(name in columns)) columns[name] = readBuffer(mesh, name);
  return columns;
}

export default {
  name: "Deform",
  description: "Move the points of a mesh with WGSL code",
  tags: ["place", "vertex", "shader", "bend", "mesh", "displacement", "wgsl"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <path d="M2 3Q8 11 16 3V15Q8 7 2 15ZM2 9H16M9 6V12"/>
  </svg>`,
  inputs: { mesh: geometry, source: input(string(), initial), amount: input(number(), 0.1) },
  outputs: ({ shapes }) => ({ result: shapes.mesh }),
  labels: { inputs: { source: "WGSL code" } },
  pixels: false,
  execute({ inputs: { mesh, source, amount } }) {
    if (!mesh || source == null || amount == null) return null;
    return { result: mesh.vertices ? createMesh(mesh.mesh, () => deform(mesh, source, amount), mesh.vertices, mesh.faces) : mesh };
  },
  display(context) {
    const { value: mesh } = context.ports.mesh;
    return [
      ui.ports(reading(mesh ? plural(mesh.vertices / 3, "triangle") : "—", !!mesh), { input: "mesh", output: "result" }),
      instruments.program(context, "source", { suffix, hint: "Expected fn place(v: Vertex, amount: f32) -> Vertex" }),
      instruments.scaleField(context, "amount", { width: 264, step: 0.01, pitch: 0.1 }),
    ];
  },
};
