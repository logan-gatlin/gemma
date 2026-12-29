import { array, boolean, color, gp, input, number, string, texture, vector, type Color, type Input, type Kind, type Limits, type Numbers, type Picture, type Table, type Vector2, optional } from "@gemma/core";
import { light, shades } from "@gemma/core/internal.ts";
import { boundedColor } from "./stops.ts";
import { field } from "@gemma/ui";
import type { Stored } from "./pass-worker.ts";
import { compile, fromRecord, isPicture, kindOf, levelsOf, paintedOf } from "./pass.ts";

type Worth = number | boolean | Numbers | Color;
export type Fed = Worth | readonly Worth[] | Float32Array | Picture;
interface List { readonly item: string; readonly width: number; fill(data: Float32Array, list: ArrayLike<unknown>): number }
interface Sort {
  readonly start?: RegExp; readonly range?: RegExp; readonly example: string; readonly port: Kind<Fed>; readonly means: string; readonly holds: string;
  read?(text: string): Worth; readonly none?: Worth; readonly parts?: readonly string[]; give?(value: unknown): Numbers | null; readonly list?: List;
}
export interface Named { readonly name: string; readonly type: string; readonly words: string | undefined; readonly place: Vector2 }
interface Told { readonly value: Worth | undefined; readonly limits: Vector2 | null; readonly unit: string | undefined }
export interface Entry extends Named, Told { readonly options: Limits & { readonly span?: Vector2 } }
type Results = Table<{ readonly format: Stored; readonly holds: string; readonly room: number; value(name: string): string }>;
type Help = readonly (readonly [example: string, words: string])[];
interface Tongue {
  readonly taken: readonly string[]; readonly tools: string; readonly begin?: string; readonly results?: Results; readonly most: { readonly textures: number; readonly lists: number };
  place(i: number): string; lacks?(bare: string, inputs: readonly Entry[]): readonly [words: string, at: number] | null;
}
export type Program = ReturnType<typeof read>;
export interface Problem { readonly message: string; readonly place?: Vector2 }
const gap = "[ \\t]*", numeral = "[-+]?(?:[0-9]+\\.?[0-9]*|\\.[0-9]+)", whole = "[-+]?[0-9]+", mostNumbers = 500, room = 24;
const paints = `fn toScreen(color: vec4f) -> vec4f { return vec4f(displayRGB(color.rgb / max(color.a, 1e-5)), color.a); }
fn toLight(color: vec4f) -> vec4f { return vec4f(linearRGB(color.rgb) * color.a, color.a); }`;
export const framed = `var<private> size: vec2f;
fn toPixel(position: vec2f) -> vec2f { return 0.5 * size + vec2f(position.x, -position.y); }
fn fromMiddle(at: vec2f) -> vec2f { return vec2f(at.x - 0.5 * size.x, 0.5 * size.y - at.y); }`;
const levels = new Map([["gray", levelsOf], ["map", (picture: Picture | null) => picture && kindOf(picture) === "rg32f" ? picture : paintedOf(picture)]]);
const first = (one: string) => new RegExp(`^=${gap}(${one})`);
const range = (one: string) => new RegExp(`^(?:${gap},${gap}(?<least>${one})[ \\t]+to[ \\t]+(?<highest>${one}))?(?:${gap}(?<unit>%|°|[A-Za-z]{1,4}))?$`);
const rowOf = (...counts: readonly number[]) => (value: unknown) => {
  const row = value as Numbers | null;
  return counts.includes(row?.length ?? 0) && Array.from(row ?? []).every(Number.isFinite) ? row : null;
};
const one = (value: unknown) => rowOf(1)([value]), inkOf = rowOf(4);
function lit(value: unknown) {
  const ink = inkOf(value);
  if (!ink) return null;
  const [r, g, b, alpha] = boundedColor(ink as Color);
  return [light.linear(r) * alpha, light.linear(g) * alpha, light.linear(b) * alpha, alpha];
}

