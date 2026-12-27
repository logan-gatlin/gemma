# Boxes

Use `gp` from `@gemma/core` to lay out boxes on a face with flexbox, the same system a browser uses for rows and columns.

```js drawn {"settings":{"city":"Frankfurt am Main"}}
import { gp, setting, string } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default {
  name: "Departure",
  settings: {
    city: setting(string(), "Berlin"),
    platform: setting(string(), "7"),
  },
  display({ city, platform }) {
    const sign = gp.row().width(212).gap(12).padding(12).bg("#122745")
      .color("#ffffff").rounded(8).children([
        gp.text(city ?? "").fontSize(20).flex1().truncate(),
        gp.text(platform ?? "").fontSize(24),
      ]);
    return plate(sign, field("city"), field("platform"));
  },
};
```

Each method returns the box, so you can chain calls. Try changing Berlin to Frankfurt am Main. The platform keeps its space. The city takes the remaining width and ends with an ellipsis if necessary.

## Contents

| Function | What it makes |
| --- | --- |
| `gp.div()` | A box with children below each other. |
| `gp.row()` | A box with children side by side. |
| `gp.text(words)` | Text that wraps to the next line. |
| `gp.svg(markup, { width, height }?)` | An SVG picture up to 1024 pixels in either dimension. |
| `gp.image(texture, { width, height })` | A texture from a cable. |

| Method | Effect |
| --- | --- |
| `.child(box)` | Add a box or text. |
| `.children(list)` | Add several in order. |
| `.id(name)` | Keep a stable name across changes to the face. |
| `.edit(name, options?)` | Let the user edit text or a number with the options of its [type](types.md). Enter commits and moves down, Tab moves to the next field. Paste preserves tabs and line breaks. |

Use [mouse handlers](actions.md) for clicks and drags. Use [`.ports` or `.port`](plate.md) to place cables.

## Size and position

Sizes can be numbers, percentages such as `"50%"` or `"auto"`.

| Method | Effect |
| --- | --- |
| `.width(n)` | Set the box width. |
| `.height(n)` | Set its height. |
| `.size(w, h?)` | Set the dimensions together. |
| `.minWidth(n)` | Set a lower bound on width. |
| `.sizeFull()` | Fill the parent. |
| `.padding(x, y?)` | Leave room inside the edges. |
| `.paddingX(n)` | Leave room on the left and right. |
| `.gap(n)` | Space children apart. |
| `.flex()` | Arrange children side by side. |
| `.flex1()` | Take the remaining space. |
| `.grow(n?)` | Set the share of extra room this box takes. |
| `.shrink(n?)` | Set how much room this box gives up when space is short. |
| `.itemsCenter()` | Center across the row or column. |
| `.justifyCenter()` | Center along the row or column. |
| `.center()` | Center in both directions. |
| `.relative()` | Give children a reference for exact placement. |
| `.absolute()` | Place a child outside the normal flow. |
| `.left(n)` | Place the box relative to the left edge. |
| `.right(n)` | Place it relative to the right edge. |
| `.top(n)` | Place it relative to the top edge. |
| `.bottom(n)` | Place it relative to the bottom edge. |
| `.inset(n)` | Set the distance from every edge. |

## Appearance

