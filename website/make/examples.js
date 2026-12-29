import { face } from "./faces.js";
import { at, text } from "./kinds.js";

const props = text(at("website/make/props.js"));
const piece = code => /^return /m.test(code) ? `(() => { ${code} })()` : code;
const pen = (code, glass) => `canvas(96, 56, p => { ${glass ? 'p.rect(0, 0, 96, 56, "glass");' : ""} ${code} })`;
const stages = {
  part: piece, piece, glass: code => pen(code, true), metal: code => pen(code, false),
  draw: code => `gp.canvas(({ draw, width, height }) => { ${code} }, { width: 96, height: 56 }).size(96, 56)`,
};
export const staged = block => block.type === "fence" && Object.hasOwn(stages, block.path ?? "");

const stage = part => `import { gp, number, string, color, boolean, vector } from "@gemma/core";
import { plate, column, row, title, icon, ring, field, canvas, screen, readout, knob, fader, wheel, piano, moved, travel, steady, words, roundUp } from "@gemma/ui";
import props from "./props.js";
export default { ...props, display(given, current) { return ${part}; } };`;

const preview = (file, output) => `import node from "${file}";
import { gp } from "@gemma/core";
import { screen } from "@gemma/ui";
export default {
  ...node,
  display(given, current) {
    const value = current[${JSON.stringify(output)}];
    if (value == null) throw "No picture at output " + ${JSON.stringify(output)};
    if (!value.texture) return screen(value);
    const { width, height } = value.texture, fit = Math.min(1, 400 / Math.max(width, height));
    return gp.image(value, { width: Math.max(1, Math.round(width * fit)), height: Math.max(1, Math.round(height * fit)) });
  },
};`;

const shaders = { draw: "@gemma/graphics#shader", place: "@gemma/scene#deform", shade: "@gemma/scene#surface-shader", push: "@gemma/scene#force", meet: "@gemma/scene#force" };
export const sourceOf = block => (block.rows?.map(row => row.code) ?? block.body).join("\n");
export const languageOf = block => block.kind === "plan" ? block.path : block.kind;

export async function example(block, state = {}, check = false) {
  const { settings = {}, inputs = {}, at = 0 } = state, source = sourceOf(block), shader = languageOf(block) === "wgsl";
  const output = state.output ?? (shader && block.drawn ? "image" : undefined), files = {};
  let kind = shader ? shaders[/\bfn (draw|place|shade|push|meet)\s*\(/.exec(source)?.[1]] : "example";
  if (!kind) throw new Error("No shader entry function");
  if (staged(block)) {
    files["props.js"] = props;
    files["example.js"] = stage(stages[block.path](source));
  } else if (!shader) files["example.js"] = source;
  if (output) {
    files["preview.js"] = preview(shader ? "@gemma/graphics/shader.ts" : "./example.js", output);
    kind = "preview";
  }
  const config = shader ? { ...settings, source } : settings;
  const made = await face({ nodes: [{ id: "a", kind, config, given: inputs }], files, time: at, check });
  const { problem, faults = {}, wrong = {}, cards = {}, interfaces, pictures } = made;
  const card = cards.a, spec = interfaces?.a;
  if (spec) for (const [key, names, known] of [["setting", Object.keys(settings), spec.config], ["input", Object.keys(inputs), spec.inputs], ["output", output ? [output] : [], spec.outputs]]) {
    for (const name of names) if (!Object.hasOwn(known, name) || key !== "output" && (spec.stray?.includes(name) || spec.unused?.includes(name))) throw new Error(`No ${key} called “${name}”`);
  }
  const issue = problem ?? Object.values(faults)[0] ?? card?.error ?? Object.values(wrong).flatMap(ports => Object.values(ports))[0];
  if (issue || !card) throw new Error(issue?.message ?? issue ?? "No face");
  if (shader && output && !Object.keys(pictures).length) throw new Error("No picture at output " + output);
  return { ...card, pictures };
}
