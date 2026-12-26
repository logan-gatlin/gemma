import { array, boolean, color, createTexture, gp, input, instruments, light, number, texture, ui, vector, type Color, type Face, type Input, type Kind, type Limits, type Numbers, type Picture, type Port, type Table, type Vector2 } from "@gemma/core";
import type { Stored } from "./pass-worker.ts";
import { check, levelsOf, paintedOf } from "./pass.ts";

type Worth = number | boolean | Numbers | Color;
export type Fed = Worth | readonly Worth[] | Float32Array | Picture;
interface Sort {
  readonly start?: string; readonly range?: string; readonly example: string; readonly adds: string; readonly port: Kind<Fed>; readonly means: string; readonly field?: string;
  read?(text: string): Worth; readonly none?: Worth; readonly parts?: readonly string[]; give?(value: unknown): Numbers | null; set?(name: string): string;
}
interface Line {
  readonly name: string; readonly type: string; readonly value: Worth | undefined; readonly limits: Vector2 | null;
  readonly unit: string | undefined; readonly text: string; readonly words: string | undefined;
}
export interface Entry extends Line { readonly options: Limits & { readonly span?: Vector2 } }
interface Lack { readonly text: string; readonly line: string; readonly place: Vector2 }
type Results = Table<{ readonly format: Stored; readonly adds: string; value(name: string): string }>;
type Help = readonly (readonly [example: string, words: string])[];
interface Tongue {
  readonly tools: string; readonly results?: Results; readonly most?: { readonly textures: number; readonly lists: number };
  place(i: number): string; lacks?(body: string, inputs: readonly Entry[]): Lack | null | undefined;
}
type Rule = readonly [pattern: RegExp, adds: string | null, fault: string | null];
export type Program = ReturnType<typeof read>;
const gap = "[ \\t]*", word = "([A-Za-z][A-Za-z0-9_]*)", numeral = "[-+]?(?:[0-9]+\\.?[0-9]*|\\.[0-9]+)", whole = "[-+]?[0-9]+";
const common = `settings look toScreen toLight linearRGB displayRGB brightnessOf paintedOf abs acos all any asin atan atan2 ceil clamp cos cosh cross
  degrees determinant distance dot dpdx dpdy exp exp2 floor fract fwidth length log log2 max min mix modf normalize pow radians reflect refract round saturate select
  sign sin sinh smoothstep sqrt step tan tanh transpose trunc`.split(/\s+/);
const paints = `fn toScreen(color: vec4f) -> vec4f { return vec4f(displayRGB(color.rgb / max(color.a, 1e-5)), color.a); }
fn toLight(color: vec4f) -> vec4f { return vec4f(linearRGB(color.rgb) * color.a, color.a); }`;
const levels: Table<typeof levelsOf> = { gray: levelsOf, map: paintedOf }, isTexture = ({ type }: { readonly type: string }) => type === "texture" || type in levels;
export const isPicture = (value: unknown): value is Picture => typeof value === "object" && !!value && "texture" in value;
const several = (count: number) => Array(count).fill(numeral).join(`(?:${gap},${gap}|[ \\t]+)`);
const said = `(?:${gap},${gap}"(?<words>[^"]*)")?${gap};`;
const range = (one: string) => `(?:${gap},${gap}(?<least>${one})[ \\t]+to[ \\t]+(?<highest>${one}))?(?:${gap}(?<unit>%|°|[A-Za-z]{1,4}))?`;
const numbers = (text: string) => text.split(/[\s,]+/).map(Number), join = (value: Numbers) => value.join(", ");
const inks = (hex: string) => (hex.match(/[0-9A-Fa-f]{2}/g) ?? []).map(pair => parseInt(pair, 16) / 255);
const drawn = (c: Numbers) => {
  const alpha = c[3] ?? 1;
  return [...c.slice(0, 3).map(n => light.linear(n) * alpha), alpha];
};
const rowOf = (...counts: readonly number[]) => (value: unknown) => {
  const row = value as Numbers | null;
  return counts.includes(row?.length ?? 0) && Array.from(row ?? []).every(Number.isFinite) ? row : null;
};
const lists: Table<readonly [kind: Kind<Worth>, width: number, means: string, lay: { lay(value: readonly Worth[]): Numbers }["lay"]]> = {
  "array<f32>": [number(), 1, "numbers", (value: Numbers) => value], "array<vec2f>": [vector(2), 2, "vectors with 2 numbers", (value: readonly Numbers[]) => value.flatMap(row => [...row])],
  "array<vec3f>": [vector(3), 4, "vectors with 3 numbers", (value: readonly Numbers[]) => value.flatMap(row => [...row, 0])], "array<color>": [color(), 4, "colors", (value: readonly Numbers[]) => value.flatMap(drawn)],
};

