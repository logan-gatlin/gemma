import { array, boolean, color, createTexture, input, instruments, light, number, role, texture, ui, vector } from "@gemma/core";
import { check, levelsOf, pack, paintedOf } from "./pass.js";

const gap = "[ \\t]*", word = "([A-Za-z][A-Za-z0-9_]*)", numeral = "[-+]?(?:[0-9]+\\.?[0-9]*|\\.[0-9]+)", whole = "[-+]?[0-9]+";
const levels = { gray: levelsOf, map: paintedOf }, isPicture = ({ type }) => type === "picture" || type in levels;
const several = count => Array(count).fill(numeral).join(`(?:${gap},${gap}|[ \\t]+)`);
const range = one => `(?:${gap},${gap}(${one})[ \\t]+to[ \\t]+(${one}))?(?:${gap}(%|°|[A-Za-z]{1,4}))?`;
const numbers = text => text.split(/[\s,]+/).map(Number), join = value => value.join(", ");
const inks = hex => hex.match(/[0-9A-Fa-f]{2}/g).map(pair => parseInt(pair, 16) / 255);
const drawn = c => {
  const alpha = c[3] ?? 1;
  return [...c.slice(0, 3).map(n => light.linear(n) * alpha), alpha];
};
const lists = {
  "array<f32>": [number(), 1, value => value], "array<vec2f>": [vector(2), 2, value => value.flat()],
  "array<vec3f>": [vector(3), 4, value => value.flatMap(point => [...point, 0])], "array<color>": [color(), 4, value => value.flatMap(drawn)],
};

const vec = count => ({
  start: several(count), range: range(numeral), example: `vec${count}f = ${join(Array(count).fill(0))}, -1 to 1`, adds: `var<private> NAME: vec${count}f;`,
  port: input(vector(count)), read: numbers, none: Array(count).fill(0), parts: ["X", "Y", "Z", "W"].slice(0, count),
});
const types = {
  f32: { start: numeral, range: range(numeral), example: "f32 = 1, 0 to 2", adds: "var<private> NAME: f32;", port: input(number()), read: Number, none: 0 },
  i32: {
    start: whole, range: range(whole), example: "i32 = 4, 1 to 12", adds: "var<private> NAME: i32;", port: input(number()), read: Number, none: 0,
    set: name => `i32(settings.${name})`,
  },
  bool: {
    start: "true|false", example: "bool = true", adds: "var<private> NAME: bool;", port: input(boolean()), read: text => text === "true", none: false,
    give: Number, set: name => `settings.${name} != 0`,
  },
  vec2f: vec(2), vec3f: vec(3), vec4f: vec(4),
  color: {
    start: "#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?", example: "color = #ff8800", adds: "var<private> NAME: vec4f;", port: input(color()),
    read: inks, none: [1, 1, 1], give: drawn,
  },
  picture: { example: "picture", adds: "var NAME: texture_2d<f32>;", port: texture() },
  ...Object.fromEntries(Object.keys(levels).map(type =>
    [type, { start: numeral, example: type + " = 1", adds: "var NAME: texture_2d<f32>;", port: texture(), read: Number }])),
  ...Object.fromEntries(Object.entries(lists).map(([type, [item]]) => [type, {
    example: type, adds: `var<storage, read> NAME: ${type.replace("color", "vec4f")}; var<private> NAMECount: i32;`, port: array(item),
  }])),
};
const gapped = kind => `^${gap}${kind}[ \\t]+`, wanted = Object.keys(types).filter(type => !type.startsWith("array")).join(", ");
const letter = "[^\\t -/:-@\\[-`{-~]", common = `source settings look toScreen toLight linearRGB displayRGB brightnessOf abs acos all any asin atan atan2 ceil clamp cos cosh cross
  degrees determinant distance dot dpdx dpdy exp exp2 floor fract fwidth length log log2 max min mix modf normalize pow radians reflect refract round saturate select
  sign sin sinh smoothstep sqrt step tan tanh transpose trunc`.split(/\s+/);
