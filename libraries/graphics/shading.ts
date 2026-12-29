import { foresee } from "./foresee.ts";
import { texture, type Numbers, type Picture, type PictureSource, type Table, type Vector2 } from "@gemma/core";
import { isPicture, passes, shaderOf, take, whole, type Passes, type PixelShader } from "./pass.ts";
import { feed, framed, language, packed, structOf, type Fed, type Program } from "./program.ts";
import { pixels } from "./size.ts";

type Given = Fed | PictureSource | null | undefined;
export type Inputs = Table<Given>;
type Sized<T> = T extends { readonly size: Numbers } ? "size" : { [K in keyof T]-?: T[K] extends PictureSource ? K : never }[keyof T];
type Open<T> = { [K in keyof T]-?: null extends T[K] ? Extract<T[K], PictureSource> extends never ? K : never : never }[keyof T];
export interface Answer { readonly image: Picture; readonly [output: string]: Picture }
type Answered<T> = [Extract<T[keyof T], null | undefined>] extends [never] ? Answer : [Sized<T>] extends [never] ? Answer | null : [Open<T>] extends [never] ? Answer : Answer | null;
type Shape = Pick<Passes, "corners"> & Pick<PixelShader, "net" | "format">;

const tools = `fn look(picture: texture_2d<f32>, at: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, at / size, 0.0); }
${framed}
@group(0) @binding(1) var smoothly: sampler;`;
export const { program, diagnose, running, sourceType } = language({
  results: {
    texture: { holds: "vec4f", format: "rgba16f", room: 8, value: whole },
    f32: { holds: "f32", format: "r32f", room: 4, value: name => `vec4f(${name}, 0, 0, 1)` },
    vec2f: { holds: "vec2f", format: "rg32f", room: 8, value: name => `vec4f(${name}, 0, 1)` },
  },
  tools, begin: "size = gemmaSettings.size;", taken: ["resize", "at", "draw"], hint: "Expected fn draw(at: vec2f) -> vec4f",
  place: i => `@group(0) @binding(${i + 2})`,
  words: [["at", "This pixel, from the top left"], ["size", "Width and height in pixels"], ["look(image, at)", "The color of a texture there"],
    ["toPixel(position)", "From the middle to a pixel"], ["fromMiddle(at)", "The other way around"]],
});

export const codeOf = ({ code, fields, also }: Program, shape: Shape = {}, watch?: boolean) => shaderOf({ ...shape, code, struct: structOf("GemmaSettings", ["size: vec2f", ...fields]), also }, watch);

export const foreseePass = (codes: () => readonly string[], shape?: Shape) => foresee(() => codes().map(code => codeOf(program(code), shape)));

const isRecord = (value: unknown) => typeof value === "object" && value !== null && !isPicture(value);
export function shaded<const T extends Inputs>(code: string, inputs: T, shape?: Shape): Answered<T>;
export function shaded(code: string, handed: Inputs, shape: Shape = {}) {
  const made = program(code), { fault, textures } = made, inputs: Record<string, Given> = { ...handed }, { size } = inputs;
  if (fault !== null) throw fault;
  for (const { name } of textures) if (isRecord(inputs[name])) inputs[name] = take(texture(), inputs[name], name);
  const given = size === null ? null : feed(made, inputs);
  if (!given) return null;
  if (size === undefined && !textures.length) throw TypeError("A shader without a texture needs a size: [width, height]");
  if (size !== undefined && !(Array.isArray(size) && size.length === 2 && size.every(Number.isFinite))) throw TypeError("size has to be [width, height]");
  const room = pixels(size as Numbers as Vector2 | undefined ?? textures.map(({ name }) => inputs[name]).find(isPicture) ?? null);
  return room && passes({ ...shape, ...given, width: room[0], height: room[1], code: watch => codeOf(made, shape, watch), also: made.also, numbers: packed(made, given.numbers, [...room, 0, 0]) });
}

export function pass<const T extends Inputs>(code: string, inputs: T): Answered<T> {
  const free = program(code).textures.filter(({ name }) => Object.hasOwn(inputs, name) && inputs[name] === undefined);
  return shaded(code, free.length ? { ...inputs, ...Object.fromEntries(free.map(({ name }) => [name, null])) } : inputs);
}
