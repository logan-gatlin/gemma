import { passes } from "./pass.js";

export const tools = `fn look(picture: texture_2d<f32>, at: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, at / size, 0.0); }
fn toPixel(position: vec2f) -> vec2f { return 0.5 * size + vec2f(position.x, -position.y); }
fn fromMiddle(at: vec2f) -> vec2f { return vec2f(at.x - 0.5 * size.x, 0.5 * size.y - at.y); }
var<private> size: vec2f;`;
export const paints = `fn toScreen(color: vec4f) -> vec4f { return vec4f(displayRGB(color.rgb / max(color.a, 1e-5)), color.a); }
fn toLight(color: vec4f) -> vec4f { return vec4f(linearRGB(color.rgb) * color.a, color.a); }`;
export const places = ["at", "size", "smoothly", "toPixel", "fromMiddle", "draw"];
export const common = `settings look toScreen toLight linearRGB displayRGB brightnessOf paintedOf abs acos all any asin atan atan2 ceil clamp cos cosh cross
  degrees determinant distance dot dpdx dpdy exp exp2 floor fract fwidth length log log2 max min mix modf normalize pow radians reflect refract round saturate select
  sign sin sinh smoothstep sqrt step tan tanh transpose trunc`.split(/\s+/);

const taken = new Set([...places, ...common]), vectors = { 2: "vec2f", 3: "vec3f", 4: "vec4f" }, brief = 64;
const isList = type => type.startsWith("array"), isBrief = type => type.endsWith(`, ${brief}>`);

const listOf = (item, { length }) => `array<${item}${length <= brief && ["vec3f", "vec4f"].includes(item) ? ", " + brief : ""}>`;
function typeOf(name, value) {
  if (value === null || value?.texture) return "picture";
  if (typeof value === "number") return "f32";
  if (typeof value === "boolean") return "bool";
  if (ArrayBuffer.isView(value)) return listOf("f32", value);
  if (Array.isArray(value) && !value.length) return listOf("vecNf", value);
  const [first] = Array.isArray(value) ? value : [], row = vectors[first?.length];
  if (typeof first === "number" && vectors[value.length]) return vectors[value.length];
  if (Array.isArray(first) && row && value.every(({ length }) => length === first.length)) return listOf(row, value);
  throw TypeError(typeof first === "number" ? `${name} holds ${value.length} numbers. A vector has 2 to 4 of them, and a list goes in as Float32Array.from(${name})`
    : `${name} has to be a picture, a number, true or false, a vector or a list of vectors`);
}

const known = new Map();
function written(code, types) {
  const key = types.map(([name, type]) => name + ":" + type).join() + "\n" + code;
  if (!known.has(key)) {
    const wrong = types.find(([name]) => taken.has(name));
    if (wrong) throw TypeError(`The name ${wrong[0]} is taken. Choose another one`);
    if (known.size === 256) known.delete(known.keys().next().value);
    const pictures = types.filter(([, type]) => type === "picture"), lists = types.filter(([, type]) => isList(type)).sort(([, a], [, b]) => isBrief(b) - isBrief(a));
    const plain = types.filter(type => !pictures.includes(type) && !lists.includes(type));
    known.set(key, {
      code: [code, tools, paints,
        ...pictures.map(([name], i) => `@group(0) @binding(${i + 2}) var ${name}: texture_2d<f32>;`),
        ...lists.map(([name, type], i) => `@group(0) @binding(${pictures.length + i + 2}) var<${isBrief(type) ? "uniform" : "storage"}> ${name}: ${type}; var<private> ${name}Count: i32;`),
        ...plain.map(([name, type]) => `var<private> ${name}: ${type};`)].join("\n"),
      initialize: ["size = settings.size;", ...plain.map(([name, type]) => `${name} = settings.${name}${type === "bool" ? " != 0" : ""};`),
        ...lists.map(([name]) => `${name}Count = i32(settings.${name}Count);`)].join(" ") + " ",
    });
  }
  return known.get(key);
}

function laid(value, type) {
  const wide = ArrayBuffer.isView(value) ? 1 : value[0]?.length === 2 ? 2 : 4;
  const data = new Float32Array((isBrief(type) ? brief : Math.max(1, value.length)) * wide);
  if (wide === 1) data.set(value);
  else value.forEach((row, i) => data.set(row, i * wide));
  return data;
}

export function shaded({ size, inputs = {}, code, ...more }) {
  const [width, height] = size.texture ? [size.texture.width, size.texture.height] : size;
  const given = Object.entries(inputs).map(([name, value]) => [name, typeOf(name, value), value]), images = [], blocks = [], lists = [], settings = { size: [width, height] };
  for (const [name, type, value] of given) {
    if (type === "picture") images.push(value);
    else if (isList(type)) {
      (isBrief(type) ? blocks : lists).push(laid(value, type));
      settings[name + "Count"] = value.length;
    } else settings[name] = type === "bool" ? Number(value) : value;
  }
  return passes({ width, height, images, blocks, lists, settings, ...written(code, given), ...more });
}

export function pass({ size, inputs, code, ...rest }) {
  const [odd] = Object.keys(rest);
  if (odd) throw TypeError(`pass takes size, inputs and code, but not ${odd}`);
  if (!size?.texture && !Array.isArray(size)) throw TypeError("pass needs a size, which is a picture or [width, height]");
  return shaded({ size, inputs, code }).image;
}