const rulesOf = (taken, results) => [
  [`${gapped("name")}(${letter}[^;]*?)${gap};`, null, null],
  [`${gapped("name")}${letter}[^;]*$`, null, "This line needs a ; at its end."],
  ...results ? [] : [[`${gapped("output")}[A-Za-z]`, null, "This program can't have more outputs. Remove this line."]],
  [`${gapped("(?:input|output)")}(${[...common, ...taken].join("|")})${gap}:`, null, "The name NAME is taken. Choose another one."],
  [`${gapped("output")}(image)${gap}:`, null, "The name NAME is taken by what draw returns. Choose another one."],
  [`${gapped("(?:input|output)")}${word}[^;]*$`, null, "This line needs a ; at its end."],
  ...Object.entries(types).map(([type, { start: value, range: rest = "", adds }]) =>
    [`${gapped("input")}${word}${gap}:${gap}${type}${value ? `(?:${gap}=${gap}(${value}))?${rest}` : ""}${gap};`, adds, null]),
  ...Object.entries(results ?? {}).map(([type, { adds }]) => [`${gapped("output")}${word}${gap}:${gap}${type}${gap};`, adds, null]),
  ...Object.entries(types).map(([type, { example }]) =>
    [`${gapped("input")}${word}${gap}:${gap}${type}(?:[^A-Za-z0-9_<]|$)`, null, `Write it like this: input NAME: ${example};`]),
  [`${gapped("input")}[^:]*:${gap}([^ \\t=,;]*)`, null, `There is no type NAME for an input. Choose ${wanted} or a list such as array<f32>.`],
  [`${gapped("output")}[^:]*:${gap}([^ \\t=,;]*)`, null, `There is no type NAME for an output. Choose ${Object.keys(results ?? {}).join(", ")}.`],
  [`${gapped("input")}[A-Za-z]`, null, "Write it like this: input gain: f32 = 1, 0 to 2;"],
  [`${gapped("output")}[A-Za-z]`, null, "Write it like this: output glow: picture;"],
].map(([pattern, adds, fault]) => [new RegExp(pattern), adds, fault]);

const nice = n => {
  const power = 10 ** Math.floor(Math.log10(n)), digit = n / power;
  return Number((power * (digit < 1.5 ? 1 : digit < 3.5 ? 2 : digit < 7.5 ? 5 : 10)).toPrecision(1));
};

export function field(input) {
  const { type, limits, unit } = input, span = limits && limits[1] > limits[0] ? limits : null, percent = unit === "%", one = !types[type].parts;
  const steps = type === "i32" ? { format: "integer", step: 1 } : percent ? {} : span ? { step: nice((span[1] - span[0]) / 200) }
    : one && type === "f32" ? { step: 0.01, pitch: 0.1 } : {};
  const options = { ...(limits && { min: limits[0], max: limits[1] }), ...(percent ? { format: "percentage" } : unit && { unit }), ...steps, ...(one && span && { span }) };
  return { ...input, options };
}

function read(code, { rules, tools, results, place, most }) {
  const inputs = [], outputs = [], starts = new Map();
  let fault = null, spot, title;
  const blame = (words, line, at) => {
    fault ??= words + "\n" + line.trim();
    spot ??= at;
  };
  const lines = code.split("\n").map((line, i) => {
    const [pattern, adds, wrong] = rules.find(([pattern]) => pattern.test(line)) ?? [];
    if (!pattern) return line;
    const [all, name, first, least, highest, unit] = pattern.exec(line), start = [i + 1, 1 + line.search(/\S/)];
    if (wrong) {
      blame(wrong.replaceAll("NAME", name), line, start);
      return "";
    }
    starts.set(...start);
    if (/^\s*name/.test(all)) {
      title ??= name;
      return line.slice(all.length);
    }
    const rest = line.slice(all.length), type = /:\s*([a-z0-9]+(?:<[a-z0-9]+>)?)/.exec(all)[1], text = adds.replaceAll("NAME", name);
    if (/^\s*output/.test(all)) {
      outputs.push({ name, type });
      return text + rest;
    }
    const { read, none } = types[type], limits = least === undefined ? null : [Number(least), Number(highest)].sort((a, b) => a - b);
    const value = first === undefined ? limits && !Array.isArray(none) ? Math.max(limits[0], Math.min(limits[1], none)) : none : read(first);
    if (type in lists && inputs.filter(({ type }) => type in lists).length === most.lists) blame(`A program can take at most ${most.lists} lists.`, line, start);
    if (isPicture({ type }) && inputs.filter(isPicture).length === most.pictures) blame(`A program can take at most ${most.pictures} pictures.`, line, start);
    inputs.push(field({ name, type, value, limits, unit, text }));
    return { input: inputs.at(-1), rest };
  });
  const pictures = inputs.filter(isPicture), arrays = inputs.filter(({ type }) => type in lists), bound = [...pictures, ...arrays];
  const body = lines.map(line => {
    if (typeof line === "string") return line;
    const { input, rest } = line, i = bound.indexOf(input);
    return (i < 0 ? "" : place(i, pictures.length, arrays.length) + " ") + input.text + rest;
  }).join("\n");
  const settings = inputs.filter(input => !bound.includes(input));
  const initialize = [...settings.map(({ name, type }) => `${name} = ${types[type].set?.(name) ?? "settings." + name};`),
    ...arrays.map(({ name }) => `${name}Count = i32(settings.${name}Count);`)].join(" ") + " ";
  return {
    title, inputs, outputs, pictures, arrays, settings, fault, spot, starts, initialize, body, code: body + "\n" + tools,
    ports: Object.fromEntries(inputs.map(({ name, type, value }) =>
      [name, "input" in types[type].port ? input(types[type].port.input, value) : role("optional", types[type].port)])),
    also: Object.fromEntries(outputs.map(({ name, type }) => [name, { format: results[type].format, value: results[type].value(name) }])),
  };
}

