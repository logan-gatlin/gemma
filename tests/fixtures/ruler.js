import { line, measure } from "@gemma/graphics";

export default class {
  static test = 'out result:unknown';
  execute() {
    const progress = 0.6, ruler = measure(line({ width: 300, height: 400 })), end = ruler.length * progress;
    const drawn = ruler.slice(0, end);
    const { position, normal } = ruler.at(end);
    return [{ result: [drawn.contours[0].knots.map(knot => knot.slice(0, 2)), position, normal] }];
  }
}
