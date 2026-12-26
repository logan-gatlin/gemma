import { input, instruments, texture, ui, union, vector, type Picture, type Port, type Vector2 } from "@gemma/core";
import { most, widest } from "./pass.ts";

const less: ((kind: string, said: string) => void) | undefined = Reflect.get(globalThis, Symbol.for("gemma.less"));
export function pixels(size: Picture | Vector2): Vector2;
export function pixels(size: Picture | Vector2 | null): Vector2 | null;
export function pixels(size: Picture | Vector2 | null): Vector2 | null {
  if (!size) return null;
  if ("texture" in size) return [size.texture.width, size.texture.height];
  const [width, height] = size.map(Math.round), side = widest(), share = side / Math.max(width, height);
  if (share >= 1) return [width, height];
  const small: Vector2 = [Math.max(1, Math.round(share * width)), Math.max(1, Math.round(share * height))];
  less?.("size", `This graphics card draws pictures up to ${side} pixels a side, so ${width} × ${height} became ${small.join(" × ")}`);
  return small;
}

export const extent = (picture: Picture | null | undefined) => picture ? pixels(picture).join(" × ") : "—";

export const sizePort = input(union(vector(2, { names: ["Width", "Height"], min: 1, max: most, step: 1 }), texture()), [1920, 1080], "The width and height of the new picture, in pixels, or a picture to take them from.");
export function sizeField(context: { readonly config: object; readonly ports: { readonly size: Port<Picture | Vector2> } }) {
  const size = instruments.sample(context, "size");
  return size && "texture" in size ? ui.readout(instruments.extent(size))
    : ui.row(["Width", "Height"].map((label, i) => ui.number("size", { path: [i], label })), { gap: "joined" });
}
