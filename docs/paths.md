---
after: execute, pictures
---

# Paths and drawings

After this page you can write nodes that make a shape, paint it, change a drawing that comes along a cable, and show it on the face.

A picture is made of pixels. A drawing is made of lines and colors, so it is sharp at every size. The node Cel makes a picture of it.

The point `[0, 0]` is the middle. x goes to the right and y goes up. On the sheet of a Cel, one step is one pixel.

The functions on this page are imported from `@gemma/graphics`, which comes with Gemma.

## Make a path

```graph
star: nodes/star arms=5
paint: Paint
cel: Cel
star.path -> paint.path
paint.drawing -> cel.drawing0
```

```js nodes/star#corners
```

```js nodes/star#execute
```

A path says where the lines run, and nothing about their color. The node Paint adds the color. The port of the star says `path()`. This is a [kind of value](types.md) like `number()`, but it comes from `@gemma/graphics` too.

A path is made of contours. A contour is one line, drawn without lifting the pen. The star has one. The letter "i" has two.

### polyline(points, closed)

Makes a path with straight sides from a list of points.

With `true` the last point is joined to the first. Paint can fill a closed contour, and it can only draw the line of an open one.

### through(points, closed)

Makes a path that goes through all points without a corner.

```graph
hills: nodes/hills width=1200
paint: Paint
hills.path -> paint.path
```

```js nodes/hills#execute
```

### Ready shapes

| Function | Which path it makes |
| --- | --- |
| `rectangle({ position, width, height, cornerRadius })` | a rectangle, with round corners when you want them |
| `ellipse({ position, width, height })` | a circle or an ellipse |
| `polygon({ position, width, height, sides, cornerRadius })` | as many corners as `sides` says, with the first one at the top |
| `line({ position, width, height })` | a straight line from the bottom left to the top right |

`position` is the middle of the shape. Without it the shape lies at `[0, 0]`. `cornerRadius` can be left out too.

### together(paths)

Makes one path from a list of paths.

So one layer can paint them all at once, like the rays of the sun below.

### knot(place, into, out)

Makes one point of a contour, with a handle on each side.

With knots you shape a bend by hand. Then you write the path yourself: `{ contours: [{ closed: true, knots: [...] }] }`.

`into` is the handle of the line that comes in, and `out` the one of the line that goes out. Both are counted from the place. Without a handle there is no bend on that side.

A contour inside another one makes a hole when it goes around the other way.

## Paint it yourself

```graph
sun: nodes/sun rays=12
cel: Cel
sun.drawing -> cel.drawing0
```

```js nodes/sun#sun
```

This node gives a finished drawing. Its port says `drawing()`, and it goes straight into the Cel.

A drawing is a record with a list of layers. The first layer lies at the back. Here the rays come first, and the disc lies on top of them.

| In a layer | What it is |
| --- | --- |
| `path` | where the lines run |
| `fill` | the color inside the closed contours |
| `stroke` | the look of the line |

A layer has a `fill`, a `stroke` or both. A stroke needs a `paint` and a `width`. The rest can be left out.

| In a stroke | What it is | Without it |
| --- | --- | --- |
| `paint` | the color of the line | |
| `width` | how thick the line is | |
| `cap` | the ends: `"Flat"`, `"Round"` or `"Square"` | `"Flat"` |
| `join` | the corners: `"Sharp"`, `"Round"` or `"Cut"` | `"Sharp"` |
| `dash` | how long the dashes and the gaps are, such as `[30, 20]` | a whole line |
| `offset` | how far the dashes are pushed along the line | 0 |

A color has three numbers, or four with an opacity. So a color from a cable fits as it is.

In the place of a color there can be a gradient, as in the disc of the sun.

| In a gradient | What it is |
| --- | --- |
| `gradient` | `"Linear"` or `"Radial"` |
| `from` | the place where it begins, or the middle of a radial one |
| `to` | the place where it ends, or a point on the rim of a radial one |
| `stops` | the colors: how far along each one lies, from 0 to 1, and then its numbers |