const vec = (count: number): Sort => ({
  start: several(count), range: range(numeral), example: `vec${count}f = ${join(Array(count).fill(0))}, -1 to 1`, adds: `var<private> NAME: vec${count}f;`,
  port: vector(count), means: `a vector with ${count} numbers`, field: `vec${count}f`, read: numbers, none: Array(count).fill(0), parts: ["X", "Y", "Z", "W"].slice(0, count), give: rowOf(count),
});
const one = (value: unknown) => rowOf(1)([value]);
const types: Table<Sort> = {
  f32: { start: numeral, range: range(numeral), example: "f32 = 1, 0 to 2", adds: "var<private> NAME: f32;", port: number(), means: "a number", field: "f32", read: Number, none: 0, give: one },
  i32: {
    start: whole, range: range(whole), example: "i32 = 4, 1 to 12", adds: "var<private> NAME: i32;", port: number(), means: "a number", field: "f32", read: Number, none: 0,
    give: one, set: name => `i32(settings.${name})`,
  },
  bool: {
    start: "true|false", example: "bool = true", adds: "var<private> NAME: bool;", port: boolean(), means: "true or false", field: "f32", read: (text: string) => text === "true", none: false,
    give: value => typeof value === "boolean" ? [Number(value)] : null, set: name => `settings.${name} != 0`,
  },
  vec2f: vec(2), vec3f: vec(3), vec4f: vec(4),
  color: {
    start: "#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?", example: "color = #ff8800", adds: "var<private> NAME: vec4f;", port: color(), means: "a color", field: "vec4f",
    read: inks, none: [1, 1, 1], give: value => {
      const ink = rowOf(3, 4)(value);
      return ink && drawn(ink);
    },
  },
  texture: { example: "texture", adds: "var NAME: texture_2d<f32>;", port: texture(), means: "a texture" },
  ...Object.fromEntries(Object.keys(levels).map(type =>
    [type, { start: numeral, example: type + " = 1", adds: "var NAME: texture_2d<f32>;", port: texture(), means: "a texture", read: Number }])),
  ...Object.fromEntries(Object.entries(lists).map(([type, [item, , means]]) => [type, {
    example: type, adds: `var<storage> NAME: ${type.replace("color", "vec4f")}; var<private> NAMECount: i32;`, port: array(item), means: "a list of " + means,
  }])),
};
const gapped = (kind: string) => `^${gap}${kind}[ \\t]+`, wanted = Object.keys(types).filter(type => !type.startsWith("array")).join(", ");
const letter = "[^\\t -/:-@\\[-`{-~]";
const rulesOf = (taken: readonly string[], results: Results | undefined) => ([
  [`${gapped("name")}(${letter}[^;]*?)${gap};`, null, null],
  [`${gapped("name")}${letter}[^;]*$`, null, "This line needs a ; at its end."],
  ...results ? [] : [[`${gapped("output")}[A-Za-z]`, null, "This shader can't have outputs. Remove this line."] as const],
  [`${gapped("(?:input|output)")}(${["source", ...common, ...taken].join("|")})${gap}:`, null, "The name NAME is taken. Choose another one."],
  [`${gapped("output")}(image)${gap}:`, null, "The name NAME is taken by what draw returns. Choose another one."],
  [`${gapped("(?:input|output)")}${word}[^;]*$`, null, "This line needs a ; at its end."],
  ...Object.entries(types).map(([type, { start: value, range: rest = "", adds }]) =>
    [`${gapped("input")}${word}${gap}:${gap}${type}${value ? `(?:${gap}=${gap}(?<first>${value}))?${rest}` : ""}${said}`, adds, null] as const),
  ...Object.entries(results ?? {}).map(([type, { adds }]) => [`${gapped("output")}${word}${gap}:${gap}${type}${said}`, adds, null] as const),
  ...Object.entries(types).map(([type, { example }]) =>
    [`${gapped("input")}${word}${gap}:${gap}${type}(?:[^A-Za-z0-9_<]|$)`, null, `Write it like this: input NAME: ${example};`] as const),
  [`${gapped("input")}[^:]*:${gap}([^ \\t=,;]*)`, null, `There is no type NAME for an input. Choose ${wanted} or a list such as array<f32>.`],
  [`${gapped("output")}[^:]*:${gap}([^ \\t=,;]*)`, null, `There is no type NAME for an output. Choose ${Object.keys(results ?? {}).join(", ")}.`],
  [`${gapped("input")}[A-Za-z]`, null, "Write it like this: input gain: f32 = 1, 0 to 2;"],
  [`${gapped("output")}[A-Za-z]`, null, "Write it like this: output glow: texture;"],
] as const).map(([pattern, adds, fault]): Rule => [new RegExp(pattern), adds, fault]);

