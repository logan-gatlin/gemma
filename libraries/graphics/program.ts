import { array, boolean, color, createTexture, gp, input, instruments, light, number, texture, ui, vector, type Color, type Face, type Input, type Kind, type Limits, type Numbers, type Picture, type Port, type Table, type Vector2 } from "@gemma/core";
import type { Stored } from "./pass-worker.ts";
import { check, levelsOf, pack, paintedOf } from "./pass.ts";
import { common, paints } from "./shading.ts";

type Worth = number | boolean | Numbers | Color;
export type Fed = Worth | readonly Worth[] | Picture;
interface Sort {
  readonly start?: string; readonly range?: string; readonly example: string; readonly adds: string; readonly port: Kind<Fed>;
  read?(text: string): Worth; readonly none?: Worth; readonly parts?: readonly string[]; give?(value: Worth): number | Numbers; set?(name: string): string;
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
  readonly tools: string; readonly results?: Results; readonly most?: { readonly pictures: number; readonly lists: number };
  place(i: number, pictures: number, lists: number): string; lacks?(body: string, inputs: readonly Entry[]): Lack | null | undefined;
}
type Rule = readonly [pattern: RegExp, adds: string | null, fault: string | null];
export type Program = ReturnType<typeof read>;
const gap = "[ \\t]*", word = "([A-Za-z][A-Za-z0-9_]*)", numeral = "[-+]?(?:[0-9]+\\.?[0-9]*|\\.[0-9]+)", whole = "[-+]?[0-9]+";
const levels: Table<typeof levelsOf> = { gray: levelsOf, map: paintedOf }, isPicture = ({ type }: { readonly type: string }) => type === "picture" || type in levels;
const several = (count: number) => Array(count).fill(numeral).join(`(?:${gap},${gap}|[ \\t]+)`);
const said = `(?:${gap},${gap}"(?<words>[^"]*)")?${gap};`;
const range = (one: string) => `(?:${gap},${gap}(?<least>${one})[ \\t]+to[ \\t]+(?<highest>${one}))?(?:${gap}(?<unit>%|°|[A-Za-z]{1,4}))?`;
const numbers = (text: string) => text.split(/[\s,]+/).map(Number), join = (value: Numbers) => value.join(", ");
const inks = (hex: string) => (hex.match(/[0-9A-Fa-f]{2}/g) ?? []).map(pair => parseInt(pair, 16) / 255);
const drawn = (c: Numbers) => {
  const alpha = c[3] ?? 1;
  return [...c.slice(0, 3).map(n => light.linear(n) * alpha), alpha];
};
const lists: Table<readonly [kind: Kind<Worth>, width: number, lay: { lay(value: readonly Worth[]): Numbers }["lay"]]> = {
  "array<f32>": [number(), 1, (value: Numbers) => value], "array<vec2f>": [vector(2), 2, (value: readonly Numbers[]) => value.flat()],
  "array<vec3f>": [vector(3), 4, (value: readonly Numbers[]) => value.flatMap(point => [...point, 0])], "array<color>": [color(), 4, (value: readonly Numbers[]) => value.flatMap(drawn)],
};

const vec = (count: number) => ({
  start: several(count), range: range(numeral), example: `vec${count}f = ${join(Array(count).fill(0))}, -1 to 1`, adds: `var<private> NAME: vec${count}f;`,
  port: vector(count), read: numbers, none: Array(count).fill(0), parts: ["X", "Y", "Z", "W"].slice(0, count),
});
const types: Table<Sort> = {
  f32: { start: numeral, range: range(numeral), example: "f32 = 1, 0 to 2", adds: "var<private> NAME: f32;", port: number(), read: Number, none: 0 },
  i32: {
    start: whole, range: range(whole), example: "i32 = 4, 1 to 12", adds: "var<private> NAME: i32;", port: number(), read: Number, none: 0,
    set: name => `i32(settings.${name})`,
  },
  bool: {
    start: "true|false", example: "bool = true", adds: "var<private> NAME: bool;", port: boolean(), read: (text: string) => text === "true", none: false,
    give: Number, set: name => `settings.${name} != 0`,
  },
  vec2f: vec(2), vec3f: vec(3), vec4f: vec(4),
  color: {
    start: "#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?", example: "color = #ff8800", adds: "var<private> NAME: vec4f;", port: color(),
    read: inks, none: [1, 1, 1], give: drawn,
  },
  picture: { example: "picture", adds: "var NAME: texture_2d<f32>;", port: texture() },
  ...Object.fromEntries(Object.keys(levels).map(type =>
    [type, { start: numeral, example: type + " = 1", adds: "var NAME: texture_2d<f32>;", port: texture(), read: Number }])),
  ...Object.fromEntries(Object.entries(lists).map(([type, [item]]) => [type, {
    example: type, adds: `var<storage> NAME: ${type.replace("color", "vec4f")}; var<private> NAMECount: i32;`, port: array(item),
  }])),
};
const gapped = (kind: string) => `^${gap}${kind}[ \\t]+`, wanted = Object.keys(types).filter(type => !type.startsWith("array")).join(", ");
const letter = "[^\\t -/:-@\\[-`{-~]";
const rulesOf = (taken: readonly string[], results: Results | undefined) => ([
  [`${gapped("name")}(${letter}[^;]*?)${gap};`, null, null],
  [`${gapped("name")}${letter}[^;]*$`, null, "This line needs a ; at its end."],
  ...results ? [] : [[`${gapped("output")}[A-Za-z]`, null, "This program can't have more outputs. Remove this line."] as const],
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
  [`${gapped("output")}[A-Za-z]`, null, "Write it like this: output glow: picture;"],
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
    if (type in lists && inputs.filter(({ type }) => type in lists).length === most.lists) blame(`A program can take at most ${most.lists} lists.`, line, start);
    if (isPicture({ type }) && inputs.filter(isPicture).length === most.pictures) blame(`A program can take at most ${most.pictures} pictures.`, line, start);
    const input = field({ name, type, value, limits, unit, text, words });
    inputs.push(input);
    return { input, rest };
  });
  const pictures = inputs.filter(isPicture), arrays = inputs.filter(({ type }) => type in lists), bound = [...pictures, ...arrays];
  const body = lines.map(line => {
    if (typeof line === "string") return line;
    const { input, rest } = line, i = bound.indexOf(input);
    return (i < 0 ? "" : place(i, pictures.length, arrays.length) + " ") + input.text + rest;
  }).join("\n");
  const settings = inputs.filter(input => !bound.includes(input)), lack = lacks?.(body, inputs);
  if (lack) blame(lack.text, lack.line, lack.place);
  const initialize = [...settings.map(({ name, type }) => `${name} = ${types[type].set?.(name) ?? "settings." + name};`),
    ...arrays.map(({ name }) => `${name}Count = i32(settings.${name}Count);`)].join(" ") + " ";
  return {
    title, inputs, outputs, pictures, arrays, settings, fault, spot, starts, initialize, body, code: body + "\n" + tools,
    ports: Object.fromEntries(inputs.map((one): [string, Input<Fed>] =>
      [one.name, bound.includes(one) ? input(types[one.type].port, null, one.words, { role: "optional" }) : input(types[one.type].port, one.value ?? null, one.words)])),
    also: Object.fromEntries(results ? outputs.map(({ name, type }) => [name, { format: results[type].format, value: results[type].value(name) }]) : []),
  };
}

