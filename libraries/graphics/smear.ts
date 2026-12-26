import type { Picture } from "@gemma/core";
import { fold } from "./blur.ts";
import { pass, type Shading } from "./shading.ts";

const most = 24;
const codeOf = (moved: string) => fold + moved + `fn draw(at: vec2f) -> vec4f {
  whole = size;
  var sum = vec4f(0);
  for (var i = 0.5; i < count; i += 1.0) {
    sum += textureSampleLevel(image, smoothly, fold(moved(at, span * (i / count - 0.5))), 0.0);
  }
  return sum / count;
}`;

export function smearer(moved: string) {
  const code = codeOf(moved);
  return (image: Picture, length: number, inputs: Shading["inputs"]) => {
    if (!(length > 0)) return image;
    const turns = Math.max(1, Math.ceil(Math.log(length + 1) / Math.log(most)));
    const count = Math.ceil((length + 1) ** (1 / turns));
    let soft = image;
    for (let turn = 0; turn < turns; turn++)
      soft = pass({ size: image, inputs: { ...inputs, image: soft, count, span: count ** -turn }, code });
    return soft;
  };
}
