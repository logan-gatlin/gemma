# Boxes

A box contains text, an image, a drawing, or other boxes.
The `gp` functions in `@gemma/core` create boxes and arrange them with flexbox.
The TypeScript type is `Box`.

```ts drawn {"values":{"city":"Frankfurt am Main"}}
import { gp } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class Departure {
  static meta = { name: "Departure" };
  city = "Berlin";
  platform = "7";
  display() {
    const { city, platform } = this;
    const sign = gp.row().width(212).gap(12).padding(12).bg("#122745")
      .color("#ffffff").rounded(8).children([
        gp.text(city).fontSize(20).flex1().truncate(),
        gp.text(platform).fontSize(24),
      ]);
    return plate(sign, field("city"), field("platform"));
  }
}
```

Each method returns the box, so calls can be chained.
In Departure, the platform number keeps its width.
The city name takes the remaining space and ends with an ellipsis when it is too long.

## Contents

| Function | Result |
| --- | --- |
| `gp.div()` | A column of children. |
| `gp.row()` | A row of children centered vertically. |
| `gp.text(words)` | Text that wraps onto additional lines. |
| `gp.svg(markup, { width, height }?)` | Inline SVG, by default 212 × 100 pixels. |
| `gp.image(texture, { width, height })` | A texture displayed at the given size. |

SVG and image dimensions are whole numbers from 1 to 1024 pixels.

| Method | Effect |
| --- | --- |
| `.child(box)` | Adds one box, string, or number. |
| `.children(list)` | Adds children in order. |
| `.id(name)` | Identifies a box across changes to the face. |
| `.edit(name, options?)` | Makes text or a number editable. Options follow the [type](types.md), including `min`, `max`, `step`, and `unit` for numbers or `hint` for text. |

In an editor, Enter commits and moves down.
Tab advances to the next field.
Pasted text retains tabs and line breaks.

Boxes support [mouse events](press_and_drag.md) through `.onPress`, `.onRightPress`, and `.onDrag`.
The [`.ports` and `.port` methods](plate_and_ports.md) position cable ends.

## Size and position

Lengths accept numbers in pixels, strings with `px`, `rem`, or `%` units, and `"auto"`.

| Method | Effect |
| --- | --- |
| `.width(n)` | Sets the width. |
| `.height(n)` | Sets the height. |
| `.size(w, h?)` | Sets both dimensions. One argument gives a square. |
| `.minWidth(n)` | Sets a lower bound on width. |
| `.sizeFull()` | Fills the parent. |
| `.padding(x, y?)` | Sets horizontal and vertical padding. One argument applies to all edges. |
| `.paddingX(n)` | Sets left and right padding. |
| `.gap(n)` | Sets the space between children. |
| `.flex()` | Arranges children side by side. |
| `.flex1()` | Takes a share of the remaining space with a starting size of zero. |
| `.grow(n?)` | Sets the share of extra space, by default 1. |
| `.shrink(n?)` | Sets the shrink factor when space is short, by default 1. |
| `.itemsCenter()` | Centers children across the row or column. |
| `.justifyCenter()` | Centers children along the row or column. |
| `.center()` | Centers children in both directions. |
| `.relative()` | Establishes a reference for positioned children. |
| `.absolute()` | Places the box outside the normal flow. |
| `.left(n)` | Sets the offset from the left edge. |
| `.right(n)` | Sets the offset from the right edge. |
| `.top(n)` | Sets the offset from the top edge. |
| `.bottom(n)` | Sets the offset from the bottom edge. |
| `.inset(n)` | Sets the same offset from all four edges. |

## Appearance