const heads: Help = [["name Ripples;", "The name of this node"], ["input gain: f32 = 1, 0 to 2;", "A port with its first value and its limits"],
  ['input time: f32, "The seconds.";', "A port that says what it does"]];
const kinds: Help = [["f32 i32 bool vec2f vec3f vec4f color picture gray map array<f32>", "Types of ports"], ["gray", "How bright a picture is, as light"],
  ["map", "The numbers of a picture, as painted or stored"]];
const colors: Help = [["toScreen(color)", "Its screen colors, from 0 to 1"], ["toLight(color)", "Back again, for maps too"]];

export function language({ taken, tools, results, hint, words, place, most = { pictures: 16, lists: 8 }, lacks }: Tongue & { readonly taken: readonly string[]; readonly hint: string; readonly words: Help }) {
  const known = new Map<string, Program>(), setup = { rules: rulesOf(taken, results), tools: tools + "\n" + paints, results, place, most, lacks };
  const help: Help = [...heads, ...results ? [["output glow: picture;", "One more output"] as const] : [], ...kinds, ...words, ...colors];
  function program(code: string) {
    let made = known.get(code);
    if (!made) {
      const [oldest] = known.keys();
      if (known.size === 64) known.delete(oldest);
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

function fed({ settings, pictures, arrays }: Program, values: Table<Fed | null | undefined>) {
  const given: Record<string, number | Numbers> = {};
  for (const { name, type } of settings) {
    const value = values[name] as number | Numbers;
    given[name] = types[type].give?.(value) ?? value;
  }
  const buffers = arrays.map(({ name, type }) => {
    const value = (values[name] ?? []) as readonly Worth[], [, width, lay] = lists[type];
    given[name + "Count"] = value.length;
    return Float32Array.from(value.length ? lay(value) : Array(width).fill(0));
  });
  const images = pictures.map(({ name, type, value }) => {
    const picture = values[name] as Picture | null;
    return type === "picture" ? picture : levels[type](picture) ?? (typeof value === "number" ? evenly(value) : null);
  });
  return { settings: given, images, lists: buffers };
}
export const feed = (made: Program, values: Table<Fed | null>) => made.settings.some(({ name }) => values[name] === null) ? null : fed(made, values);

export const startsOf = (made: Program) => fed(made, Object.fromEntries(made.inputs.map(({ name, type, value }) => [name, isPicture({ type }) ? null : value])));
export const fieldsOf = (made: Program) => pack(startsOf(made).settings).fields;

export function row(context: Face<Table<unknown>, Table<Port>>, { name, type, value: start, options, parts = types[type].parts }: Entry & { readonly parts?: readonly string[] }) {
  const port = context.ports[name], { read } = types[type];
  if (!read || isPicture({ type })) {
    const value = port.value as Picture | readonly Worth[] | null;
    return ui.readout(value && "length" in value ? String(value.length) : instruments.extent(value, type in levels) ?? start?.toString());
  }
  if (type === "bool") return ui.select(name);
  if (type === "color") return instruments.colorField(context, name, { width: 264 });
  return parts ? ui.row(parts.map((label, i) => ui.number(name, { ...options, path: [i], label })), { gap: "joined" }) : ui.number(name, options);
}