const vec = (count: number): Sort => ({
  start: first(Array(count).fill(numeral).join(`(?:${gap},${gap}|[ \\t]+)`)), range: range(numeral), example: `vec${count}f = ${Array(count).fill(0).join(", ")}, -1 to 1`, holds: `vec${count}f`,
  port: vector(count), means: `a vector with ${count} numbers`, read: text => text.split(/[\s,]+/).map(Number), none: Array(count).fill(0), parts: ["X", "Y", "Z", "W"].slice(0, count), give: rowOf(count),
});
const singles: Table<Sort> = {
  f32: { start: first(numeral), range: range(numeral), example: "f32 = 1, 0 to 2", holds: "f32", port: number(), means: "a number", read: Number, none: 0, give: one },
  i32: {
    start: first(whole), range: range(whole), example: "i32 = 4, 1 to 12", holds: "i32", port: number(), means: "a whole number of at most 32 bits", read: Number, none: 0,
    give: value => one(typeof value === "number" ? Math.trunc(value) : value),
  },
  bool: {
    start: first("true|false"), example: "bool = true", holds: "bool", port: boolean(), means: "true or false", read: text => text === "true", none: false,
    give: value => typeof value === "boolean" ? [Number(value)] : null,
  },
  vec2f: vec(2), vec3f: vec(3), vec4f: vec(4),
  color: { start: first("#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?"), example: "color = #ff8800", holds: "vec4f", port: color(), means: "a color", read: shades.read, none: [1, 1, 1, 1], give: lit },
  texture: { example: "texture", holds: "texture_2d<f32>", port: texture(), means: "a texture" },
  ...Object.fromEntries([...levels.keys()].map((type): [string, Sort] => [type, { start: first(numeral), example: type + " = 1", holds: "texture_2d<f32>", port: texture(), means: "a texture", read: Number }])),
};
const listOf = (item: string, width: number, put: (data: Float32Array, at: number, item: unknown) => boolean): Sort => ({
  example: `array<${item}>`, holds: `array<${singles[item].holds}>`, port: array(singles[item].port as Kind<Worth>), means: "a list of " + singles[item].means.replace(/^a (\w+)/, "$1s"),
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
    data[at] = item as number;
    return typeof item === "number";
  }),
  rows(2, 2), rows(3, 4),
  listOf("color", 4, (data, at, item) => {
    const ink = lit(item);
    if (ink) data.set(ink, at);
    return !!ink;
  }),
];
const types: Table<Sort> = { ...singles, ...Object.fromEntries(lists.map(list => [list.example, list])) };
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

function rowFor(type: string, value: unknown, limits: Vector2 | null) {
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
    inputs.push({ name, type, words, place, ...told, options: optionsOf(type, told) });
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
  const fields = [...settings, ...arrays.map(({ name }) => ({ name: name + "Count", type: "i32" }))];
  const heads = [
    ...settings.map(({ name, type }) => `var<private> ${name}: ${types[type].holds};`), ...outputs.map(({ name, type }) => `var<private> ${name}: ${results?.[type].holds};`),
    ...bound.map((one, i) => `${place(i)} var${isList(one) ? "<storage>" : ""} ${one.name}: ${types[one.type].holds};${isList(one) ? ` var<private> ${one.name}Count: i32;` : ""}`),
  ];
  return {
    title, inputs, outputs, textures, arrays, settings, fault, spot, body, bare, declared: [...settings, ...outputs, ...bound],
    code: [...heads, body, tools, `fn gemmaBegin() { ${[begin, ...fields.map(({ name, type }) => `${name} = gemmaSettings.${name}${type === "bool" ? " != 0" : ""};`)].join(" ")} }`].join("\n"),
    fields: fields.map(({ name, type }) => `${name}: ${type === "bool" ? "f32" : types[type].holds}`), integers: fields.flatMap(({ type }, i) => type === "i32" ? i : []),
    ports: Object.fromEntries(inputs.map((one): [string, Input<Fed | undefined>] =>
      [one.name, bound.includes(one) ? input(optional(types[one.type].port), null, one.words) : input(types[one.type].port, one.value ?? null, one.words)])),
    also: Object.fromEntries(results ? outputs.map(({ name, type }) => [name, { format: results[type].format, value: results[type].value(name) }]) : []),
  };
}

const heads: Help = [["name Ripples;", "The name of this node"], ["input gain: f32 = 1, 0 to 2;", "A port with its first value and its limits"],
  ['input time: f32, "The seconds.";', "A port that says what it does"]];
const kinds: Help = [["f32 i32 bool vec2f vec3f vec4f color texture gray map array<f32>", "Types of ports"], ["gray", "How bright a texture is, as light"],
  ["map", "The numbers of a texture, as painted or stored"]];
const colors: Help = [["toScreen(color)", "Its screen colors, from 0 to 1"], ["toLight(color)", "Back again, for maps too"]];

