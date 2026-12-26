import { clamp, input, instruments, texture, ui, union, vector, type Picture, type Port, type Vector2 } from "@gemma/core";
import { most, widest } from "./pass.ts";

const side = (n: number) => clamp(Math.round(n), 1, widest());
export function pixels(size: Picture | Vector2): Vector2;
export function pixels(size: Picture | Vector2 | null): Vector2 | null;
export function pixels(size: Picture | Vector2 | null): Vector2 | null {
  return size && ("texture" in size ? [size.texture.width, size.texture.height] : [side(size[0]), side(size[1])]);
}

export const sizePort = input(union(vector(2), texture()), [1920, 1080], "The width and height of the new picture, in pixels, or a picture to take them from.");
export function sizeField(context: { readonly config: object; readonly ports: { readonly size: Port<Picture | Vector2> } }) {
  const size = instruments.sample(context, "size");
  return size && "texture" in size ? ui.readout(instruments.extent(size))
    : ui.row(["Width", "Height"].map((label, i) => ui.number("size", { path: [i], label, min: 1, max: most, step: 1 })), { gap: "joined" });
}
