import { measure, polyline, together } from "@gemma/graphics";

export default class Beads {
  gap = 40;
  static test = 'fields gap:number; in path:@graphics/shape.path gap; out path:@graphics/shape.path';
  execute(given) {
    return given.map(({ path, gap }) => {
      if (path === null || !(gap > 0)) return { path: null };
      const { length, at } = measure(path), count = length ? Math.floor(length / gap) + 1 : 0;
      const places = Array.from({ length: count }, (_, i) => at(i * gap).position);
      return { path: together(places.map(place => polyline([place]))) };
    });
  }
}
