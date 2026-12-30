import { gp, type Color, type Kind, type Limits, type Numbers, type Picture, type Table, type Vector2 } from "@gemma/core";
import { array, boolean, color, light, number, shades, texture, vector } from "@gemma/core/internal.ts";
import { boundedColor } from "./stops.ts";
import type { Stored } from "./pass-worker.ts";

type Worth = number | boolean | Numbers | Color;
export type Fed = Worth | readonly Worth[] | Float32Array | Picture;
interface List { readonly item: string; readonly width: number; fill(data: Float32Array, list: ArrayLike<unknown>): number }
interface Sort {
  readonly start?: RegExp; readonly range?: RegExp; readonly example: string; readonly control: Kind<Fed>; readonly means: string; readonly holds: string;
  read?(text: string): Worth; readonly none?: Worth; readonly parts?: readonly string[]; give?(value: unknown): Numbers | null; readonly list?: List;
}
export interface Named { readonly name: string; readonly type: string; readonly words: string | undefined; readonly place: Vector2 }
interface Told { readonly value: Worth | undefined; readonly limits: Vector2 | null; readonly unit: string | undefined }
export interface Entry extends Named, Told { readonly control: Kind; readonly options: Limits & { readonly span?: Vector2 } }
type Results = Table<{ readonly format: Stored; readonly holds: string; readonly room: number; value(name: string): string }>;
export type Help = readonly (readonly [example: string, words: string])[];
interface Tongue {
  readonly taken: readonly string[]; readonly tools: string; readonly begin?: string; readonly results?: Results; readonly most: { readonly textures: number; readonly lists: number };
  place(i: number): string; lacks?(bare: string, inputs: readonly Entry[]): readonly [words: string, at: number] | null;
}
export type Program = ReturnType<typeof read>;
export interface Problem { readonly message: string; readonly place?: Vector2 }
const gap = "[ \\t]*", numeral = "[-+]?(?:[0-9]+\\.?[0-9]*|\\.[0-9]+)", integer = "[-+]?[0-9]+", mostNumbers = 500, room = 24;
const paints = `fn toScreen(color: vec4f) -> vec4f { return vec4f(displayRGB(color.rgb / max(color.a, 1e-5)), color.a); }
fn toLight(color: vec4f) -> vec4f { return vec4f(linearRGB(color.rgb) * color.a, color.a); }`;
export const framed = `var<private> size: vec2f;
fn toPixel(position: vec2f) -> vec2f { return 0.5 * size + vec2f(position.x, -position.y); }
fn fromMiddle(at: vec2f) -> vec2f { return vec2f(at.x - 0.5 * size.x, 0.5 * size.y - at.y); }`;
const first = (one: string) => new RegExp(`^=${gap}(${one})`);
const range = (one: string) => new RegExp(`^(?:${gap},${gap}(?<least>${one})[ \\t]+to[ \\t]+(?<highest>${one}))?(?:${gap}(?<unit>%|°|[A-Za-z]{1,4}))?$`);
const rowOf = (...counts: readonly number[]) => (value: unknown) => {
  const row = value as Numbers | null;
  return counts.includes(row?.length ?? 0) && Array.from(row ?? []).every(Number.isFinite) ? row : null;
};
const one = (value: unknown) => rowOf(1)([value]), inkOf = rowOf(3, 4);
function lit(value: unknown) {
  const ink = inkOf(value);
  if (!ink) return null;
  const [r, g, b, alpha] = boundedColor(ink.length === 3 ? [ink[0], ink[1], ink[2], 1] : ink as Color);
  return [light.linear(r) * alpha, light.linear(g) * alpha, light.linear(b) * alpha, alpha];
}

