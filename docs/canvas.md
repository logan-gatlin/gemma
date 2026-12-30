# Canvas

A `canvas` from `@gemma/ui` is a fixed-size box for drawing shapes, controls, and value previews on a node’s face.
A pen draws the contents in order, with later shapes covering earlier ones.

```ts drawn
import type { Percent } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";

type Row = { level: Percent | null };

export default class Level {
  static meta = { name: "Level" };
  level = 0.5;
  execute(_given: readonly Row[]) {
    return [];
  }
  display({ level }: Row) {
    return plate(
      canvas(212, 80, p => {
        const x = 20 + 172 * (level ?? 0);
        p.rect(0, 0, 212, 80, "glass");
        p.path([[20, 24], [192, 24]], { stroke: "faint", width: 10 });
        if (level !== null) {
          p.path([[20, 24], [x, 24]], { stroke: "#6db8ff", width: 10 });
          p.circle(x, 24, 7, "bright");
        }
        p.show(level, 20, 44, 172, 24, { unit: "%" });
      }),
      field("level")
    );
  }
}
```

The level meter spans x = 20 to x = 192.
At 50 % the dot is halfway along the track at x = 106.
A `null` input leaves the track and the empty readout.
Level needs the input for its face alone, so `execute` returns an empty list.

### canvas(width, height, paint)

Creates a box with the given dimensions in pixels.
The `paint` callback receives a `Pen` from `@gemma/ui`.
Coordinates increase to the right and down from the top left.
A drawing can contain up to 4096 shapes.

The pen uses the same [look](#look) for shapes and values.
[`gp.canvas`](boxes.md#gp-canvas) supports drawings sized by the surrounding layout.

### p.rect(x, y, width, height, look?, inside?)

Draws a rectangle.
The optional `inside` callback draws within the rectangle’s clipping boundary.

```ts metal
p.rect(10, 10, 76, 36, "hole", () => {
  p.circle(48, 46, 28, "#6db8ff");
});
```

### p.circle(x, y, radius, look?, inside?)

Draws a circle centered at `[x, y]`.
The optional `inside` callback clips its drawing to the circle.

```ts metal
p.circle(48, 28, 21, "brass");
p.circle(48, 28, 12, "screw");
```

### p.path(way, look?)

Draws a path from a list of points or the text of an SVG path’s `d` attribute.
A `stroke` gives the line round ends.

```ts glass
p.path([[9, 38], [30, 18], [56, 38], [87, 12]], {
  stroke: "cable", width: 4,
});
```

### p.show(value, x, y, width?, height?, look?)

Centers a value in a rectangle and returns the placement used to display it.

```ts glass
p.show(0.5, 0, 0, 96, 56, { unit: "%", size: 22 });
```

| Value | Display |
| --- | --- |
| Text | Wrapped lines ending in an ellipsis when space runs out. SVG appears as text. [`gp.svg(markup)`](boxes.md#gp-svg) renders the image. |
| Number | A formatted number with its unit, such as 20 % or 1:05. |
| Boolean | A lamp, on or off. |
| `null` | A dash or, in a larger space, the reason the node is waiting or failed. |
| Cable color | A patch of color with checks visible through transparency. |
| Texture, drawing, sound, or mesh | A preview fitted to the available space. A drawing fits by its [bounds](drawings.md#bounds). |
| Other list or record | A description such as “3 books”. |

The returned `box` is `[x, y, width, height]`.
The `scale` gives face pixels per pixel of the value.
`at(point)` maps a point relative to the center of the value to a position on the face.
`from(place)` performs the inverse mapping.

## Drawing between ticks

A generator function can split a long drawing into smaller pieces.
At each `yield`, Gemma can pause the drawing to run the simulation.
The previous drawing and its controls stay on screen until the new drawing is complete.

```ts drawn
import { canvas, plate } from "@gemma/ui";

export default class Wave {
  amplitude = 28;
  display() {
    const { amplitude } = this;
    return plate(canvas(212, 86, function* (p) {
      const points: [number, number][] = [];
      for (let x = 0; x <= 200; x++) {
        const y = 43 - amplitude * Math.sin(x * Math.PI / 50);
        points.push([6 + x, y]);
        if (x % 50 === 49) yield;
      }
      p.path(points, { stroke: "#6db8ff", width: 2 });
    }));
  }
}
```

The wave uses the same amplitude from start to finish.
Since `execute` can run between two calls to the generator, a drawing that reads a mutable array from `this` needs a copy if the contents must stay fixed.
For example, `const samples = this.samples.slice()` captures a list of numbers before the drawing starts.

Ordinary callbacks run to completion.
A long callback or a long stretch of work between yields can delay the next tick.

## Look

A look can be a single fill or an object with appearance and interaction options.
The TypeScript types are `Tint` and `Look` from `@gemma/ui`.

| Field | Effect |
| --- | --- |
| `fill`, `stroke` | Interior and outline colors or materials. In `p.show` they draw the background. |
| `width` | Line width, by default 1. |
| `radius`, `opacity` | Corner radius and opacity from 0 to 1. |
| `lift`, `glow` | A raised shape with a shadow, or light around the shape. |
| `color` | Color of text, a lamp, a key, or a handle. |
| `size`, `align`, `font` | Value size and alignment (`"start"`, `"center"`, or `"end"`). The `"code"` font has fixed-width characters. |
| `unit` | Number formatting for `p.show`, as in `{ unit: "%" }`. |
| `type` | A name such as `"level"` embeds that field with its editing behavior. |
| `id` | Stable name for text that moves during editing. |
| `onPress`, `onRightPress`, `onDrag`, `cursor` | [Mouse interactions](press_and_drag.md), as in `onPress: () => ({ amount: 50 })`. |

## Colors and materials

A tint can be a CSS color such as `"#ff7a5c80"`, a cable color such as `[1, 0.5, 0, 1]`, or a gradient such as `["#ffffff", "#000000", 90]`.
A gradient runs top to bottom by default.
Its angle rotates that direction.

Named colors adapt to glass, paper, and metal.

| Name | Use |
| --- | --- |
| `"bright"`, `"quiet"`, `"faint"` | Main text, secondary text, and fine lines. |
| `"hand"`, `"cable"`, `"fault"` | Local values, incoming values, and errors. |
| `"x"`, `"y"`, `"z"` | The three axes. |
| `"glass"`, `"paper"`, `"hole"` | A display, an editable field, or a recess in metal. |
| `"steel"`, `"brass"`, `"screw"` | Metal. On a stroke it becomes a rod or wire. |
| `"handle"` | A grip for dragging. |
| `"key"`, `"down"` | A button at rest or pressed. |
| `"knob"` | A dial pointing to a number. |
| `"wheel"` | A color wheel with white in the center. |

## Scales and labels

These functions come from `@gemma/ui`.

| Function | Result |
| --- | --- |
| `travel(name, target, ms?)` | A number moving smoothly toward the target over 300 ms by default. The name identifies the movement. |
| `steady(value, fits?)` | A stable value during a drag. The previous value stays in effect while `fits(former)` is true. |
| `words(value, unit?)` | Text formatted as in `p.show`, such as “20 %”, “1:05”, or “#FF8800”. |
| `roundUp(number)` | A scale limit rounded up to the next value in 1, 2, 5, 10, 20, 50, and so on. |
