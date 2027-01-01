import type { Kind, Mesh, Several, Text, Vector3 } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { internal, light, memo, plural } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { about, computeColumns } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { globeStep, needTriangles } from "./recipe.ts";
import { controls, feed, withParameters, language, packed, structOf, type Program } from "@gemma/graphics/program.ts";
import { grainOf, moved, originOf, outOf, sharings, smoothNormals } from "./moved.ts";
import { real, threeOf } from "./on-card.ts";

const initial = `input amount: f32 = 10, -100 to 100, "How far each point is pushed outward.";
fn place(v: Vertex) -> vec3f {
  let push = amount * v.normal;
  return v.position + push;
}`;
const { program, diagnose, running, rows: parametersOf, sourceOptions } = language({
  taken: ["mesh", "place"], hint: "Expected fn place(v: Vertex) -> vec3f", most: { textures: 14, lists: 2 },
  place: i => `@group(0) @binding(${i + 2})`,
  tools: `@group(0) @binding(1) var smoothly: sampler;
fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f {
  let at = vec2f(uv.x, 1 - uv.y);
  let step = gemmaSettings.gemmaMesh.y;
  if (step > 0) {
    let pole = min(uv.y, at.y);
    let cap = min(step, 0.0625);
    let arc = 0.5 * step / max(step, sin(pole * ${Math.PI}));
    let width = mix(1.0, arc, smoothstep(1.5 * cap, 5.0 * cap, pole));
    let taps = ceil(width * f32(textureDimensions(picture).x));
    if (taps > 1) {
      var sum = vec4f(0);
      for (var i = 0.0; i < taps; i += 1.0) {
        let x = select(at.x, 0.5, width == 1.0) + width * ((i + 0.5) / taps - 0.5);
        sum += textureSampleLevel(picture, smoothly, vec2f(x, at.y), 0.0);
      }
      return sum / taps;
    }
  }
  return textureSampleLevel(picture, smoothly, at, 0.0);
}
struct Vertex { position: vec3f, normal: vec3f, out: vec3f, uv: vec2f, face: u32 }`,
  words: [["v.position", "A point of the mesh"], ["v.normal", "The way out of the surface"], ["v.out", "One way for all faces that meet there, so that they stay together"],
    ["v.uv", "Its place on a texture, 0 to 1"], ["v.face", "The number of its face"], ["look(image, v.uv)", "The color of a texture there"]],
});
const wants = memo(({ bare }: Program) => {
  const uv = /\.\s*uv\b/.test(bare);
  return { uv, grain: uv || /\.\s*face\b/.test(bare), out: /\.\s*out\b/.test(bare) };
});
const moving = memo((made: Program) => {
  const { grain, out } = wants(made), names = ["Position", "Normal", ...grain ? ["Grain"] : [], ...out ? ["Out"] : []];
  const first = 2 + made.textures.length + made.arrays.length, triple = (name: string) => threeOf(`gemma${name}`, "a");
  return `${made.code}
${light.wgsl}
${structOf("GemmaSettings", ["gemmaMesh: vec2f", ...made.fields])}
@group(0) @binding(0) var<uniform> gemmaSettings: GemmaSettings;
${names.map((name, i) => `@group(0) @binding(${first + i}) var<storage, read> gemma${name}: array<f32>;`).join("\n")}
@group(0) @binding(${first + names.length}) var<storage, read_write> gemmaMoved: array<f32>;
@group(0) @binding(${first + names.length + 1}) var<storage, read_write> gemmaTurned: array<f32>;
fn gemmaVertex(i: u32) -> Vertex {
  let a = 3u * i;
  let normal = ${triple("Normal")};
  let grain = ${grain ? triple("Grain") : "vec3f()"};
  return Vertex(${triple("Position")}, normal, ${out ? triple("Out") : "normal"}, grain.xy, u32(grain.z));
}
fn gemmaUnit(way: vec3f) -> vec3f { return way / max(length(way), 1e-20); }
${real}
fn gemmaWay(v: Vertex, next: Vertex) -> vec3f {
  let way = next.position - v.position;
  return way - v.normal * dot(way, v.normal);
}
fn gemmaBeside(v: Vertex, next: Vertex, share: f32) -> vec3f {
  return place(Vertex(v.position + share * gemmaWay(v, next), gemmaUnit(mix(v.normal, next.normal, share)), gemmaUnit(mix(v.out, next.out, share)), mix(v.uv, next.uv, share), v.face));
}
fn gemmaSlope(v: Vertex, next: Vertex, here: vec3f) -> vec3f {
  if (gemmaSettings.gemmaMesh.y > 0) {
    let shift = (place(next) - next.position) - (here - v.position);
    return gemmaWay(v, next) + shift;
  }
  return gemmaBeside(v, next, 0.25) - gemmaBeside(v, next, -0.25);
}
@compute @workgroup_size(256)
fn gemmaMove(@builtin(global_invocation_id) id: vec3u) {
  gemmaBegin();
  let i = id.x;
  if (i >= u32(gemmaSettings.gemmaMesh.x)) { return; }
  let v = gemmaVertex(i);
  let a = gemmaVertex(i - i % 3u + (i + 1u) % 3u);
  let b = gemmaVertex(i - i % 3u + (i + 2u) % 3u);
  let place = place(v);
  let position = select(v.position, place, gemmaReal(place));
  let across = cross(gemmaSlope(v, a, position), gemmaSlope(v, b, position)) * select(1.0, -1.0, dot(cross(gemmaWay(v, a), gemmaWay(v, b)), v.normal) < 0);
  let long = length(across);
  let normal = select(v.normal, across / max(long, 1e-30), long > 1e-30 && gemmaReal(across));
  for (var k = 0u; k < 3; k++) {
    gemmaMoved[3u * i + k] = position[k];
    gemmaTurned[3u * i + k] = normal[k];
  }
}`;
});

