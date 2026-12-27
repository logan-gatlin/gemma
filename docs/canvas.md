# Canvas

Use `canvas` from `@gemma/ui` to draw on the face with a pen, including labels, controls and previews of values.

```js drawn
import { input, number } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";

export default {
  name: "Level",
  inputs: { level: input(number({ min: 0, max: 1, unit: "%" }), 0.5) },
  display: ({ level }) => plate(
    canvas(212, 80, p => {
      const x = 20 + 172 * (level ?? 0);
      p.rect(0, 0, 212, 80, "glass");
      p.path([[20, 24], [192, 24]], { stroke: "faint", width: 10 });
      if (level !== null) {
        p.path([[20, 24], [x, 24]], { stroke: "#6db8ff", width: 10 });
        p.circle(x, 24, 7, "bright");
      }
      p.show(level, 20, 44, 172, 24, { type: number({ unit: "%" }) });
    }),
    field("level")
  ),
};
```

At 50 % the dot sits at x = 106, halfway along the line. A cable carrying `null` leaves only the track and the empty readout.

### canvas(width, height, paint)

Make a box of this size in pixels. `paint` gets a pen, called `p` here.

For a drawing that fills the space the card gives it, use [`gp.canvas`](boxes.md#gp-canvas).

Count right and down from the top left. Later shapes cover earlier ones. A drawing holds up to 4096 shapes.

Try these examples inside `canvas(96, 56, p => { … })`. The pen uses the same [look](#look) for shapes and values.

### p.rect(x, y, width, height, look?, inside?)

Draw a rectangle. Pass a function as `inside` to clip what it draws to the rectangle.

```js metal
p.rect(10, 10, 76, 36, "hole", () => {
  p.circle(48, 46, 28, "#6db8ff");
});
```

### p.circle(x, y, radius, look?, inside?)

Draw a circle centered on `x` and `y`. Use `inside` to clip to the circle.

```js metal
p.circle(48, 28, 21, "brass");
p.circle(48, 28, 12, "screw");
```

### p.path(way, look?)

Draw a path from a list of points or the text of an SVG path’s `d` attribute. Give a line a `stroke`. Its ends are round.

```js glass
p.path([[9, 38], [30, 18], [56, 38], [87, 12]], {
  stroke: "cable", width: 4,
});
```

### p.show(value, x, y, width?, height?, look?)

Center a value in a rectangle and return the position and scale used to show it.

```js glass
p.show(0.5, 0, 0, 96, 56, { unit: "%", size: 22 });
```

| Value | What appears |
| --- | --- |
| Text | Wrapped lines where space allows, then an ellipsis. SVG markup appears as text. To draw the picture, use [`gp.svg(markup)`](boxes.md#gp-svg). |
| Number | The number as in a field. |
| Boolean | A lamp, on or off. |
| `null` | A dash, or in a larger space the reason the node is waiting or failed. |
| Cable color | A patch of color over checks when transparent. |
| Texture, drawing, sound or mesh | A preview as large as fits. A drawing uses its [bounds](drawings.md#bounds). |
| Other list or record | A short description such as “3 books”. |

The returned `box` is `[x, y, width, height]`. Use `at(point)` to place a mark on the face at a point measured from the middle of the value. Use `from(place)` for the reverse. `scale` gives face pixels per pixel of the value.

## Look

Pass a fill by itself, or an object with any of these fields.

| Field | Effect |
| --- | --- |
| `fill`, `stroke` | A color or material for the interior and outline. In `p.show` they draw the background. |
| `width` | Line width, initially 1. |
| `radius`, `opacity` | Round corners and set opacity from 0 to 1. |
| `lift`, `glow` | Raise the shape to cast a shadow or spread light around it. |
| `color` | Color of text, a lamp, a key or a handle. |
| `size`, `align`, `font` | Size and alignment of a value. Use `"start"`, `"center"` or `"end"`. Use `font: "code"` for fixed-width letters. |
| `unit` | Format a number in `p.show`, for example `{ unit: "%" }`. |
| `type` | A type such as `number({ unit: "%" })` or a port name. The value looks and responds like a field. |
| `id` | A stable name for text that moves while the user edits it. |
| `onPress`, `onRightPress`, `onDrag`, `cursor` | [Respond to the mouse](actions.md). |

## Colors and materials

Use CSS colors such as `"#ff7a5c80"` with opacity, cable colors such as `[1, 0.5, 0]` or a gradient such as `["#ffffff", "#000000", 90]`. A gradient starts top to bottom and its number turns it.

The named colors adapt to glass, paper and metal to stay legible.

| Name | Use |
| --- | --- |
| `"bright"`, `"quiet"`, `"faint"` | Main text, secondary text and fine lines. |
| `"hand"`, `"cable"`, `"fault"` | User settings, incoming values and errors. |
| `"x"`, `"y"`, `"z"` | The three axes. |
| `"glass"`, `"paper"`, `"hole"` | A display, an editable field or a recess in metal. |
| `"steel"`, `"brass"`, `"screw"` | Metal. On a stroke it becomes a rod or wire. |
| `"handle"` | A grip for dragging. |
| `"key"`, `"down"` | A button at rest or pressed. |
| `"knob"` | A dial pointing to a number. |
| `"wheel"` | A color wheel with white in the center. |

## Scales and labels

These helpers belong to `@gemma/ui`.

| Function | Use |
| --- | --- |
| `travel(name, target, ms?)` | Move a number smoothly toward a target over 300 ms by default. Name each movement. |
| `steady(value, fits?)` | Keep a scale still during a drag. It keeps its earlier value while `fits(former)` is true. |
| `words(value, unit?)` | Format a value as `p.show` would, such as “20 %”, “1:05” or “#FF8800”. |
| `roundUp(number)` | Round a scale end up to the next of 1, 2, 5, 10, 20, 50 and so on. |
