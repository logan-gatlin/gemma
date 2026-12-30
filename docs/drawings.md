# Drawings

A path describes a shape with lines and curves.
A drawing paints paths in layers, from back to front.
The path and drawing functions come from `@gemma/graphics`.

```ts drawn {"output":"seal"}
import { rgba, type Color } from "@gemma/core";
import { drawings, ellipse, type Drawing } from "@gemma/graphics";

type Row = { ink: Color | null };
type Result = { seal: Drawing | null };

export default class Seal {
  static meta = { name: "Seal" };
  ink = rgba(0.8, 0.2, 0.1);
  execute(given: readonly Row[]): Result[] {
    return given.map(({ ink }) => {
      if (ink === null) return { seal: null };
      const path = ellipse({ width: 180, height: 180 });
      const fill = {
        gradient: "Linear", from: [0, -90], to: [0, 90],
        stops: [[0, 1, 0.7, 0.3, 1], [1, 1, 1, 1, 1]],
      } as const;
      const stroke = { paint: ink, width: 8, dash: [16, 8] };
      const layers = [{ path, fill }, { path, stroke }];
      return { seal: drawings.from(layers) };
    });
  }
}
```

Seal uses the same circular path twice.
The lower layer fills it with a gradient.
The upper layer draws a dashed rim in the input color, so Ink affects only the rim.

## Paths

A `Path` has the form `{ contours: [{ closed, knots }] }`.
Each contour is a continuous line.
The direction of a contour affects the fill.
An inner contour running opposite the outer one creates a hole.
Overlapping regions with the same winding stay filled.

| Function | Result |
| --- | --- |
| `polyline(points, closed?)` | Straight segments between successive points. |
| `through(points, closed?)` | A smooth curve through the points. |
| `rectangle({ position, width, height, cornerRadius })` | A rectangle centered at `position`, by default `[0, 0]`. |
| `ellipse({ position, width, height })` | An ellipse, or a circle for equal dimensions. |
| `polygon({ position, width, height, sides, cornerRadius })` | A polygon with the first corner at the top. |
| `line({ position, width, height })` | A segment from lower left to upper right for positive dimensions. |
| `knot(place, into?, out?)` | A contour point with two curve handles specified as offsets from the point. |
| `together(paths)` | A single path containing all the contours. |

## Path measurements and operations

Geometry operations expect paths and point lists without gaps.
[`dense`](execute.md#dense) checks incoming lists before an operation such as `measure(dense(outline))`.

### measure(path)

Returns the total `length`, a `ring` flag, and two functions, `at(distance)` and `slice(from, to)`.
Distances wrap around a single closed contour of positive length.
On other paths, `at` clamps to the endpoints.

For `const m = measure(path)`, `m.at(m.length / 2)` samples the midpoint by distance along the path.
A sample has `position`, `tangent`, `normal`, and `distance`.
The tangent runs along the curve and the normal is perpendicular to it.

An empty path gives a `null` sample.
A path consisting of one point gives its position with `null` for both directions.
`slice` returns the part of the path between two distances.

| Function | Result |
| --- | --- |
| `outline(path, { width, cap, join })` | A closed path around the stroke. |
| `dash(path, pattern, offset?)` | One contour per dash. |
| `flatten(path, tolerance?)` | A list of `{ closed, points }` for the contours. |
| `bounds(value)` | `[left, bottom, right, top]` of a path or drawing, or `null`. |
| `transformed(value, transform)` | A copy of a path or drawing with a [transform](scenes.md#transforms) applied, such as `transforms.from({ rotation: 30 })` from `@gemma/core`. |

## Layers

A [`Drawing`](types.md#drawing) holds a list of layers.

### drawings.from(layers)

Returns a drawing with the layers in back-to-front order.
Each layer pairs a `path` with a `fill`, a `stroke`, or both.
A fill applies to closed contours.
The constructor supplies defaults for omitted stroke options.

### fill

A color or a gradient.
A gradient stop contains five numbers in order, `[fraction, red, green, blue, opacity]`.

A `"Linear"` gradient changes along the line from `from` to `to`.
For a `"Radial"` gradient, `from` is the center and `to` is a point on the rim.

### stroke

An outline with a `width` and a `paint`, either a color or a gradient.
A stroke on a cable includes all four of these options.

| Field | Meaning | Default |
| --- | --- | --- |
| `cap` | Shape at the ends, `"Flat"`, `"Round"`, or `"Square"`. | `"Flat"` |
| `join` | Shape at corners, `"Sharp"`, `"Round"`, or `"Cut"`. | `"Sharp"` |
| `dash` | Alternating lengths of ink and gaps, such as `[16, 8]`. | `[]` |
| `offset` | Distance the pattern shifts along the line. | `0` |

### layersOf(drawing)

Returns the layers with each layer’s path pieces combined into one path.

### paint(drawings, { width, height, scale, center })

Renders a list of drawings into a [texture](textures.md).
Width and height are in pixels.
`scale` gives the number of pixels per drawing unit.
`center` is the drawing point at the center of the texture.

## Text as shapes

```ts drawn {"output":"sign"}
import { assemble, cut, drawings, silhouette, typeset, type Drawing, type Path } from "@gemma/graphics";

type Row = { text: string | null };
type Result = { sign: Drawing | null; outline: Path | null };

export default class Lettering {
  static meta = { name: "Lettering" };
  text = "Open";
  execute(given: readonly Row[]): Result[] {
    return given.map(({ text }) => {
      if (text === null) return { sign: null, outline: null };
      const layout = typeset({
        text, size: 72, weight: "Medium", align: "Center",
        position: [0, 0], tracking: 0, leading: 1.25,
      });
      const pieces = cut(layout, "Letters", [1, 0.8, 0.5, 1]);
      const letters = assemble(pieces);
      const outline = silhouette(pieces);
      const stroke = { paint: [0.1, 0.05, 0, 1], width: 2 } as const;
      const layers = [...letters.layers, { path: outline, stroke }];
      return { sign: drawings.from(layers), outline };
    });
  }
}
```

Lettering produces a painted sign and an unpainted path.
The last layer uses the same path to draw the sign’s dark outline.

### typeset(options)

Lays out text at a position and size.
`weight` accepts `"Regular"`, `"Medium"`, or `"Bold"`.
`align` accepts `"Left"`, `"Center"`, or `"Right"`.
`tracking` sets the letter spacing and `leading` sets the line spacing.

| Function | Result |
| --- | --- |
| `cut(layout, by, color)` | Pieces grouped by `"Letters"`, `"Words"`, or `"Lines"`. Each has `text`, `position`, and `drawing`. |
| `assemble(pieces)` | A drawing of all the pieces. |
| `silhouette(pieces)` | The pieces as one path. |