| Method | Effect |
| --- | --- |
| `.bg(color)` | Fills the background with a color or `gp.linear` gradient. |
| `.border(n, color)` | Draws a border of the given thickness and color. |
| `.rounded(n)` | Sets the corner radius. |
| `.opacity(n)` | Sets opacity from 0 to 1. |
| `.overflowHidden()` | Clips content outside the box. |
| `.color(color)` | Sets text color. The default contrasts with the background. |
| `.fontSize(n)` | Sets text size. |
| `.fontFamily(name)` | Selects a typeface. |
| `.truncate()` | Fits text on one line with an ellipsis when necessary. |
| `.hover(look)` | Applies a style under the pointer, as in `.hover(box => box.bg("#ffffff"))`. |
| `.active(look)` | Applies a style while pressed. |
| `.style(object)` | Sets additional styles by their [GPUI](https://www.gpui.rs) names. |

## Canvas layout

```ts drawn
import { gp, type Vector2 } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class Mark {
  static meta = { name: "Mark" };
  point: Vector2 = [1, 1];
  display() {
    const { point } = this;
    const map = gp.canvas(({ draw, width, height }) => {
      const view = gp.view({ width, height }, 24);
      draw.rect(0, 0, width, height, { fill: "#122745" });
      draw.line(0, height / 2, width, height / 2, { color: "#8093af" });
      draw.circle(...view.at(point), 5, { fill: "#ffc52e" });
    }, { width: 212, height: 96 }).size(212, 96);
    return plate(map, field("point"));
  }
}
```

At 24 pixels per unit, the point `[1, 1]` lies 24 pixels right of center and 24 pixels above the horizontal line.

### gp.canvas(paint, { width, height }?)

Creates a drawing box.
The callback receives `{ draw, width, height }`.

By default the box fills the space its parent allocates.
A method such as `.size(212, 96)` reserves space in the layout.
The `width` and `height` options on `gp.canvas` supply initial dimensions for the first frame.
Without those options the drawing stays blank until Gemma measures the box.

## Drawing commands

Positions increase right and down from the top left.
Colors are hex strings such as `"#ff7a5c"` or `"#ff7a5c80"` with opacity.
Shadows have the form `{ color, blur, x, y }`.

### draw.rect(x, y, width, height, look?)

Draws a rectangle.
The look can include `fill`, `radius` for rounded corners, `stroke` and `strokeWidth` for the outline, and `shadow`.

```ts draw
draw.rect(10, 10, 76, 36, {
  fill: "#122745", radius: 8,
  stroke: "#6db8ff", strokeWidth: 3,
});
```

### draw.circle(x, y, radius, look?)

Draws a circle centered at `[x, y]`.
It accepts `fill`, `stroke`, `strokeWidth`, and `shadow`.

```ts draw
draw.circle(48, 28, 18, {
  fill: "#ffc52e",
  shadow: { x: 2, y: 3, blur: 4, color: "#12274566" },
});
```

### draw.line(x1, y1, x2, y2, look?)

Draws a segment between two points.
The option `round: true` rounds both ends.

```ts draw
draw.line(16, 40, 80, 16, {
  color: "#122745", width: 8, round: true,
});
```

### draw.path(d, look?)

Draws an SVG path with `fill`, `stroke`, `strokeWidth`, and `round` options.
The option `nonzero: true` applies the nonzero winding rule where contours overlap.

```ts draw
draw.path("M10 40 Q48 -22 86 40 Z", {
  fill: "#6db8ff", stroke: "#122745", strokeWidth: 2,
});
```

### draw.text(words, x, y, look?)

Draws text on the baseline `y`.
The `align` values `"start"`, `"middle"`, and `"end"` place the corresponding part of the text at `x`.
The `digits` option gives digits equal widths.
A `maxWidth` limit truncates long text with an ellipsis.

```ts draw
draw.text("07:45", 48, 36, {
  align: "middle", color: "#122745",
  size: 22, bold: true, digits: true,
});
```

### draw.image(texture, x, y, width, height, { opacity }?)

Stretches a texture to fill the rectangle.

## Colors and paths

### gp.linear(from, to, angle?)

Returns a top-to-bottom gradient.
An angle of 90 degrees turns it left to right.

```ts piece
gp.div().size(160, 36).rounded(8)
  .bg(gp.linear("#122745", "#6db8ff", 90))
```

| Function | Result |
| --- | --- |
| `gp.hex(color)` | A cable color as text. `gp.hex([1, 0.5, 0, 1])` gives `"#ff8000ff"`. |
| `gp.fade(color, share)` | A color with opacity. |
| `gp.blend(from, to, share)` | A mix of two colors. |
| `gp.trail(points, closed?)` | An SVG path through the points. |
| `gp.oval(middle, across, up?)` | An oval around the center with horizontal and vertical radii. |

## Coordinates

### gp.view(room, scale, center?)

Maps coordinates with positive y pointing up into a rectangle `{ x, y, width, height }` on the face.
The scale is in pixels per unit.
The point `center`, by default `[0, 0]`, maps to the middle of the rectangle.

The returned view converts a point to face coordinates with `at(point)`.
The inverse `from(place)` gives the point under a position on the face.

```ts draw
const view = gp.view({ width, height }, 16);
draw.line(0, 28, 96, 28, { color: "#8093af" });
draw.line(48, 0, 48, 56, { color: "#8093af" });
draw.circle(...view.at([1, 1]), 5, { fill: "#7546ad" });
```

### gp.fit(size, room, rim?, center?)

Fits a size such as `[640, 480]` into the available rectangle while preserving the aspect ratio.
The margin `rim` is in pixels.
The returned view also includes `box`, the fitted rectangle `[x, y, width, height]`.

```ts draw
const view = gp.fit([640, 480], { width, height }, 4);
draw.rect(...view.box, { fill: "#122745" });
```
