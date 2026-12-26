---
after: ports
---

# Kinds of values

After this page you can say what an input takes and what an output gives, for every kind of value there is.

The kind of a port is written with a function, such as `number()`. The kinds on this page come from `@gemma/core`.

```js
import { array, number, string, struct } from "@gemma/core";
```

```exports types
```

## Single values

### number({ min, max, step, unit })

A number, with or without digits after the point.

It has to be finite. `NaN` and `Infinity` are refused on every cable.

Its options say how the value looks and what the hand can do with it.

- `min` and `max` are limits. A value beyond them is held at the limit, also when a cable brings it.
- `step` is how far a number jumps. With `step: 1` it has no digits behind the point.
- `span` is the range of a small ruler in the field, such as `[0, 2]`.
- `unit` is a word behind the number. `"%"` shows 0.2 as 20 %, `"s"` shows a time, and `"°"` holds every 45.

### boolean({ names })

`true` or `false`.

`names` are the words on its keys, such as `["Once", "Loop"]`.

### string({ rows, language, hint, help })

A text.

`rows` and `language` give it many lines and a large window, as [`"javascript"`, `"json"` or `"wgsl"`](parts.md#a-long-text). `hint` is a gray text while nothing is written.

### address(what, { save })

A text that names something outside, such as a file. Gemma asks for it with a window.

`"image/*"` and `".json"` are files with these endings, and `"/"` is a folder. With `save: true` it is a new file.

### any()

Every value, whatever it is.

For a list, the node runs once for each item. `union(any(), array(any()))` takes a list whole.

## Several numbers

### vector(length, { names })

Numbers that belong together, such as a place or a size.

`vector(2)` is `[x, y]`, and `vector(3)` is `[x, y, z]`. In JavaScript it is an array. For Gemma it is one value and not a list, so a node that takes `vector(2)` runs once for `[3, 4]`. `names` are the words in its fields.

### color()

A color, written as `[red, green, blue]` or as `[red, green, blue, opacity]`.

How the numbers are counted stands in [Light and units](light.md).

## Lists

### array(items, length)

A list, in which every item is of the kind `items`.

```js
array(number())
array(vector(2), 4)
array(union(number(), literal(null)))
```

The second one has exactly four items. The third one may have [gaps](lists.md#gaps). Without `length` a list can have any number of items.

### points(columns, name, length)

A very long list of records, stored as columns of numbers so that it stays fast.

It is made with [`createPoints`](scene.md#createpoints-attributes-columns-length). Dots and particles come this way.

## Records

### struct(fields, name)

An object with named fields, each of its own kind.

```js
struct({ title: string(), year: number() }, "book")
```

With `name`, Gemma calls it "a book" when it speaks about it. Two records fit by their fields, not by their names.

### optional(type)

What may be missing: a field inside `struct`, or an input that can stay free.

```js
struct({ title: string(), year: optional(number()) })
```

### transform(dimensions)

Where a thing stands, how it is turned and how large it is, for 2 or 3 dimensions.

It is a record with the fields `x`, `y`, `origin`, and in space also `z`. [`transforms`](scene.md#transforms) builds and joins them.

## Choices

### literal(value)

Exactly this one value: a text, a number, `true`, `false` or `null`.

### union(...kinds)

One of several kinds.

`union(number(), string())` takes both, and `execute` has to look which one came. `union(color(), literal(null))` is a color or nothing.

An output of several kinds fits an input only if the input takes all of them. While a required input of the node is still free, it is enough that the input takes one of them.

### choice(...values)

One of the values that are listed.

`choice("Calm", "Steady")` is short for a `union` of two `literal`s. An input of this kind gets a row of buttons on the face.

## Pictures, sounds and shapes

### texture(size)

A picture.

It is not an array of pixels, but a small object that stands for the picture. [Pictures](pictures.md) says how to read and make one. `texture({ width: 256, height: 1 })` takes only pictures of this size.

### sound()

A sound, or a description of how to make one.

[Sound](sound.md) says what is in it.

### mesh(attributes)

A shape in space, made of triangles.

`mesh({ position: vector(3) })` takes every mesh. `mesh({ position: vector(3), normal: vector(3) })` takes only those that have a `normal` for every corner.

The kinds for lines and drawings, `path()` and `drawing()`, come from `@gemma/graphics`. [Paths and drawings](paths.md) explains them.

## Ask what came

An output can depend on what comes in. Then `outputs` is a function, and [`typeOf`](many-ports.md#typeof-input) says what came.