| Method | Effect |
| --- | --- |
| `.bg(color)` | Fill the background with a color or `gp.linear` gradient. |
| `.border(n, color)` | Add an edge of this thickness. |
| `.rounded(n)` | Round the corners. |
| `.opacity(n)` | Set opacity from 0 to 1. |
| `.overflowHidden()` | Clip anything outside the box. |
| `.color(color)` | Set text color. By default, text is dark on a light background and light on a dark one. |
| `.fontSize(n)` | Set the text size. |
| `.fontFamily(name)` | Choose a typeface. |
| `.truncate()` | Keep text on one line, ending with an ellipsis if needed. |
| `.hover(look)` | Change the box under the pointer, as in `.hover(box => box.bg("#ffffff"))`. |
| `.active(look)` | Apply a change while pressed. |
| `.style(object)` | Set other styles using [GPUI](https://www.gpui.rs) names. |

## Draw in a box

```js drawn
import { gp, input, vector } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default {
  name: "Mark",
  inputs: { point: input(vector(2), [1, 1]) },
  display({ point }) {
    const map = gp.canvas(({ draw, width, height }) => {
      const view = gp.view({ width, height }, 24);
      draw.rect(0, 0, width, height, { fill: "#122745" });
      draw.line(0, height / 2, width, height / 2, { color: "#8093af" });
      if (point) draw.circle(...view.at(point), 5, { fill: "#ffc52e" });
    }, { width: 212, height: 96 }).size(212, 96);
    return plate(map, field("point"));
  },
};
```

The mark should be 24 pixels right of center and 24 above the horizontal line.

### gp.canvas(paint, { width, height }?)

Draw at exact pixel positions. The callback gets `{ draw, width, height }`.

By default the box fills the space its parent gives it. In a stack of fields, reserve space for it with `.size(212, 96)`. Give `gp.canvas` the same `width` and `height` to draw on the first frame. Without those options the drawing stays blank until Gemma measures the box.

Use hex colors such as `"#ff7a5c"` or `"#ff7a5c80"` with opacity. A shadow has `{ color, blur, x, y }`.

## Drawing commands

Try these commands in the callback of `gp.canvas` with `{ width: 96, height: 56 }`. Positions count right and down from the top left.

### draw.rect(x, y, width, height, look?)

Fill a rectangle. Set `radius` for rounded corners, `stroke` and `strokeWidth` for an outline and `shadow` for a shadow.

```js draw
draw.rect(10, 10, 76, 36, {
  fill: "#122745", radius: 8,
  stroke: "#6db8ff", strokeWidth: 3,
});
```

### draw.circle(x, y, radius, look?)

Place a circle by its center. It takes `fill`, `stroke`, `strokeWidth` and `shadow`.

```js draw
draw.circle(48, 28, 18, {
  fill: "#ffc52e",
  shadow: { x: 2, y: 3, blur: 4, color: "#12274566" },
});
```

### draw.line(x1, y1, x2, y2, look?)

Connect two points. Set `round: true` to round both ends.

```js draw
draw.line(16, 40, 80, 16, {
  color: "#122745", width: 8, round: true,
});
```

### draw.path(d, look?)

Draw an SVG path. Use `fill`, `stroke`, `strokeWidth` and `round`. Set `nonzero: true` to fill crossings that would leave holes.

```js draw
draw.path("M10 40 Q48 -22 86 40 Z", {
  fill: "#6db8ff", stroke: "#122745", strokeWidth: 2,
});
```

### draw.text(words, x, y, look?)

Put text on the baseline `y`. Use `align` to start, center or end the text at `x` with `"start"`, `"middle"` or `"end"`.

```js draw
draw.text("07:45", 48, 36, {
  align: "middle", color: "#122745",
  size: 22, bold: true, digits: true,
});
```

Use `digits` for equal-width digits and `maxWidth` to end long text with an ellipsis.

### draw.image(texture, x, y, width, height, { opacity }?)

Stretch a texture to fill this rectangle.

## Colors and paths

### gp.linear(from, to, angle?)

Make a top-to-bottom gradient. Turn it 90 degrees for left to right.

```js piece
gp.div().size(160, 36).rounded(8)
  .bg(gp.linear("#122745", "#6db8ff", 90))
```

| Function | Result |
| --- | --- |
| `gp.hex(color)` | A cable color as text. `gp.hex([1, 0.5, 0])` gives `"#ff8000"`. |
| `gp.fade(color, share)` | A color with opacity. |
| `gp.blend(from, to, share)` | A mix of two colors. |
| `gp.trail(points, closed?)` | An SVG path through the points. |
| `gp.oval(middle, across, up?)` | An oval around the center with horizontal and vertical radii. |

## Coordinates

### gp.view(room, scale, center?)

Map your own coordinates into `{ x, y, width, height }`, with y going up. Use `scale` pixels per unit and put `center` in the middle.

Call `at(point)` for a place on the face and `from(place)` for the point under the pointer.

```js draw
const view = gp.view({ width, height }, 16);
draw.line(0, 28, 96, 28, { color: "#8093af" });
draw.line(48, 0, 48, 56, { color: "#8093af" });
draw.circle(...view.at([1, 1]), 5, { fill: "#7546ad" });
```

### gp.fit(size, room, rim?)

Fit a known size such as `[640, 480]` into the available space, leaving a margin of `rim` pixels. The view also gives `box`, the fitted `[x, y, width, height]`.

```js draw
const view = gp.fit([640, 480], { width, height }, 4);
draw.rect(...view.box, { fill: "#122745" });
```
