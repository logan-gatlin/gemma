---
after: faces, parts
---

# Drawing

After this page you can draw anything on the face of a node: shapes, lines, pictures and words, at exact places or in boxes that find their place by themselves.

There are two ways. On a canvas you say for everything where it goes, in numbers. With boxes you say what stands beside what, and Gemma finds the places. Both can be mixed.

## Draw on a canvas

```step steps/thermometer-1
```

`gp.canvas` calls your function with a `draw`, and `draw` can put shapes on the face. This one draws a white tube and a red ball.

`x` counts from the left and `y` from the top. What is drawn later lies on top. So the ball covers the end of the tube.

`ui.fixed` makes a [part](parts.md#ui-fixed-width-height-drawing) of the drawing, 212 wide and 84 high.

## Draw a value

```step steps/thermometer-2
```

`place` turns a temperature into an `x`. The red bar ends there.

`Math.max` and `Math.min` keep the bar in the tube when it is hotter than 40 degrees. What goes beyond the edge of the part is cut off.

## Lines and words

```step steps/thermometer-3
```

A loop draws a mark for every five degrees. Every fourth one is longer and has a number.

`align: "middle"` puts the middle of the number at `x`. The `y` of a text is the line on which the letters stand.

## Light and shadow

```step steps/thermometer-4
```

`gp.linear` is a color that goes from one to another, from top to bottom. The shadow lets the glass stand out a little from the ground.

```bench nodes/thermometer heat=-11
```

## Everything a canvas can draw

### gp.canvas(paint, { width, height })

Makes a drawing out of a function that gets `draw`, `width` and `height`.

Without a size it is as large as the place in which it stands. The function draws at once. It can't wait for anything.

One canvas holds up to 4096 shapes. Many small lines of one color can go into a single path.

### draw.rect(x, y, width, height, { fill, stroke, strokeWidth, radius, shadow })

Draws a rectangle with its top left corner at `x` and `y`.

`fill` is the color inside, `stroke` the color of the edge, and `strokeWidth` is how thick the edge is. `radius` makes the corners round. `shadow` is an object with `color`, `blur`, and how far it is moved as `x` and `y`.

### draw.circle(x, y, radius, { fill, stroke, strokeWidth, shadow })

Draws a circle around `x` and `y`.

### draw.line(x1, y1, x2, y2, { color, width, round })

Draws a straight line.

It is white and 1 thick when you say nothing else. `round: true` makes its ends round.

### draw.path(d, { fill, stroke, strokeWidth, round, nonzero })

Draws any shape, written like the `d` of a path in SVG.

```node nodes/moon phase=0.12
```

```js nodes/moon#lightOn
```

The lit part of the moon has two edges. `A` draws an arc: the first one goes down along the rim, the second one back up along the shadow.

The fill of a path is a plain color. It can't be a `gp.linear`. Where a path crosses itself, a hole is left, and `nonzero: true` fills it.

### draw.text(x, y, words, { color, size, align, bold, digits, maxWidth })

Writes words that stand on the line `y`.

`align` is `"start"`, `"middle"` or `"end"`. `digits: true` makes all digits equally wide, so that a running number doesn't tremble. Words that are longer than `maxWidth` are cut off with a "…".

### draw.image(picture, x, y, width, height, { opacity })

Draws a picture that came over a cable or was made with [`createTexture`](pictures.md#createtexture-size-samples).

The picture is stretched to this size. [Pictures](pictures.md#look-at-a-picture-on-the-face) has an example.

### draw.checks(x, y, width, height, size)

Draws a grey checkerboard, as a ground for pictures that one can see through.

## Colors

A color is a text such as `"#ff7a5c"`. Two more digits say how much one sees of it: `"#00000040"` is a black that lets most of the ground through.

### gp.linear(from, to, angle)

A color that goes from `from` to `to`.

Without an angle it goes from top to bottom. 90 is from left to right.

### gp.hex(color)

Turns a [color](light.md#colors) from a cable into such a text.

`gp.hex([1, 0.5, 0])` is `"#ff8000"`. The numbers are used as they are.

### gp.fade(color, share)

Makes a color more transparent. `gp.fade("#ffffff", 0.25)` is `"#ffffff40"`.

### gp.blend(from, to, share)

Mixes two colors. With 0 it is the first one, with 1 the second.

## From numbers to places

A curve, a map or a picture has its own numbers, and they rarely are pixels. In most of them y goes up, but on a face it goes down. These functions carry a point from the one to the other.

### gp.view(room, scale, center)

Puts numbers onto a part of the face: `center` in its middle, x to the right and y up.

`room` is `{ width, height }`, with `x` and `y` when it doesn't begin at the corner. `scale` is how many pixels a 1 is long. `center` is [0, 0] when you don't say it. What you get has

- `at([x, y])`, the place on the face for a point,
- `from([x, y])`, the point for a place on the face,
- `scale` and `center`,
- `matrix`, the same as the six numbers of `matrix(…)` in SVG.

The first step of [Hands](hands.md#press) draws and reads a place with it.

### gp.fit(size, room, rim, center)

Does the same for something of a known size, as large as it fits into the room.

`size` is `[width, height]`, or a picture's `texture`. `rim` is how much stays free at the edges. The result has one thing more: `box`, the place of the whole thing as `[x, y, width, height]`.

### gp.within(place, room, rim)

Pushes a place back into the room when it lies outside.

## Help for paths

### gp.trail(points, closed)

Makes the text of a path from a list of points, each as `[x, y]`.

`gp.trail([[0, 0], [10, 5], [20, 0]])` is `"M0 0L10 5L20 0"`. With `true` at the end the path goes back to its beginning.

### gp.oval(middle, across, up)

Makes the text of a path around an oval. Without `up` it is a circle.

### gp.point(place)

Writes a point as a piece of a path: `gp.point([1.234, 5])` is `"1.23 5"`.

### gp.round(number)

Rounds to two digits behind the point. Short numbers make short paths.

### gp.roundUp(number, steps)

Gives the next larger number of the row 1, 2, 5, 10, 20, 50 and so on.

With `steps` the row is another one: `[1, 2, 4]` makes it 1, 2, 4, 10, 20, 40.

It is good for scales. When the largest value is 37, a scale up to `gp.roundUp(37)`, which is 50, has room for it.

## Boxes

```bench nodes/ticket
```

In this drawing no place is written as a number. A ticket is a row of two boxes. The left one takes the room that the right one leaves. In it stand four texts, one below the other.

```js nodes/ticket#ticket
```

```js nodes/ticket#line
```

A box is made by one of these functions. After that you add methods with a dot: what is in it, how large it is, how it looks. Every method gives the box back, so the next one can follow.

### gp.div()

An empty box. What is put in stands below each other.

### gp.row()

A box in which things stand side by side, all at the same middle.

### gp.text(words)

A box with a text. The text goes on in the next line when the box is too narrow.

### gp.svg(markup, { width, height })

A box with a picture that is written as SVG.

The box is as large as `width` and `height` say, up to 1024. Both are whole numbers.

```js
gp.svg(arrow, { width: 18, height: 40 })
```

### gp.image(picture, { width, height, density })

A box with a picture from a cable.

It has its size from `width` and `height` too. `density` says how many pixels of the picture are kept for each unit. It is 2, so that the picture stays sharp when somebody zooms in a little.

### .child(box)

Puts a box, a text or a canvas into another box.

A canvas can have boxes on it too.

### .children(list)

Puts in several, one after the other.

### Size and place

A size is a number, a share such as `"50%"`, or `"auto"`.

| Method | What it does |
| --- | --- |
| `.width(n)`, `.height(n)`, `.size(w, h)` | how large the box is. `size(20)` is a square |
| `.sizeFull()` | as large as the box around it |
| `.minWidth(n)`, `.maxWidth(n)` | the least and the largest width |
| `.padding(x, y)`, `.paddingX(n)` | room between the edge and what is inside |
| `.margin(x, y)` | room around the box |
| `.gap(n)` | room between the things inside |
| `.flex()` | puts the things inside side by side |
| `.itemsCenter()`, `.justifyCenter()` | puts them in the middle, across the row or along it |
| `.center()` | all three at once: what is inside stands in the middle |
| `.flex1()` | takes the room that the others leave, no matter how much is inside |
| `.grow(n)`, `.shrink(n)` | how much of the free room it takes, and how much it gives up when room is missing |
| `.absolute()` | takes the box out of the row. It stands at an exact place then |
| `.left(n)`, `.right(n)`, `.top(n)`, `.bottom(n)` | how far it is from this edge |
| `.inset(n)` | all four at once |
| `.relative()` | marks the box from whose edges the `.absolute()` ones inside it are measured |

### Look

| Method | What it does |
| --- | --- |
| `.bg(color)` | the color of the ground, also a `gp.linear` |
| `.border(n, color)` | an edge, `n` thick |
| `.rounded(n)` | round corners |
| `.opacity(n)` | from 0, not to be seen, to 1 |
| `.overflowHidden()` | cuts off what goes beyond the box |
| `.color(color)` | the color of the text |
| `.fontSize(n)` | the size of the text |
| `.fontFamily(name)` | the font: `"Adwaita Sans"` is the usual one, `"Noto Sans"` is in the titles, `"Cascadia Mono"` is for code |
| `.truncate()` | keeps the text on one line and cuts it off with a "…" |
| `.ports({ input, output, at })` | puts ports beside the box, as [`ui.ports`](faces.md#ui-ports-part-input-output-at) does beside a part |
| `.id(name)` | a name by which Gemma knows the box again when the face is drawn anew. Without it the place among the others counts |
| `.style(object)` | everything else, in the words of [GPUI](https://www.gpui.rs), the toolkit with which Gemma draws |

The other methods are for the mouse. They are in [Hands](hands.md).