## Show it on the face

```js nodes/sun#view
```

### markup(drawing, { width, height, scale, center })

Writes a drawing as the inside of an SVG picture, for [`gp.svg`](drawing.md#gp-svg-markup-width-height).

- `width` and `height` are the size of the SVG picture.
- `scale` says how many pixels one step is. Without it, it is 1.
- `center` is the point of the drawing that lies in the middle. Without it, it is `[0, 0]`.

A node can also make a picture without a Cel. `picture([drawing], { width: 800, height: 600 })` gives one that fits into a port of the kind `texture()`. The list holds the drawings from back to front.

## Take a drawing in

```graph
sun: nodes/sun rays=9 size=220
pond: nodes/pond depth=0.6
cel: Cel
sun.drawing -> pond.drawing
pond.drawing -> cel.drawing0
```

```js nodes/pond#execute
```

The new drawing has all layers of the old one twice. At the back lies the mirror image, then the water, then the drawing as it came.

### bounds(drawing)

Gives the box around a drawing or a path: `[left, bottom, right, top]`.

The thickness of the lines counts. When there is nothing to see, it gives `null`.

### transformed(drawing, transform)

Gives a copy of a drawing or a path, moved, turned or scaled.

The transform [comes along a cable](types.md#transform-dimensions), or you make one with [`transforms.from`](scene.md#transforms):

| In `transforms.from` | What it does |
| --- | --- |
| `{ position: [100, 0] }` | 100 steps to the right |
| `{ rotation: 90 }` | a quarter turn against the clock |
| `{ scale: 2 }` | twice as large, seen from `[0, 0]` |
| `{ scale: [1, -1], pivot: [0, 50] }` | upside down, with the mirror at the height 50 |

### layersOf(drawing)

Gives the layers of a drawing with everything filled in.

Each stroke has all six fields, each color has four numbers, and the contours are in `layer.path.contours`. Use it when your node looks into a layer. A node that only hands the layers on, like the pond, takes `drawing.layers`.

## Walk along a path

```graph
star: nodes/star size=350
beads: nodes/beads gap=60
cel: Cel
star.path -> beads.path
beads.drawing -> cel.drawing0
```

```js nodes/beads#row
```

### measure(path)

Measures a path, so that you can find a place on it.

- `length` says how long all contours are together.
- `at(distance)` gives `{ position, tangent, normal, distance }`. The tangent is the direction in which the path runs there, and the normal points to its left. Behind the end you get the end. On a path of one closed contour it goes around again.
- `slice(from, to)` gives a piece of the path as a path.

A path of a single dot has a position, but its tangent and its normal are `null`. A path without a point has no place, and `at` gives `null`.

### More for paths

| Function | What it gives |
| --- | --- |
| `flatten(path, tolerance)` | the contours as `{ closed, points }`, with many short sides in the place of a bend. `tolerance` says how far they may miss it. Without it, it is 0.1. |
| `outline(path, { width, cap, join })` | the thick line as closed contours, so that it can be filled |
| `dash(path, [30, 20], offset)` | one contour for each dash |

## Where a drawing goes

| Node | What it does |
| --- | --- |
| Paint | makes a drawing of a path |
| Cel | lays drawings on a sheet, from back to front, and gives a picture |
| Text Layout | gives a text as a drawing and as a path |
| Pose | moves, turns and tints a drawing, or each one of a list |
| Instance | copies a drawing to many places |
| Wrap Drawing | sticks a drawing around a mesh |

A path does not fit into a Cel, because it has no color. Gemma then says "Drawing takes a list of drawings, not a path."

To save a drawing, choose "Export" in the menu of the node. Gemma puts a Cel beside the node and saves [the picture or the film](films.md#save-one-in-the-editor) that it makes.
