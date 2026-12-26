import { clamp, input, instruments, texture, ui, union, vector } from "@gemma/core";
import { most, widest } from "./pass.js";

export const pixels = size => size && (size.texture ? [size.texture.width, size.texture.height] : size.map(n => clamp(Math.round(n), 1, widest())));

export const sizePort = input(union(vector(2), texture()), [1920, 1080], "The width and height of the new picture, in pixels, or a picture to take them from.");
export function sizeField(context) {
  const size = instruments.sample(context, "size");
  return size?.texture ? ui.readout(instruments.extent(size))
    : ui.row(["Width", "Height"].map((label, i) => ui.number("size", { path: [i], label, min: 1, max: most, step: 1 })), { gap: "joined" });
}