function field(input: Line): Entry {
  const { type, limits, unit } = input, span = limits && limits[1] > limits[0] ? limits : null, percent = unit === "%", one = !types[type].parts;
  const steps: Limits = type === "i32" ? { format: "integer", step: 1 } : percent ? {} : span ? { step: gp.roundUp((span[1] - span[0]) / 200) }
    : one && type === "f32" ? { step: 0.01 } : {};
  return { ...input, options: { ...(limits && { min: limits[0], max: limits[1] }), ...(percent ? { format: "percentage" } : unit && { unit }), ...steps, ...(one && span && { span }) } };
}

function read(code: string, { rules, tools, results, place, most, lacks }: Required<Pick<Tongue, "tools" | "most" | "place">> & Pick<Tongue, "results" | "lacks"> & { readonly rules: readonly Rule[] }) {
  const inputs: Entry[] = [], outputs: { readonly name: string; readonly type: string; readonly words: string | undefined }[] = [], starts = new Map<number, number>();
  let fault = null as string | null, spot: Vector2 | undefined, title: string | undefined;
  const blame = (words: string, line: string, at: Vector2) => {
    fault ??= words + "\n" + line.trim();
    spot ??= at;
  };
  const lines = code.split("\n").map((line, i) => {
    const rule = rules.find(([pattern]) => pattern.test(line)), found = rule?.[0].exec(line);
    if (!rule || !found) return line;
    const [, adds, wrong] = rule, [all, name] = found, { first, least, highest, unit, words }: Partial<Record<string, string>> = found.groups ?? {};
    const start: Vector2 = [i + 1, 1 + line.search(/\S/)];
    if (wrong) {
      blame(wrong.replaceAll("NAME", name), line, start);
      return "";
    }
    starts.set(...start);
    if (/^\s*name/.test(all)) {
      title ??= name;
      return line.slice(all.length);
    }
    const rest = line.slice(all.length), type = /:\s*([a-z0-9]+(?:<[a-z0-9]+>)?)/.exec(all)?.[1] ?? "", text = (adds ?? "").replaceAll("NAME", name);
    if (/^\s*output/.test(all)) {
      outputs.push({ name, type, words });
      return text + rest;
    }
    const { read, none } = types[type], ends = [Number(least), Number(highest)], limits: Vector2 | null = least === undefined ? null : [Math.min(...ends), Math.max(...ends)];
    const value = first === undefined ? limits && typeof none === "number" ? Math.max(limits[0], Math.min(limits[1], none)) : none : read?.(first);
    if (type in lists && inputs.filter(({ type }) => type in lists).length === most.lists) blame(`A shader can take at most ${most.lists} lists.`, line, start);
    if (isTexture({ type }) && inputs.filter(isTexture).length === most.textures) blame(`A shader can take at most ${most.textures} textures.`, line, start);
    const input = field({ name, type, value, limits, unit, text, words });
    inputs.push(input);
    return { input, rest };
  });
  const textures = inputs.filter(isTexture), arrays = inputs.filter(({ type }) => type in lists), bound = [...textures, ...arrays];
  const body = lines.map(line => {
    if (typeof line === "string") return line;
    const { input, rest } = line, i = bound.indexOf(input);
    return (i < 0 ? "" : place(i) + " ") + input.text + rest;
  }).join("\n");
  const settings = inputs.filter(input => !bound.includes(input)), lack = lacks?.(body, inputs);
  if (lack) blame(lack.text, lack.line, lack.place);
  const initialize = [...settings.map(({ name, type }) => `${name} = ${types[type].set?.(name) ?? "settings." + name};`),
    ...arrays.map(({ name }) => `${name}Count = i32(settings.${name}Count);`)].join(" ") + " ";
  return {
    title, inputs, outputs, textures, arrays, settings, fields: [...settings.map(({ name, type }) => `${name}: ${types[type].field}`), ...arrays.map(({ name }) => name + "Count: f32")], fault, spot, starts, initialize, body, code: body + "\n" + tools,
    ports: Object.fromEntries(inputs.map((one): [string, Input<Fed>] =>
      [one.name, bound.includes(one) ? input(types[one.type].port, null, one.words, { role: "optional" }) : input(types[one.type].port, one.value ?? null, one.words)])),
    also: Object.fromEntries(results ? outputs.map(({ name, type }) => [name, { format: results[type].format, value: results[type].value(name) }]) : []),
  };
}

