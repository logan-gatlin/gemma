import { face } from "./faces.js";
import { ask } from "./kit.js";
import { signatureOf } from "./engine.js";
import { verified } from "./verify.js";
import { at, text } from "./kinds.js";

const props = text(at("website/make/props.ts"));
const piece = code => /^return /m.test(code) ? `(() => { ${code} })()` : code;
const pen = (code, glass) => `canvas(96, 56, p => { ${glass ? 'p.rect(0, 0, 96, 56, "glass");' : ""} ${code} })`;
const stages = {
  part: piece, piece, glass: code => pen(code, true), metal: code => pen(code, false),
  draw: code => `gp.canvas(({ draw, width, height }) => { ${code} }, { width: 96, height: 56 }).size(96, 56)`,
};
export const staged = block => block.type === "fence" && Object.hasOwn(stages, block.path ?? "");

const stage = part => `import { gp } from "@gemma/core";
import { plate, column, row, title, icon, ring, field, canvas, screen, readout, knob, fader, wheel, piano, moved, travel, steady, words, roundUp } from "@gemma/ui";
import Props from "./props.ts";
export default class Example extends Props { display() { return ${part}; } }`;

const preview = (file, output, access) => `import Node from "${file}";
import { gp } from "@gemma/core";
import { screen } from "@gemma/ui";
export default class Preview extends Node {
  display(_, result) {
    const value = result?.${access};
    if (value == null) throw "No picture at output " + ${JSON.stringify(output)};
    const { width, height } = value;
    if (!width || !height) return screen(value);
    const fit = Math.min(1, 400 / Math.max(width, height));
    return gp.image(value, { width: Math.max(1, Math.round(width * fit)), height: Math.max(1, Math.round(height * fit)) });
  }
}`;

const shaders = { draw: "@gemma/graphics#shader", place: "@gemma/scene#deform", shade: "@gemma/scene#surface-shader", push: "@gemma/scene#force", meet: "@gemma/scene#force" };
export const sourceOf = block => (block.rows?.map(row => row.code) ?? block.body).join("\n");
export const languageOf = block => block.kind === "plan" ? block.path : block.kind;

export async function checkExample(block, slug) {
  const language = languageOf(block);
  if (language === "json") {
    const code = sourceOf(block), value = JSON.parse(code);
    if (slug === "shots_and_demos") ask("shots", code);
    else if (value.nodes) ask("sheet", code, value.main ? "setup" : "project");
  } else if (["js", "ts", "wgsl"].includes(language)) {
    await example(block, staged(block) ? {} : { at: 0.04 }, true);
  } else return false;
  return true;
}

export async function example(block, state = {}, check = false) {
  const { args = {}, values = {}, inputs = {}, at = 0 } = state, source = sourceOf(block), shader = languageOf(block) === "wgsl";
  const output = state.output ?? (shader && block.drawn ? "image" : undefined), files = {}, signatures = {};
  const extra = shader && /^extras(\d+)$/.exec(output);
  const file = "example." + languageOf(block);
  let kind = shader ? shaders[/\bfn (draw|place|shade|push|meet)\s*\(/.exec(source)?.[1]] : "example";
  if (!kind) throw new Error("No shader entry function");
  if (staged(block)) {
    const data = await verified({ "props.ts": props, [file]: stage(stages[block.path](source)) });
    Object.assign(files, data.files);
    signatures.example = data.signatures.example;
  } else if (!shader) {
    const data = await verified({ [file]: source });
    files[file] = data.files[file];
    signatures.example = data.signatures.example;
  }
  if (output) {
    const access = extra ? `extras[${Number(extra[1])}]` : `[${JSON.stringify(output)}]`;
    files["preview.js"] = preview(shader ? "@gemma/graphics/shader.ts" : "./" + file, output, access);
    signatures.preview = shader ? signatureOf(kind) : signatures.example;
    kind = "preview";
  }
  const config = shader ? { ...values, source } : values;
  const made = await face({ nodes: [{ id: "a", kind, args, config, given: inputs }], files, signatures, time: at, check });
  const { problem, faults = {}, wrong = {}, cards = {}, interfaces, pictures } = made;
  const card = cards.a, spec = interfaces?.a;
  if (spec) for (const [key, names, known] of [["argument", Object.keys(args), spec.config], ["value", Object.keys(values), spec.config], ["input", Object.keys(inputs), spec.inputs], ["output", output && !extra ? [output] : [], spec.outputs]]) {
    for (const name of names) if (!Object.hasOwn(known, name) || key !== "output" && (spec.stray?.includes(name) || spec.unused?.includes(name))) throw new Error(`No ${key} called “${name}”`);
  }
  const issue = problem ?? Object.values(faults)[0] ?? Object.values(wrong).flatMap(ports => Object.values(ports))[0];
  if (issue || !card) throw new Error(issue?.message ?? issue ?? "No face");
  if (shader && output && !Object.keys(pictures).length) throw new Error("No picture at output " + output);
  return { ...card, pictures };
}