const vec = (count: number): Sort => ({
  start: first(Array(count).fill(numeral).join(`(?:${gap},${gap}|[ \\t]+)`)), range: range(numeral), example: `vec${count}f = ${Array(count).fill(0).join(", ")}, -1 to 1`, holds: `vec${count}f`,
  control: vector(count), means: `a vector with ${count} numbers`, read: text => text.split(/[\s,]+/).map(Number), none: Array(count).fill(0), parts: ["X", "Y", "Z", "W"].slice(0, count), give: rowOf(count),
});
const singles: Table<Sort> = {
  f32: { start: first(numeral), range: range(numeral), example: "f32 = 1, 0 to 2", holds: "f32", control: number(), means: "a number", read: Number, none: 0, give: one },
  i32: {
    start: first(integer), range: range(integer), example: "i32 = 4, 1 to 12", holds: "i32", control: number(), means: "a whole number of at most 32 bits", read: Number, none: 0,
    give: value => one(typeof value === "number" ? Math.trunc(value) : value),
  },
  bool: {
    start: first("true|false"), example: "bool = true", holds: "bool", control: boolean(), means: "true or false", read: text => text === "true", none: false,
    give: value => typeof value === "boolean" ? [Number(value)] : null,
  },
  vec2f: vec(2), vec3f: vec(3), vec4f: vec(4),
  color: { start: first("#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?"), example: "color = #ff8800", holds: "vec4f", control: color(), means: "a color", read: shades.read, none: [1, 1, 1, 1], give: lit },
  texture: { example: "texture", holds: "texture_2d<f32>", control: texture(), means: "a texture" },
  ...Object.fromEntries(["gray", "map"].map((type): [string, Sort] => [type, { start: first(numeral), example: type + " = 1", holds: "texture_2d<f32>", control: texture(), means: "a texture", read: Number }])),
};
const listOf = (item: string, width: number, put: (data: Float32Array, at: number, item: unknown) => boolean): Sort => ({
  example: `array<${item}>`, holds: `array<${singles[item].holds}>`, control: array(singles[item].control as Kind<Worth>), means: "a list of " + singles[item].means.replace(/^a (\w+)/, "$1s"),
  list: { item, width, fill(data, list) {
    for (let i = 0; i < list.length; i++) {
      const own = list[i];
      if (own === null) data.fill(NaN, width * i, width * i + width);
      else if (!put(data, width * i, own)) return i;
    }
    return -1;
  } },
});
const rows = (count: number, width: number) => listOf(`vec${count}f`, width, (data, at, item) => {
  const row = item as Numbers | undefined;
  if (row?.length !== count) return false;
  for (let k = 0; k < count; k++) {
    const n = row[k];
    if (typeof n !== "number") return false;
    data[at + k] = n;
  }
  return true;
});
const lists = [
  listOf("f32", 1, (data, at, item) => {
    if (typeof item !== "number") return false;
    data[at] = item;
    return true;
  }),
  rows(2, 2), rows(3, 4),
  listOf("color", 4, (data, at, item) => {
    const ink = lit(item);
    if (ink) data.set(ink, at);
    return !!ink;
  }),
];
export const types: Table<Sort> = { ...singles, ...Object.fromEntries(lists.map(list => [list.example, list])) };
const isTexture = ({ type }: { readonly type: string }) => types[type].holds.startsWith("texture"), isList = ({ type }: { readonly type: string }) => !!types[type].list;

