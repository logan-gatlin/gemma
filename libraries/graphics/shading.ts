import type { Numbers, Picture, Table } from "@gemma/core";
import { passes, type Passes } from "./pass.ts";

type Given = Picture | number | boolean | Numbers | readonly Numbers[] | Float32Array | null;
type List = Float32Array | readonly Numbers[];
export interface Shading { readonly size: Picture | Numbers; readonly inputs?: Table<Given>; readonly code: string }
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

const taken = new Set([...places, ...common]), vectors: Record<number, string> = { 2: "vec2f", 3: "vec3f", 4: "vec4f" }, brief = 64;
const isList = (type: string) => type.startsWith("array"), isBrief = (type: string) => type.endsWith(`, ${brief}>`);
const isPicture = (value: Given): value is Picture | null => value === null || typeof value === "object" && "texture" in value;

const listOf = (item: string, { length }: List) => `array<${item}${length <= brief && ["vec3f", "vec4f"].includes(item) ? ", " + brief : ""}>`;
function typeOf(name: string, value: Given) {
  if (isPicture(value)) return "picture";
  if (typeof value === "number") return "f32";
  if (typeof value === "boolean") return "bool";
  if (ArrayBuffer.isView(value)) return listOf("f32", value);
  if (Array.isArray(value) && !value.length) return listOf("vecNf", value);
  const [first] = Array.isArray(value) ? value : [], row = vectors[first?.length];
  if (typeof first === "number" && vectors[value.length]) return vectors[value.length];
  if (Array.isArray(first) && row && value.every(({ length }) => length === first.length)) return listOf(row, value as List);
  throw TypeError(typeof first === "number" ? `${name} holds ${value.length} numbers. A vector has 2 to 4 of them, and a list goes in as Float32Array.from(${name})`
    : `${name} has to be a picture, a number, true or false, a vector or a list of vectors`);
}

const known = new Map<string, { readonly code: string; readonly initialize: string }>();
function written(code: string, types: readonly (readonly [name: string, type: string, value: Given])[]) {
  const key = types.map(([name, type]) => name + ":" + type).join() + "\n" + code;
  let made = known.get(key);
  if (!made) {
    const wrong = types.find(([name]) => taken.has(name));
    if (wrong) throw TypeError(`The name ${wrong[0]} is taken. Choose another one`);
    const [oldest] = known.keys();
    if (known.size === 256) known.delete(oldest);
    const pictures = types.filter(([, type]) => type === "picture"), lists = types.filter(([, type]) => isList(type)).sort(([, a], [, b]) => Number(isBrief(b)) - Number(isBrief(a)));
    const plain = types.filter(type => !pictures.includes(type) && !lists.includes(type));
    known.set(key, made = {
      code: [code, tools, paints,
        ...pictures.map(([name], i) => `@group(0) @binding(${i + 2}) var ${name}: texture_2d<f32>;`),
        ...lists.map(([name, type], i) => `@group(0) @binding(${pictures.length + i + 2}) var<${isBrief(type) ? "uniform" : "storage"}> ${name}: ${type}; var<private> ${name}Count: i32;`),
        ...plain.map(([name, type]) => `var<private> ${name}: ${type};`)].join("\n"),
      initialize: ["size = settings.size;", ...plain.map(([name, type]) => `${name} = settings.${name}${type === "bool" ? " != 0" : ""};`),
        ...lists.map(([name]) => `${name}Count = i32(settings.${name}Count);`)].join(" ") + " ",
    });
  }
  return made;
}

function laid(value: List, type: string) {
  const flat = ArrayBuffer.isView(value), wide = flat ? 1 : value[0]?.length === 2 ? 2 : 4;
  const data = new Float32Array((isBrief(type) ? brief : Math.max(1, value.length)) * wide);
  if (flat) data.set(value);
  else value.forEach((row, i) => data.set(row, i * wide));
  return data;
}

export function shaded<A extends string = never>({ size, inputs = {}, code, ...more }: Shading & Pick<Passes<A>, "also" | "net" | "format" | "corners">) {
  const [width, height] = "texture" in size ? [size.texture.width, size.texture.height] : size;
  const given = Object.entries(inputs).map(([name, value]) => [name, typeOf(name, value), value] as const);
  const images: (Picture | null)[] = [], blocks: Float32Array[] = [], lists: Float32Array[] = [], settings: Record<string, number | Numbers> = { size: [width, height] };
  for (const [name, type, value] of given) {
    if (isPicture(value)) images.push(value);
    else if (typeof value !== "object") settings[name] = Number(value);
    else if (isList(type)) {
      (isBrief(type) ? blocks : lists).push(laid(value as List, type));
      settings[name + "Count"] = value.length;
    } else settings[name] = value as Numbers;
  }
  return passes({ width, height, images, blocks, lists, settings, ...written(code, given), ...more });
}

export function pass({ size, inputs, code, ...rest }: Shading) {
  const [odd] = Object.keys(rest);
  if (odd) throw TypeError(`pass takes size, inputs and code, but not ${odd}`);
  if (!(size as Partial<Picture> | undefined)?.texture && !Array.isArray(size)) throw TypeError("pass needs a size, which is a picture or [width, height]");
  return shaded({ size, inputs, code }).image;
}