function deform(mesh: Mesh, made: Program, { numbers, images, lists }: NonNullable<ReturnType<typeof feed>>) {
  const count = about(mesh).vertices, { grain, out, uv } = wants(made), globe = uv ? globeStep(mesh) : 0;
  const normal = columnOf(mesh, "normal"), origin = originOf(mesh);
  const changed = computeColumns({
    code: moving(made), entry: "gemmaMove", groups: Math.ceil(count / 256), numbers: packed(made, numbers, [count, globe, 0, 0]), images, smooth: globe ? "across" : true,
    tables: [...lists, columnOf(mesh, "position"), normal, ...grain ? [grainOf(origin)] : [], ...out ? [globe && origin === mesh ? normal : outOf(mesh)] : []],
    columns: { position: 3 * count, normal: 3 * count },
  });
  return globe ? { position: changed.position, normal: smoothNormals(mesh, changed.position, changed.normal) } : changed;
}

type Geometry = Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3> }>;
type Row<T> = {
  /** The mesh to reshape. */
  mesh: T;
  /** Values in the order of the input lines in the code. */
  parameters: Several<unknown>;
};
type Result<T> = {
  /** The reshaped mesh. */
  result: T;
};

export default class Deform<T extends Geometry> {
  static meta = {
    name: "Deform",
    description: "Move the points of a mesh with WGSL code. Its input lines become ports and controls",
    tags: ["place", "vertex", "vertices", "shader", "mesh", "displacement", "bend", "wgsl", "displace", "bumps", "dents", "ripples", "surface"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
      <path d="M2 3Q8 11 16 3V15Q8 7 2 15ZM2 9H16M9 6V12"/>
    </svg>`,
  };
  static [internal] = {
    compileWGSL: (text: string) => diagnose(text, moving),
    rows: parametersOf,
  };
  source: Text<"wgsl"> = initial;

  execute({ mesh, parameters }: Row<T>): Result<T> | undefined {
    const made = running(this.source, moving), { out, uv } = wants(made);
    foresee(() => [moving(made), ...out || uv && globeStep(mesh) ? sharings : []]);
    const fed = withParameters(made, parameters, values => feed(made, values));
    if (!fed) return;
    needTriangles(mesh);
    return { result: about(mesh).vertices ? moved(mesh, () => deform(mesh, made, fed)) : mesh };
  }

  display({ mesh }: Partial<Row<T>>, result?: Result<T>) {
    const value = result?.result;
    const { inputs, key } = program(this.source);
    const count = mesh && plural(about(mesh).vertices / 3, "triangle");
    const model = canvas(284, 146, p => {
      p.rect(0, 0, 284, 146, "glass");
      if (!value) return p.show(count, 5, 0, 274, 146, { color: "cable" });
      p.show(value, 5, 5, 274, 114);
      p.show(count, 5, 119, 274, 22, { color: "cable", size: 13 });
    });
    return plate(model.ports({ input: "mesh", output: "result" }), field("source", sourceOptions), ...controls(inputs, undefined, key));
  }
}