export function language({ hint, words, ...tongue }: Omit<Tongue, "most"> & Partial<Pick<Tongue, "most">> & { readonly hint: string; readonly words: Help }) {
  const known = new Map<string, Program>(), tools = tongue.tools + "\n" + paints, taken = ["source", "error", ...tongue.taken, ...ownNames(tools + "\n" + light.wgsl)];
  const help: Help = [...heads, ...tongue.results ? [["output glow: texture;", "One more output"] as const, ["output depth: f32;", "An output with one exact number per pixel, or two as vec2f"] as const] : [], ...kinds, ...words, ...colors];
  function program(code: string) {
    let made = known.get(code);
    if (!made) {
      const [oldest] = known.keys();
      if (known.size === 256) known.delete(oldest);
      known.set(code, made = read(code, { most: { textures: 16, lists: 8 }, ...tongue, taken, tools }));
    }
    return made;
  }
  const compiled = new WeakMap<Program, (poll: boolean) => Problem | null | "pending">();
  function prepare(text: string, made: Program, shader: (made: Program) => string) {
    const { fault, spot, body, declared } = made;
    if (fault !== null) return () => ({ message: fault.split("\n")[0], place: spot });
    const whole = shader(made), result = compile(whole);
    return (poll: boolean): Problem | null | "pending" => {
      const found = result(poll);
      if (found === "pending") return found;
      if (!found) return null;
      const { message } = found, before = whole.slice(0, whole.indexOf(made.code)).split("\n").length - 1 + declared.length, lines = body.split("\n");
      const places = found.places.map(([line, column]): Vector2 => [line - before, column]), place = places.find(([line]) => line > -declared.length && line <= lines.length);
      const named = place && declared[declared.length - 1 + place[0]];
      if (named) return { message: `The name ${named.name} is taken. Choose another one.`, place: named.place };
      if (place) {
        const [line, column] = place;
        const prefix = new TextEncoder().encode(text.split("\n")[line - 1]).subarray(0, column - 1);
        return { message, place: [line, [...new TextDecoder().decode(prefix)].length + 1] };
      }
      if (places[0]?.[0] !== lines.length + 1) return { message: hint + " — " + message };
      return { message, place: [lines.length, [...text.split("\n").at(-1)!].length + 1] };
    };
  }
  function diagnose(text: string, shader: (made: Program) => string, poll = true) {
    const made = program(text);
    let read = compiled.get(made);
    if (!read) {
      const result = prepare(text, made, shader);
      let found: Problem | null | "pending" = "pending";
      compiled.set(made, read = poll => found === "pending" ? found = result(poll) : found);
    }
    return read(poll);
  }
  function running(text: string, shader: (made: Program) => string) {
    const problem = diagnose(text, shader, false);
    if (problem) throw problem;
    return program(text);
  }
  return { program, diagnose, running, sourceType: string({ language: "wgsl", help }) };
}

const flat = new Map<number, Picture>();
function evenly(value: number) {
  let made = flat.get(value);
  if (!made) {
    if (flat.size === 64) flat.clear();
    flat.set(value, made = fromRecord(texture(), { width: 1, height: 1, data: Float32Array.of(value) }));
  }
  return made;
}

export function feed({ settings, textures, arrays }: Program, values: Table<unknown>) {
  if ([...settings, ...arrays].some(({ name }) => values[name] === null)) return null;
  const wrong = (name: string, type: string) => TypeError(`${name} has to be ${types[type].means}`);
  const numbers = settings.flatMap(({ name, type, limits }) => {
    const row = rowFor(type, values[name], limits);
    if (!row) throw wrong(name, type);
    return [0, 1, 2, 3].map(k => row[k] ?? 0);
  });
  const images = textures.map(({ name, type, value }) => {
    const picture = values[name];
    if (picture != null && !isPicture(picture) || !Object.hasOwn(values, name)) throw wrong(name, type);
    if (picture === undefined && typeof value === "number") return evenly(value);
    return levels.get(type)?.(picture ?? null) ?? picture ?? null;
  });
  const buffers = arrays.map(({ name, type }) => {
    const { list } = types[type], value = values[name] as readonly unknown[] | undefined;
    if (!list || typeof value !== "object" || typeof value.length !== "number") throw wrong(name, type);
    const data = new Float32Array(list.width * Math.max(1, value.length)), odd = list.fill(data, value);
    if (odd >= 0) throw wrong(`${name}[${odd}]`, list.item);
    numbers.push(value.length, 0, 0, 0);
    return data;
  });
  return { numbers, images, lists: buffers };
}
export function bindings({ numbers, images, lists }: NonNullable<ReturnType<typeof feed>>) {
  return { numbers, images: images.map(picture => picture ? { picture } : {}), lists: lists.map(numbers => ({ numbers: Array.from(numbers) })) };
}

export const arrived = ({ arrays }: Program, inputs: Table<unknown>): Table<unknown> =>
  ({ ...inputs, ...Object.fromEntries(arrays.filter(({ name }) => inputs[name] === undefined).map(({ name }) => [name, []])) });
export function packed({ integers }: Program, numbers: Numbers, first: Numbers = []) {
  const data = Float32Array.from([...first, ...numbers].concat(numbers.length ? [] : [0, 0, 0, 0])), bits = new Int32Array(data.buffer);
  for (const i of integers) bits[first.length + 4 * i] = numbers[4 * i];
  return data;
}

export const structOf = (name: string, fields: readonly string[]) => `struct ${name} { ${(fields.length ? fields : ["none: f32"]).map(field => "@size(16) " + field).join(", ")} }`;

export const controls = (inputs: readonly Entry[], main?: string) =>
  inputs.filter(({ name }) => name !== main).map(({ name, options }) => field(name, options));
