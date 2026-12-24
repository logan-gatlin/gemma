import { line, measure } from "@gemma/graphics";

export default {
  outputs: { result: any() },
  execute() {
    const contour = line({ width: 300, height: 400 }), progress = 0.6;
    const ruler = measure(contour), end = ruler.length * progress;
    const drawn = ruler.slice(0, end);
    const { position, tangent: [x, y] } = ruler.at(end);
    const normal = [-y, x];
    return { result: [drawn.knots.map(knot => knot.slice(0, 2)), position, normal] };
  },
};
