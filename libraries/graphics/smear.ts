import type { Numbers, Picture, Table } from "@gemma/core";
import { fold } from "./blur.ts";
import { foreseePass, pass } from "./shading.ts";

const most = 24;
const codeOf = (moved: string) => `input image: texture;
input count: f32;
input span: f32;
` + fold + moved + `fn draw(at: vec2f) -> vec4f {
  whole = size;
  var sum = vec4f(0);
  for (var i = 0.5; i < count; i += 1.0) {
    sum += textureSampleLevel(image, smoothly, fold(moved(at, span * (i / count - 0.5))), 0.0);
  }
  return sum / count;
}`;

export function smearer(moved: string) {
  const code = codeOf(moved);
  return (image: Picture, length: number, inputs: Table<number | Numbers>) => {
    foreseePass(() => [code]);
    if (!(length > 0)) return image;
    const turns = Math.max(1, Math.ceil(Math.log(length + 1) / Math.log(most)));
    const count = Math.ceil((length + 1) ** (1 / turns));
    let soft = image;
    for (let turn = 0; turn < turns; turn++)
      soft = pass(code, { ...inputs, image: soft, count, span: count ** -turn }).image;
    return soft;
  };
}
