import { internal, plugged, sentence } from "@gemma/core/internal.ts";
import { all, type Picture, type Several, type Text } from "@gemma/core";
import { field, plate, readout, screen } from "@gemma/ui";
import { foresee } from "./foresee.ts";
import { isPicture } from "./pass.ts";
import { controls, withParameters } from "./program.ts";
import { codeOf, diagnose, running, program, rows, shaded, sourceOptions, type Inputs as Uniforms } from "./shading.ts";
import { extent, pixels, type Dimensions } from "./size.ts";

const start = `input image: texture, "The texture to work on.";
fn draw(at: vec2f) -> vec4f {
  return look(image, at);
}`;

type Row = {
  /** The texture named image, or the first texture if none has that name. */
  image?: Picture | null;
  /** Values for the remaining inputs, in declaration order. */
  parameters: Several<unknown>;
  /** The width and height of the new picture, in pixels, or a picture to take them from. */
  size: Dimensions | Picture | null;
};

type Result = {
  /** The texture that the code makes. */
  image: Picture | null;
  /** Additional pictures in the order of the output lines. */
  extras: Several<Picture | null>;
};

export default class Shader {
  static meta = {
    name: "Shader",
    description: "Make or change a texture with WGSL code. Its input lines become ports and controls",
    tags: ["wgsl", "gpu", "code", "program", "effect", "filter", "post", "generator", "raymarching", "image pass", "frame pass", "glsl", "pixel"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="1.5" y="2.5" width="15" height="13" rx="2"/><path d="M6.5 6.5 4 9l2.5 2.5M11.5 6.5 14 9l-2.5 2.5M9.8 5.5l-1.6 7"/>
    </svg>`,
  };
  static [internal] = {
    compileWGSL: (text: string) => diagnose(text, codeOf),
    rows,
    portWords({ source }: Shader) {
      const { image, outputs } = program(source);
      return {
        inputs: image?.words ? { image: image.words } : {},
        outputs: Object.fromEntries(outputs.flatMap(({ words }, i) => words ? [["extras" + i, words]] : [])),
      };
    },
  };
  source: Text<"wgsl"> = start;
  size: Dimensions = [1920, 1080];
  resize = false;

  execute(rows: readonly Row[]): Result[] {
    const { source } = this, made = running(source, codeOf);
    foresee(() => [codeOf(made)]);
    return rows.map(({ image, size, parameters }, index) => {
      const result = withParameters(made, parameters, index, values => {
        const given = { ...values, ...made.image && { [made.image.name]: image } };
        const own = plugged("size") || this.resize || !made.textures.some(({ name }) => isPicture(given[name]));
        return shaded(source, { ...given, size: own ? pixels(size) : undefined } as Uniforms);
      });
      return { image: result?.image ?? null, extras: made.outputs.map(({ name }) => result?.[name] ?? null) };
    });
  }

  display({ image, parameters }: Row) {
    const { source, resize } = this, { outputs: results, index } = all<Shader>(), now = results[index];
    const { inputs, outputs, textures, key } = program(source), [lead] = inputs, main = lead?.type === "texture" ? lead.name : undefined;
    const first = textures.length && (isPicture(image) || parameters?.some(isPicture));
    const preview = screen(now?.image ?? null, { width: 266, height: 154 }).ports({ output: "image" });
    if (main) preview.ports({ input: key(lead), label: sentence(main) });
    const card = plate(
      preview,
      ...controls(inputs, main, key),
      ...outputs.map(({ name }, i) => readout(extent(now?.extras[i]), { color: "cable" }).ports({ output: "extras" + i, label: sentence(name) })),
      textures.some(entry => plugged(key(entry))) && !plugged("size") && field("resize", { label: "", names: ["Image size", "Own size"] }).ports({ input: "size" }),
      (resize || !first || plugged("size")) && field("size"),
      field("source", sourceOptions),
    );
    return textures.length ? card : card.hide("image");
  }
}
