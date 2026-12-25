---
after: faces
---

# Parts

After this page you can put together a face from ready parts: numbers, texts and choices, below and beside each other.

All parts are in `ui`, and you import it from `@gemma/core`. A part knows its input or its setting by name. It shows the value and changes it. You never write code for that.

## A number

```bench nodes/walk
```

### ui.number(name, options)

A field for a number. One can pull on it or type into it.

- Pull to the side, and the number runs. The farther the pointer is above or below the field, the finer it runs. With the Shift key it is ten times finer.
- Click the field, and you can type. The mouse wheel then turns the digit under the pointer.
- When a cable sets the input, the field turns into dark glass and only shows the number.

| Option | What it does |
| --- | --- |
| `format` | how the number is written, see below |
| `unit` | a word behind the number, such as "km" |
| `min`, `max` | the least and the largest number that a hand can set |
| `step` | how far the number jumps while one pulls |
| `span` | two numbers. A small ruler from one to the other stands in the field, and one can click into it |
| `label` | the word in the field. An input has none, because its name stands at the port |
| `size`, `width`, `height` | the size of the digits and of the field |
| `path` | the place in a list or an object, when the setting holds more than one number, such as `[2]` or `["low"]` |

`min` and `max` are only for the hand. A cable can bring any number, so `execute` still has to look at it. Walk gives nothing back when somebody walks at a speed of 0.

There are four ways to write a number:

| `format` | A value of | is written | and one can type |
| --- | --- | --- | --- |
| none | `1234.5` | `1234.5` | `1234.5`, `1.2e3` |
| `"integer"` | `7` | `7` | whole numbers |
| `"percentage"` | `0.2` | `20 %` | `20` or `20%` |
| `"duration"` | `13500` | `3:45:00` | `90s`, `1.5 min`, `1:30` |

The format changes only what one sees. The value of 20 % is 0.2, and the value of a time is always in seconds. `step` works for the first two.

## Several numbers in one input

```node nodes/distance
```

### ui.vector(name, labels, options)

One field beside the other, for an input that takes [several numbers](types.md#vector-length).

```js nodes/distance#display
```

There are as many fields as labels. The options are the ones of `ui.number`, and they count for every field.

## A value that one can only read

### ui.readout(value, options)

A line of dark glass with a value on it.

```js
ui.readout({ output: "time" }, { format: "duration", size: 24, height: 40 })
```

It takes a port or a value. `{ output: "time" }` and `{ input: "way" }` stand for a port, and then the port is put beside the line. Such a line can also show the color, the picture or the sound that is at the port. Any other value is only shown: a number, a text, a list or an object.

Its options are `format`, `unit`, `label`, `size`, `width` and `height`, as for a number. There are two more for the time when the value is `null`. `note` is a word that is shown then, and `fault` is a sentence in red. Without them the line has a dash.

## A line of text

```bench nodes/greeting name=Ada
```

### ui.textLine(name, { hint })

A line to type into.

`hint` is a grey text that shows while the line is empty.

When the text is the path of a file, `press` puts a small key with a folder at the end of the line. [`ui.file`](hands.md#ui-file-name-filters) opens the window in which one chooses the file.

```js
ui.textLine("path", { press: ui.file("path", { filters: [["Images", ["png", "jpg"]]] }) })
```

## One of several

### ui.select(name, { options, labels })

A key for every value. The chosen one has a frame.

`options` are the values. Without it they are `false` and `true`, and the keys say "Off" and "On". `labels` are the words on the keys, in the same order. They are needed when the values are no texts.

```js nodes/greeting#display
```

The keys share the lines by themselves. Four short words stand side by side, four long ones in two rows.

`groups` puts the keys into several blocks with a title each. A group is an object with `label`, `options` and `labels`. `label` alone, without groups, gives the whole block a title.

`unused: true` puts a gray field in the place of the keys while the choice changes nothing. It is meant for a reason that [`when`](many-ports.md#when) can't know, such as a value that comes in through a cable.

## A long text

```node nodes/numbers
```

### ui.textEditor(name, { language, page })

A page for a text of many lines.

The face shows the beginning. The key with the pencil opens the text window, in which one writes.

`language` colors the text as `"javascript"`, `"json"` or `"wgsl"`. Without it nothing is colored. `help` is a list of pairs such as `["clamp(x, 0, 1)", "Between 0 and 1"]`. The text window then has a key "Help" that opens this list.

`page` says how the page on the face looks:

| In `page` | What it does | Without it |
| --- | --- | --- |
| `rows` | how many lines the face shows | 5 |
| `size` | the size of the letters | as in other fields |
| `width` | how wide the page is | as wide as the face |
| `monospace` | whether all letters are equally wide | `false` |
| `wrap` | whether a long line goes on below | `true` |
| `footer` | whether the number of lines stands below | `true` |
| `hint` | what stands on an empty page | "Write text…" |

## Beside and below each other

```node nodes/day-of-year
```

`display` gives a list, and its parts stand below each other. The node is as wide as its widest part. The parts that can grow, such as numbers, texts and choices, fill it.

### ui.row(parts, { gap, align, justify })

Puts parts side by side.

```js nodes/day-of-year#display
```

Parts with a `width` keep it. The others share the rest.

### ui.column(parts, { gap, align })

Puts parts below each other.

A face does that already. A column is for parts that belong together, for a column in a row, or for another distance.

- `gap` is the distance: `"joined"` for none, `"tight"` for 4, `"normal"` for 7, `"section"` for 14, or a whole number. Without it the distance is normal. Parts with ports keep more, because the names of the ports need room.
- `align` puts smaller parts at the `"start"`, in the `"center"` or at the `"end"`.
- `justify` does the same along a row, and `"between"` pushes the parts apart to both ends.

All sizes are in the same unit. It is one pixel of the screen when the canvas is not zoomed. A field is 212 wide and 28 high.

## Your own drawing

A [drawing](drawing.md) is no part yet. These three make one out of it.

### ui.fixed(width, height, drawing)

A part of exactly this size.

### ui.fill({ width, height }, drawing)

A part that is as wide as the face, and at least `width`.

### ui.field(drawing)

A part that is as large as a field.
