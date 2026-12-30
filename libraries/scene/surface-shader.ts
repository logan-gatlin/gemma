import { internal } from "@gemma/core/internal.ts";
import { type Several, type Text } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { foresee } from "@gemma/graphics/foresee.ts";
import { ownTextures } from "@gemma/graphics/pass.ts";
import { bindings, controls, feed, withParameters } from "@gemma/graphics/program.ts";
import { diagnose, running, rows as parametersOf, sourceOptions, program } from "./shades.ts";
import { type Shader, standard } from "./shapes.ts";
import { shading } from "./wgsl.ts";

type Row = {
  /** Values in the order of the input lines in the code. */
  parameters: Several<unknown>;
};
type Result = {
  /** The code, for Material or Render. */
  surfaceShader: Shader | null;
};

export default class SurfaceShader {
  static meta = {
    name: "Surface Shader",
    description: "Write WGSL code for the color of a visible surface. Its input lines become ports and controls",
    tags: ["material", "emissive", "wgsl", "gpu", "render", "shader", "code"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.5 4.5 1.5 9l4 4.5M12.5 4.5l4 4.5-4 4.5M11 2 7 16"/>
    </svg>`,
  };
  static [internal] = {
    compileWGSL: (text: string) => diagnose(text, shading),
    rows: parametersOf,
  };
  source: Text<"wgsl"> = standard.source;

  execute(rows: readonly Row[]): Result[] {
    const { source } = this, made = running(source, shading);
    foresee(() => [shading(made)]);
    const { most, shared } = ownTextures(), count = made.textures.length + (shared ? made.arrays.length : 0);
    if (count > most) throw `This graphics card takes only ${most} textures${shared ? " and lists" : ""} in a Surface Shader, and this code has ${count}.`;
    return rows.map(({ parameters }, index) => {
      const fed = withParameters(made, parameters, index, values => feed(made, values));
      return { surfaceShader: fed && { source, ...bindings(fed) } };
    });
  }

  display() {
    const { inputs, key } = program(this.source), [first] = inputs, main = first?.type === "texture" ? first.name : undefined;
    return plate(field("source", sourceOptions).width(284).ports({ input: main && key(first), output: "surfaceShader" }), ...controls(inputs, main, key));
  }
}
