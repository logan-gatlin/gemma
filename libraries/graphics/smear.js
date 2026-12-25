import { fold } from "./blur.js";
import { pass } from "./pass.js";

const most = 24;
const codeOf = moved => fold + moved + `fn draw(at: vec2f) -> vec4f {
  whole = vec2f(textureDimensions(image0));
  var sum = vec4f(0);
  for (var i = 0.5; i < settings.count; i += 1.0) {
    sum += textureSampleLevel(image0, smoothly, fold(moved(at, settings.span * (i / settings.count - 0.5))), 0.0);
  }
  return sum / settings.count;
}`;

export function smearer(moved) {
  const code = codeOf(moved);
  return (image, length, settings) => {
    if (!(length > 0)) return image;
    const { width, height } = image.texture, turns = Math.max(1, Math.ceil(Math.log(length + 1) / Math.log(most)));
    const count = Math.ceil((length + 1) ** (1 / turns));
    let soft = image;
    for (let turn = 0; turn < turns; turn++)
      soft = pass({ width, height, images: [soft], code, settings: { ...settings, count, span: count ** -turn } });
    return soft;
  };
}