const heads: Help = [["name Ripples;", "The name of this node"], ["input gain: f32 = 1, 0 to 2;", "A port with its first value and its limits"],
  ['input time: f32, "The seconds.";', "A port that says what it does"]];
const kinds: Help = [["f32 i32 bool vec2f vec3f vec4f color texture gray map array<f32>", "Types of ports"], ["gray", "How bright a texture is, as light"],
  ["map", "The numbers of a texture, as painted or stored"]];
const colors: Help = [["toScreen(color)", "Its screen colors, from 0 to 1"], ["toLight(color)", "Back again, for maps too"]];

export function language({ taken, tools, results, hint, words, place, most = { textures: 16, lists: 8 }, lacks }: Tongue & { readonly taken: readonly string[]; readonly hint: string; readonly words: Help }) {
  const known = new Map<string, Program>(), setup = { rules: rulesOf(taken, results), tools: tools + "\n" + paints, results, place, most, lacks };
  const help: Help = [...heads, ...results ? [["output glow: texture;", "One more output"] as const, ["output depth: f32;", "An output with one exact number per pixel, or two as vec2f"] as const] : [], ...kinds, ...words, ...colors];
  function program(code: string) {
    let made = known.get(code);
    if (!made) {
      const [oldest] = known.keys();
      if (known.size === 256) known.delete(oldest);
      known.set(code, made = read(code, setup));
    }
    return made;
  }
  return {
    program,
    async judge(text: string, shader: (made: Program) => string) {
      const made = program(text);
      if (made.fault) throw { message: made.fault.split("\n")[0], place: made.spot };
      try {
        await check(shader(made), made.body, hint);
      } catch (error) {
        const line = (error as { readonly place?: Vector2 }).place?.[0], start = line && made.starts.get(line);
        throw start ? { ...error as object, place: [line, start] } : error;
      }
    },
    page: () => ui.textEditor("source", { language: "wgsl", help,
      page: { width: 264, size: 12, monospace: true, wrap: false, footer: false, rows: 4, hint: "Edit code…" } }),
  };
}

const flat = new Map<number, Picture>();
function evenly(value: number) {
  let made = flat.get(value);
  if (!made) {
    if (flat.size === 64) flat.clear();
    flat.set(value, made = createTexture({ width: 1, height: 1, format: "r32f" }, [value]));
  }
  return made;
}

export function feed({ settings, textures, arrays }: Program, values: Table<unknown>) {
  const wrong = ({ name, type }: Entry) => TypeError(`${name} has to be ${types[type].means}`);
  if (settings.some(({ name }) => values[name] === null)) return null;
  const numbers = settings.map(line => {
    const row = types[line.type].give?.(values[line.name]);
    if (!row) throw wrong(line);
    return [...row, 0, 0, 0].slice(0, 4);
  });
  const images = textures.map(line => {
    const picture = values[line.name], { type, value } = line;
    if (picture !== null && !isPicture(picture)) throw wrong(line);
    return type === "texture" ? picture : levels[type](picture) ?? (typeof value === "number" ? evenly(value) : null);
  });
  const buffers = arrays.map(line => {
    const value = (values[line.name] === null ? [] : values[line.name]) as readonly Worth[] | undefined, [, width, , lay] = lists[line.type];
    const data = typeof value === "object" && Float32Array.from(value.length ? lay(value) : Array(width).fill(0));
    if (!data || data.length !== width * Math.max(1, value.length)) throw wrong(line);
    numbers.push([value.length, 0, 0, 0]);
    return data;
  });
  return { numbers: Float32Array.from(numbers.length ? numbers.flat() : Array(4).fill(0)), images, lists: buffers };
}

export const structOf = (name: string, fields: readonly string[]) => `struct ${name} { ${(fields.length ? fields : ["none: f32"]).map(field => "@size(16) " + field).join(", ")} }`;

export function row(context: Face<Table<unknown>, Table<Port>>, { name, type, value: start, options, parts = types[type].parts }: Entry & { readonly parts?: readonly string[] }) {
  const port = context.ports[name], { read } = types[type];
  if (!read || isTexture({ type })) {
    const value = port.value as Picture | readonly Worth[] | null;
    return ui.readout(value && "length" in value ? String(value.length) : instruments.extent(value, type in levels) ?? start?.toString());
  }
  if (type === "bool") return ui.select(name);
  if (type === "color") return instruments.colorField(context, name, { width: 264 });
  return parts ? ui.row(parts.map((label, i) => ui.number(name, { ...options, path: [i], label })), { gap: "joined" }) : ui.number(name, options);
}
