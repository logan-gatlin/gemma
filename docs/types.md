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

### number()

A number, with or without digits after the point.

It has to be finite. `NaN` and `Infinity` are refused on every cable.

### boolean()

`true` or `false`.

### string()

A text.

### any()

Every value, whatever it is.

The node gets it as it comes. A list comes as a whole list.

### one()

Every value except a list; for a list the node runs once for each item.

```js
inputs: { item: one() }
```

## Several numbers

### vector(length)

Numbers that belong together, such as a place or a size.

`vector(2)` is `[x, y]`, and `vector(3)` is `[x, y, z]`. In JavaScript it is an array. For Gemma it is one value and not a list, so a node that takes `vector(2)` runs once for `[3, 4]`. `vector()` without a length takes any number of numbers.

### color(channels)

A color, written as `[red, green, blue]` or as `[red, green, blue, opacity]`.

`color(3)` has no opacity, `color(4)` always has one, and `color()` takes both. How the numbers are counted stands in [Light and units](light.md).

## Lists

### array(items, length)

A list, in which every item is of the kind `items`.

```js
array(number())
array(vector(2), 4)
array(union(number(), literal(null)))
```

The second one has exactly four items. The third one may have [gaps](lists.md#gaps). Without `length` a list can have any number of items.

### tuple(...items)

A list of a fixed length, in which every place has its own kind.

`tuple(string(), number())` is a pair such as `["C4", 0.8]`.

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

### optional(kind)

A field that may be missing, inside `struct`.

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

An output can depend on what comes in. Then `outputs` is a function, and it gets the kinds of the inputs as [`shapes`](many-ports.md#outputs-that-follow-the-inputs). A kind is a small object that you can look into. These functions help.

### members(kind)

Lists the kinds inside a `union`, without `null`.

### isList(kind)

Tells whether a value of this kind can be a list.

### itemOf(kind)

Gives the kind of the items of a list.

### lengthOf(kind)

Gives the length of a list when it is known, or else `"*"`.

### mapLength(kind, change)

Gives the kind of a list with another length.

```js
outputs: ({ shapes }) => ({ rest: mapLength(shapes.list, n => n - 1) })
```

### inWords(kind, form)

Writes a kind in words for a sentence on the node, such as "a list of numbers".

With `"many"` as `form` it writes "lists of numbers".