const heads = [["name Ripples;", "The name of this card"], ["input gain: f32 = 1, 0 to 2;", "A port with its first value and its limits"]];
const kinds = [["f32 i32 bool vec2f vec3f vec4f color picture gray map array<f32>", "Types of ports"], ["gray", "How bright a picture is, as light"],
  ["map", "The numbers of a picture, as painted or stored"]];
const colors = [["toScreen(color)", "Its screen colors, from 0 to 1"], ["toLight(color)", "Back again, for maps too"]];
const paints = `fn toScreen(color: vec4f) -> vec4f { return vec4f(displayRGB(color.rgb / max(color.a, 1e-5)), color.a); }
fn toLight(color: vec4f) -> vec4f { return vec4f(linearRGB(color.rgb) * color.a, color.a); }`;

export function language({ taken, tools, results, hint, words, place, most = { pictures: 16, lists: 8 } }) {
  const known = new Map(), setup = { rules: rulesOf(taken, results), tools: tools + "\n" + paints, results, place, most };
  const help = [...heads, ...results ? [["output glow: picture;", "One more output"]] : [], ...kinds, ...words, ...colors];
  function program(code) {
    if (known.size === 64 && !known.has(code)) known.delete(known.keys().next().value);
    if (!known.has(code)) known.set(code, read(code, setup));
    return known.get(code);
  }
  return {
    program,
    judge(text, shader) {
      const made = program(text);
      if (made.fault) return { message: made.fault.split("\n")[0], place: made.spot };
      const verdict = check(shader(made), made.body, hint), line = verdict?.place?.[0];
      return made.starts.has(line) ? { ...verdict, place: [line, made.starts.get(line)] } : verdict;
    },
    page: () => ui.textEditor("source", { language: "wgsl", help,
      page: { width: 264, size: 12, monospace: true, wrap: false, footer: false, rows: 4, hint: "Edit code…" } }),
  };
}

const flat = new Map();
function evenly(value) {
  if (!flat.has(value)) {
    if (flat.size === 64) flat.clear();
    flat.set(value, createTexture({ width: 1, height: 1, format: "r32f" }, [value]));
  }
  return flat.get(value);
}

export function feed({ settings, pictures, arrays }, values) {
  const given = {};
  for (const { name, type } of settings) {
    if (values[name] === null) return null;
    given[name] = types[type].give?.(values[name]) ?? values[name];
  }
  const buffers = arrays.map(({ name, type }) => {
    const value = values[name] ?? [], [, width, lay] = lists[type];
    given[name + "Count"] = value.length;
    return Float32Array.from(value.length ? lay(value) : Array(width).fill(0));
  });
  const images = pictures.map(({ name, type, value }) =>
    type === "picture" ? values[name] : levels[type](values[name]) ?? (value === undefined ? null : evenly(value)));
  return { settings: given, images, lists: buffers };
}

export const startsOf = made => feed(made, Object.fromEntries(made.inputs.map(({ name, type, value }) => [name, isPicture({ type }) ? null : value])));
export const fieldsOf = made => pack(startsOf(made).settings).fields;

export function row(context, { name, type, value: start, options }, width = 264) {
  const port = context.ports[name], { read, parts } = types[type];
  if (!read || isPicture({ type })) {
    const { value } = port;
    return ui.labelValue("", type in lists ? value && String(value.length) : instruments.extent(value, type in levels) ?? start?.toString());
  }
  if (type === "bool") return instruments.bank(name, [false, true], { width });
  if (type === "color") return instruments.colorField(context, name, { width });
  if (!parts) return instruments.scaleField(context, name, { width, ...options });
  const each = width / parts.length, room = 20;
  return ui.row(parts.map((label, i) => instruments.numberFace(context, name, { width: each, height: 34, inlineEntry: true, path: [i], ...options }, (p, { value, color, entry, unit, text }) => {
    p.well(0, 0, each, 34);
    p.text(8, 22, label, instruments.low, 12, "start");
    p.number(value, { x: room, width: each - room - 8, size: 15, slots: 1, compact: true, color, entry, unit, token: text });
  })), { gap: "joined" });
}
