import { parser, pixelShader, type Entry } from "../libraries/graphics/syntax.ts";
import type { NodeSignature } from "../src/signatures.ts";

const parse = parser(pixelShader);
const scalar: Record<string, string> = {
  f32: "number", i32: "number", bool: "boolean", texture: "Picture", gray: "Picture", map: "Picture", color: "Color",
  vec2f: "Vector2", vec3f: "Vector3", vec4f: "Vector4",
};

function control({ name, unit, type, limits }: Entry) {
  const list = /^array<(.+)>$/.exec(type);
  const base = scalar[list?.[1] ?? type];
  if (!base) throw new Error(name + " has an unknown shader type " + type + ".");
  if (list) return "readonly (" + base + " | null)[]";
  const parts = /^vec([234])f$/.exec(type);
  if (base !== "number" && !parts) return base;
  const number = [
    limits ? "Range<" + limits.join(", ") + ">" : "number",
    ...(unit ? ["Unit<" + JSON.stringify(unit) + ">"] : []),
    ...(type === "i32" ? ["Step<1>"] : []),
    ...(!parts && limits && limits[0] < limits[1] ? ["Span<" + limits.join(", ") + ">"] : []),
  ].join(" & ");
  return parts ? "readonly [" + Array(Number(parts[1])).fill(number).join(", ") + "]" : number;
}

export function shaderNode(source: string, description?: string, tags?: string[]) {
  const { fault, title, inputs, settings, outputs } = parse(source);
  if (fault) throw new Error(fault);
  const results = ["image", ...outputs.map(o => o.name)];
  const fields = settings.map(item => "  " + item.name + ": " + control(item) + " = " + JSON.stringify(item.value) + ";");
  const ports = inputs.map(item => "  " + item.name + (settings.includes(item) ? "" : "?") + ": " + control(item) + " | null;");
  const meta = { name: title ?? "Shader", description, tags, accent: "#8fd0c0" };
  const code = `import type { Color, Picture, Range, Span, Step, Unit, Vector2, Vector3, Vector4 } from "@gemma/core";
import type { Dimensions } from "./size.ts";
import { preset } from "./preset.ts";

const { run, display } = preset(${JSON.stringify(source)});
type Input = {
${ports.join("\n")}
  size: Picture | Dimensions | null;
};
type Output = {
${results.map(key => "  " + key + ": Picture | null;").join("\n")}
};

export default class Shader {
  static meta = ${JSON.stringify(meta)};
  size: Dimensions = [1920, 1080];
  resize = false;
${fields.join("\n")}

  execute(rows: readonly Input[]): Output[] {
    return rows.map(row => {
      const made = run(row, this.resize);
      return { ${results.map(key => key + ": made?." + key + " ?? null").join(", ")} };
    });
  }

  display(given: Input) {
    return display(given, this.resize);
  }
}
`;
  function describe(signature: NodeSignature) {
    for (const { name, words } of inputs) if (words) signature.inputs[name].help = words;
    for (const { name, words } of outputs) if (words) signature.outputs[name].help = words;
    signature.inputs.size.help = "The width and height of the new picture, in pixels, or a picture to take them from.";
    signature.outputs.image.help = "The texture that the code makes.";
  }
  return { code, describe };
}
