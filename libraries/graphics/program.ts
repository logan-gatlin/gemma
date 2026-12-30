import { warn, type Numbers, type Picture, type Table, type Vector2 } from "@gemma/core";
import { plugged, sentence, texture } from "@gemma/core/internal.ts";
import { field } from "@gemma/ui";
import { compile, fromRecord, isPicture, kindOf, levelsOf, paintedOf } from "./pass.ts";
import { parser, rowFor, types, type Entry, type Help, type Language, type Problem, type Program } from "./syntax.ts";
export { framed, type Entry, type Fed, type Named, type Problem, type Program } from "./syntax.ts";

const levels = new Map([["gray", levelsOf], ["map", (picture: Picture | null) => picture && kindOf(picture) === "rg32f" ? picture : paintedOf(picture)]]);
const heads: Help = [["name Ripples;", "The name of this node"], ["input gain: f32 = 1, 0 to 2;", "A port with its first value and its limits"],
  ['input time: f32, "The seconds.";', "A port that says what it does"]];
const kinds: Help = [["f32 i32 bool vec2f vec3f vec4f color texture gray map array<f32>", "Types of ports"], ["gray", "How bright a texture is, as light"],
  ["map", "The numbers of a texture, as painted or stored"]];
const colors: Help = [["toScreen(color)", "Its screen colors, from 0 to 1"], ["toLight(color)", "Back again, for maps too"]];

export function language(tongue: Language) {
  const { hint, words } = tongue, program = parser(tongue);
  const help: Help = [...heads, ...tongue.results ? [["output glow: texture;", "One more output"] as const, ["output depth: f32;", "An output with one exact number per pixel, or two as vec2f"] as const] : [], ...kinds, ...words, ...colors];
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
  function rows({ source }: { source: string }) {
    const parameters = program(source).parameters.map(({ entry, key, local }) => ({
      key, label: sentence(entry.name), words: entry.words, control: entry.control, value: local ? entry.value : undefined,
    }));
    return { parameters };
  }
  return { program, diagnose, running, rows, sourceOptions: { help } };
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

class ParameterError extends TypeError {}
const wrong = (name: string, type: string) => new ParameterError(`${name} has to be ${types[type].means}`);

export function withParameters<T>(made: Program, parameters: readonly unknown[], index: number, run: (values: Table<unknown>) => T) {
  try {
    const values: Record<string, unknown> = Object.create(null);
    if (parameters.length > made.parameters.length) throw new ParameterError(`This code takes ${made.parameters.length} parameters, got ${parameters.length}`);
    for (const [i, { entry: { name, type, value }, key, local }] of made.parameters.entries()) {
      const given = parameters[i];
      if (given === null && plugged(key)) {
        values[name] = null;
        continue;
      }
      if (given != null && types[type].holds.startsWith("texture") && !isPicture(given)) throw wrong(name, type);
      values[name] = given ?? (local ? value : types[type].list ? [] : undefined);
    }
    return run(values);
  } catch (error) {
    if (!(error instanceof ParameterError)) throw error;
    warn(`Item ${index + 1}: ${error.message}`);
    return null;
  }
}

export function feed({ settings, textures, arrays }: Program, values: Table<unknown>) {
  if ([...settings, ...arrays].some(({ name }) => values[name] === null)) return null;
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
    const { list } = types[type], value = values[name];
    if (!list || !Array.isArray(value) && !(value instanceof Float32Array || value instanceof Float64Array)) throw wrong(name, type);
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

export const controls = (inputs: readonly Entry[], main?: string, key = (entry: Entry) => entry.name) =>
  inputs.filter(({ name }) => name !== main).map(entry => {
    const name = key(entry), control = field(name, entry.options);
    return name === entry.name ? control : control.ports({ input: name, label: sentence(entry.name) });
  });
