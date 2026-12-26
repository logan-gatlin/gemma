import type { Numbers, Picture, Size, Table } from "@gemma/core";
import { passes, shaderOf, whole, type Passes, type PixelShader } from "./pass.ts";
import { feed, isPicture, language, structOf, type Fed, type Program } from "./program.ts";

type Given = Fed | null;
export type Inputs = Table<Given>;
type Sized<T> = T extends { readonly size: Numbers } ? "size" : { [K in keyof T]: T[K] extends Picture ? K : never }[keyof T];
type Open<T> = { [K in keyof T]: null extends T[K] ? Extract<T[K], Picture> extends never ? K : never : never }[keyof T];
export interface Answer { readonly image: Picture; readonly [output: string]: Picture }
type Answered<T> = null extends T[keyof T] ? [Sized<T>] extends [never] ? Answer | null : [Open<T>] extends [never] ? Answer : Answer | null : Answer;
type Shape = Pick<Passes, "corners"> & Pick<PixelShader, "net" | "format">;

const tools = `fn look(picture: texture_2d<f32>, at: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, at / size, 0.0); }
fn toPixel(position: vec2f) -> vec2f { return 0.5 * size + vec2f(position.x, -position.y); }
fn fromMiddle(at: vec2f) -> vec2f { return vec2f(at.x - 0.5 * size.x, 0.5 * size.y - at.y); }
var<private> size: vec2f;`;
export const { program, judge, page } = language({
  results: {
    texture: { adds: "var<private> NAME: vec4f;", format: "rgba16f", value: whole },
    f32: { adds: "var<private> NAME: f32;", format: "r32f", value: name => `vec4f(${name}, 0, 0, 1)` },
    vec2f: { adds: "var<private> NAME: vec2f;", format: "rg32f", value: name => `vec4f(${name}, 0, 1)` },
  },
  tools, taken: ["resize", "at", "size", "smoothly", "toPixel", "fromMiddle", "draw"], hint: "Expected fn draw(at: vec2f) -> vec4f",
  place: i => `@group(0) @binding(${i + 2})`,
  words: [["at", "This pixel, from the top left"], ["size", "Width and height in pixels"], ["look(image, at)", "The color of a texture there"],
    ["toPixel(position)", "From the middle to a pixel"], ["fromMiddle(at)", "The other way around"]],
});

export const codeOf = (made: Program, shape: Shape = {}) => shaderOf({
  ...shape, code: made.code, struct: structOf("PassSettings", ["size: vec2f", ...made.fields]), initialize: "size = settings.size; " + made.initialize, also: made.also,
});

export const drawn = (made: Program, { numbers, ...given }: NonNullable<ReturnType<typeof feed>>, { width, height }: Size, shape: Shape = {}): Answer =>
  passes({ ...shape, ...given, width, height, code: codeOf(made, shape), also: made.also, numbers: Float32Array.of(width, height, 0, 0, ...numbers) });

export function shaded<const T extends Inputs>(code: string, inputs: T, shape?: Shape): Answered<T>;
export function shaded(code: string, inputs: Inputs, shape?: Shape) {
  const made = program(code), { fault, textures, arrays } = made, { size } = inputs;
  if (fault !== null) throw fault;
  if (size === null || arrays.some(({ name }) => inputs[name] === null)) return null;
  const given = feed(made, inputs);
  if (!given) return null;
  if (size === undefined) {
    if (!textures.length) throw TypeError("A shader without a texture needs a size: [width, height]");
    const first = textures.map(({ name }) => inputs[name]).find(isPicture);
    return first ? drawn(made, given, first.texture, shape) : null;
  }
  if (!Array.isArray(size) || size.length !== 2) throw TypeError("size has to be [width, height]");
  return drawn(made, given, { width: size[0], height: size[1] }, shape);
}

export const pass = <const T extends Inputs>(code: string, inputs: T): Answered<T> => shaded(code, inputs);
