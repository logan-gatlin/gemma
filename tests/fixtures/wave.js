import { through } from "@gemma/graphics";

export default class {
  static meta = { name: "Wave" };
  height = 100;
  static test = 'fields height:number; in height; out path:@graphics/shape.path';
  execute([{ height }]) {
    if (height === null) return [{ path: null }];
    const points = Array.from({ length: 9 }, (_, i) => [100 * i - 400, i % 2 ? height : -height]);
    return [{ path: through(points) }];
  }
}