const bytes = (text: string) => new TextEncoder().encode(text).length;
const ownNames = (text: string) => [...text.matchAll(/^(?:@.*\) )?(?:fn|struct|var(?:<\w+>)?) (\w+)/gm)].map(([, name]) => name);
const quoted = 'What it does goes to the end, in quotes: input gain: f32, "How bright.";', kept = "Names that begin with gemma are kept for Gemma. Choose another one.";
const declaring = /(?<=^|[;}])[ \t]*(?:name[ \t]+(?<called>[^\s!-/:-@[-`{-~][^;\n]*)|(?<way>input|output)[ \t]+(?<text>[^\s!%&(*-/:->[^|~](?:"[^"\n]*"|[^;"\n])*))(?<end>;?)/gm;

function withoutNotes(code: string) {
  const marks = /"[^"\n]*"|\/\/.*|\/\*/g, ends = /\/\*|\*\//g;
  let plain = "";
  for (let mark = marks.exec(code); mark; mark = marks.exec(code)) {
    if (mark[0].startsWith('"')) continue;
    for (let deep = Number(mark[0] === "/*"); deep;) {
      ends.lastIndex = marks.lastIndex;
      const next = ends.exec(code);
      marks.lastIndex = next ? ends.lastIndex : code.length;
      deep = !next ? 0 : next[0] === "/*" ? deep + 1 : deep - 1;
    }
    plain += code.slice(plain.length, mark.index);
    plain += code.slice(mark.index, marks.lastIndex).replace(/[^\n]/g, " ");
  }
  return plain + code.slice(plain.length);
}

function optionsOf(type: string, { limits, unit }: Told): Entry["options"] {
  const span = limits && limits[1] > limits[0] ? limits : null, percent = unit === "%", single = !types[type].parts;
  const steps: Limits = type === "i32" ? { step: 1 } : percent ? {} : span ? { step: gp.roundUp((span[1] - span[0]) / 200) }
    : type === "f32" ? { step: 0.01 } : {};
  return { ...(limits && { min: limits[0], max: limits[1] }), ...(percent ? { format: "percentage" } : unit && { unit }), ...steps, ...(single && span && { span }) };
}

export function rowFor(type: string, value: unknown, limits: Vector2 | null) {
  const given = types[type].give?.(value), row = given && limits ? given.map(n => Math.max(limits[0], Math.min(limits[1], n))) : given;
  return row && (type !== "i32" || row[0] === (row[0] | 0)) ? row : null;
}

function toldIn(type: string, tail: string): Told | string {
  const { start, range, none, read, parts } = types[type], [head = "", first = ""] = start?.exec(tail) ?? [], odd = "This can't be the first value. ";
  if (tail.startsWith("=") && !head) return start ? odd : `The type ${type} has no first value. `;
  const found = (range ?? /^$/).exec(tail.slice(head.length));
  if (!found) return "";
  const { least, highest, unit } = found.groups ?? {}, ends = [Number(least), Number(highest)], limits: Vector2 | null = least === undefined ? null : [Math.min(...ends), Math.max(...ends)];
  const value = head ? read?.(first) : none, row = range && rowFor(type, value, limits);
  return row === null ? odd : { value: !row ? value : parts ? row : row[0], limits, unit };
}

function read(code: string, { taken, tools, begin = "", results, place, most, lacks }: Tongue) {
  const plain = withoutNotes(code), inputs: Entry[] = [], outputs: Named[] = [], names = new Set(taken);
  let fault = null as string | null, spot: Vector2 | undefined, title: string | undefined, body = "", bare = "";
  const placeOf = (at: number): Vector2 => {
    const lines = code.slice(0, at).split("\n");
    return [lines.length, 1 + [...lines[lines.length - 1]].length];
  };
  function blame(words: string, at: Vector2) {
    if (fault !== null) return;
    spot = at;
    fault = words + "\n" + code.split("\n")[at[0] - 1].trim();
  }
  function nameFault(name: string) {
    if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(name)) return `${name} can't be a name. Take letters, digits and _, with a letter first.`;
    if (/^gemma/i.test(name)) return kept;
    if (names.has(name)) return `The name ${name} is ${taken.includes(name) ? "taken" : "there twice"}. Choose another one.`;
    names.add(name);
    return null;
  }
  function lineFault(way: string, text: string, place: Vector2) {
    const isInput = way === "input", known: Table<unknown> | undefined = isInput ? types : results, usual = isInput ? "input gain: f32" : "output glow: texture";
    if (!known) return "This shader can't have outputs. Remove this line.";
    const [, line, words] = /^([^"]*?)(?:[ \t]*,[ \t]*"([^"]*)")?[ \t]*$/.exec(text) ?? [];
    if (line === undefined) return quoted;
    const [, name, kind, tail] = /^([^:]*?)[ \t]*:[ \t]*(\w+(?:[ \t]*<.*>)?)[ \t]*(.*)$/.exec(line) ?? [], type = kind?.replace(/\s/g, "");
    if (type === undefined) return `Write it like this: ${usual}${isInput ? " = 1, 0 to 2" : ""};`;
    const wrong = !isInput && name === "image" ? "The name image is taken by what draw returns. Choose another one." : nameFault(name);
    if (wrong) return wrong;
    if (!Object.hasOwn(known, type)) return `There is no type ${type} for an ${way}. Choose ${Object.keys(isInput ? singles : known).join(", ")}${isInput ? " or a list such as array<f32>" : ""}.`;
    const right = `Write it like this: ${way} ${name}: ${isInput ? types[type].example : type};`;
    if (!isInput) {
      outputs.push({ name, type, words, place });
      return !tail ? null : tail.startsWith("=") ? "An output has no first value. " + right : right;
    }
    const told = toldIn(type, tail);
    if (typeof told === "string") return told + right;
    inputs.push({ name, type, words, place, ...told, control: types[type].control, get options() { return optionsOf(type, told); } });
    return isList({ type }) ? nameFault(name + "Count") : null;
  }
  for (const found of plain.matchAll(declaring)) {
    const { called, way, text, end } = found.groups ?? {}, at = found.index + found[0].search(/\S/), next = found.index + found[0].length, place = placeOf(at);
    body += code.slice(bare.length, at) + " ".repeat(bytes(code.slice(at, next)));
    bare += plain.slice(bare.length, at) + " ".repeat(next - at);
    const wrong = !end ? plain[next] === '"' ? quoted : "This line needs a ; at its end." : way ? lineFault(way, text, place) : title === undefined ? null : "This shader has a name already. Remove this line.";
    if (wrong) blame(wrong, place);
    title ??= called?.trimEnd();
  }
  body += code.slice(bare.length);
  bare += plain.slice(bare.length);
  const textures = inputs.filter(isTexture), arrays = inputs.filter(isList), bound = [...textures, ...arrays], settings = inputs.filter(input => !bound.includes(input));
  let left = room;
  const beyond = outputs.find(({ type }) => (left -= results?.[type]?.room ?? 0) < 0), own = bare.search(/\bgemma/i), lack = lacks?.(bare, inputs);
  if (textures.length > most.textures) blame(`A shader can take at most ${most.textures} textures.`, textures[most.textures].place);
  if (arrays.length > most.lists) blame(`A shader can take at most ${most.lists} lists.`, arrays[most.lists].place);
  if (settings.length + arrays.length > mostNumbers) blame(`A shader can take at most ${mostNumbers} numbers, colors and lists.`, inputs.filter(input => !isTexture(input))[mostNumbers].place);
  if (beyond) blame(`The outputs take too much room. Besides image they have ${room} bytes for each pixel: a texture or a vec2f takes 8, an f32 takes 4.`, beyond.place);
  if (own >= 0) blame(kept, placeOf(own));
  if (lack) blame(lack[0], placeOf(lack[1]));
  const image = results ? textures.find(entry => entry.name === "image") ?? textures[0] : undefined;
  const key = (entry: Entry) => entry === image ? "image" : entry.name === "parameters" || results && entry.name === "image" ? "_" + entry.name : entry.name;
  const parameters = inputs.filter(entry => entry !== image).map(entry => ({ entry, key: key(entry), local: settings.includes(entry) }));
  const fields = [...settings, ...arrays.map(({ name }) => ({ name: name + "Count", type: "i32" }))];
  const heads = [
    ...settings.map(({ name, type }) => `var<private> ${name}: ${types[type].holds};`), ...outputs.map(({ name, type }) => `var<private> ${name}: ${results?.[type].holds};`),
    ...bound.map((one, i) => `${place(i)} var${isList(one) ? "<storage>" : ""} ${one.name}: ${types[one.type].holds};${isList(one) ? ` var<private> ${one.name}Count: i32;` : ""}`),
  ];
  return {
    title, inputs, outputs, textures, arrays, settings, image, parameters, key, fault, spot, body, bare, declared: [...settings, ...outputs, ...bound],
    code: [...heads, body, tools, `fn gemmaBegin() { ${[begin, ...fields.map(({ name, type }) => `${name} = gemmaSettings.${name}${type === "bool" ? " != 0" : ""};`)].join(" ")} }`].join("\n"),
    fields: fields.map(({ name, type }) => `${name}: ${type === "bool" ? "f32" : types[type].holds}`), integers: fields.flatMap(({ type }, i) => type === "i32" ? i : []),
    also: Object.fromEntries(results ? outputs.map(({ name, type }) => [name, { format: results[type].format, value: results[type].value(name) }]) : []),
  };
}

export type Language = Omit<Tongue, "most"> & Partial<Pick<Tongue, "most">> & { readonly hint: string; readonly words: Help };

export function parser(tongue: Language) {
  const known = new Map<string, Program>(), tools = tongue.tools + "\n" + paints, taken = ["source", "error", ...tongue.taken, ...ownNames(tools + "\n" + light.wgsl)];
  function program(code: string) {
    let made = known.get(code);
    if (!made) {
      const [oldest] = known.keys();
      if (known.size === 256) known.delete(oldest);
      known.set(code, made = read(code, { most: { textures: 16, lists: 8 }, ...tongue, taken, tools }));
    }
    return made;
  }
  return program;
}

export const whole = (value: string) => `gemmaWhole(${value})`;
const tools = `fn look(picture: texture_2d<f32>, at: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, at / size, 0.0); }
${framed}
@group(0) @binding(1) var smoothly: sampler;`;
export const pixelShader: Language = {
  results: {
    texture: { holds: "vec4f", format: "rgba16f", room: 8, value: whole },
    f32: { holds: "f32", format: "r32f", room: 4, value: name => `vec4f(${name}, 0, 0, 1)` },
    vec2f: { holds: "vec2f", format: "rg32f", room: 8, value: name => `vec4f(${name}, 0, 1)` },
  },
  tools, begin: "size = gemmaSettings.size;", taken: ["resize", "at", "draw"], hint: "Expected fn draw(at: vec2f) -> vec4f",
  place: i => `@group(0) @binding(${i + 2})`,
  words: [["at", "This pixel, from the top left"], ["size", "Width and height in pixels"], ["look(image, at)", "The color of a texture there"],
    ["toPixel(position)", "From the middle to a pixel"], ["fromMiddle(at)", "The other way around"]],
};
