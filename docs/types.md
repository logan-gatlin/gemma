# Types

A type tells Gemma which values fit a port or setting and how to show them on the face.

```js
import { array, number, optional, string, struct } from "@gemma/core";

const book = struct({
  title: string(),
  year: optional(number({ step: 1 })),
}, "book");

export default {
  name: "Shelf",
  inputs: { books: array(book) },
  outputs: { titles: array(string()) },
  execute({ books }) {
    if (books === null) return null;
    return { titles: books.map(item => item?.title ?? null) };
  },
};
```

Values travel on cables as plain data. In this example each book is a record, an object with named fields. The name “book” lets Gemma describe a list as “3 books”. A title is required, the year can be absent and a [gap](lists.md#gaps) stays in its place. `null` means no value and fits every type.

## Numbers and units

### number(options?)

A finite number. Check for division by zero before returning a result.

To try these options on a [face](display.md#field), start with a number named `level` set to 0.5. This field shows it as 50 % with a scale from 0 to 1.

```js part
field("level", { unit: "%", span: [0, 1] })
```

| Option | Effect |
| --- | --- |
| `min`, `max` | Clamp values to these limits, including values from a cable. |
| `span` | Set the range of the little scale in the field, for example `[0, 2]`. |
| [`step`](#step) | Set the increment when the user drags the field. |
| `unit` | Show a unit after the number. The units below also change the control. |

- `"%"` shows 0.2 as 20 %.
- `"s"` shows 13500 seconds as 3:45:00.
- `"°"` pauses a drag at multiples of 45 degrees.

Use seconds for time, degrees counterclockwise for angles and hertz for pitch. Shares, levels and opacity run from 0 to 1.

### step

The increment when you drag a number. With `step: 1`, one step takes 2 to 3. Typing 2.3 or sending it over a cable still gives 2.3. The `min` and `max` limits apply in all three cases.

If you need a whole number, choose how to round it in `execute`. For example, `Math.round(2.8)` gives 3 and `Math.trunc(2.8)` gives 2.

### vector(n, { names, min, max, step, unit }?)

Several numbers that describe one value, such as `vector(2)` for a position.

For a position named `place` with value `[3, 4]`, one [field](display.md#field) shows both coordinates.

```js part
field("place", { names: ["X", "Y"] })
```

Use `names` to label the fields. The [number options](#number) `min`, `max`, `step` and `unit` apply to each component. For a size you can drag one pixel at a time, use `vector(2, { names: ["W", "H"], step: 1, unit: "px" })`.

| Place | Origin and directions |
| --- | --- |
| Texture | Pixels from the center, right and up. [Shader pixels](shaders.md) start at the top left. |
| Space | x right, y up, z toward you. |
| Node face | Pixels from the top left, right and down. |

### color()

Screen red, green and blue from 0 to 1, with optional opacity as the fourth number. Gemma’s own nodes always give four numbers, with 1 for opaque. Your nodes can give three or four. To read either form, use `const [r, g, b, a = 1] = ink` after checking for `null`.

`[1, 0.5, 0, 0.25]` is orange at a quarter opacity. [Shaders use light](textures.md#light-and-opacity).

On a [canvas](canvas.md), the squares show through the translucent color.

```js glass
p.show([1, 0.5, 0, 0.25], 8, 8, 80, 40);
```

## Text and choices

### string(options?)

Text, with a single line for typing or a larger editor.

- `hint` shows gray text in the empty field.
- `rows` sets the line count for multiline text with a larger editing window.
- `language` selects `"javascript"`, `"json"` or `"wgsl"`.
- `help` supplies pairs for Help, such as `[["x * x", "Square x"]]`.

For a file or device picker use [`address`](files.md#address).

### boolean({ names }?)

`true` or `false`. Give the two keys labels with `boolean({ names: ["Once", "Loop"] })`.

### choice(...values)

One of the listed values, as in `choice("Walk", "Ride")`.

## Lists and records

### array(type, length?)

A [whole list](lists.md) of this type. `array(vector(2), 4)` takes four positions.

### struct(fields, name?)

Give each field of a record a type. Optionally give the record a name as in Shelf.

A missing required field is a fault. Extra fields stay with the record through inputs, outputs and settings, even in a list or inside another record.

For example, a book with `title` and `author` keeps both fields even if the port declares only `title`. To change the title and keep the rest, use `{ ...book, title: "Evening" }`.

[`typeOf`](dynamic.md#typeof) describes the connected output’s declaration. If it declares both fields and your input `book` requires only `title`, `typeOf("book").fields` lists both. If the output declares only `title`, `author` still arrives in the value but is absent from the type. The same rule applies to records inside lists and other records.

### optional(type)

Allow a record field to be absent or an input to stay free. Reading either gives `undefined`. A present value can still be `null`.

### union(...types)

Accept any of the listed types, as in `union(number(), string())`. Gemma tries an exact match first. A book with `title` and `author` matches the member that names both fields before one that names only `title`.

### any()

Accept any value. As an input it takes lists item by item. Use `union(any(), array(any()))` to take a single value or a list intact. See [lists from an unknown type](lists.md#which-input).

## Pictures, space and sound

| Function | Value |
| --- | --- |
| `texture()` | A [grid of pixels](textures.md). |
| `path()` | [Lines and curves](drawings.md), from `@gemma/graphics`. |
| `drawing()` | A [stack of painted layers](drawings.md#layers), from `@gemma/graphics`. |
| `mesh(columns)` | [Triangles](scenes.md#mesh-columns) with at least these columns. |
| `points(columns)` | A [list of records stored in columns](scenes.md#points-in-columns). |
| `transform(dimensions)` | [Position, rotation and scale](scenes.md#transforms) in 2 or 3 dimensions. |
| `sound()` | [Stereo samples for one tick](sound.md). |

For Render, import [`object`](scenes.md#object), [`material`](scenes.md#material), [`light`](scenes.md#light) and [`camera`](scenes.md#camera) from `@gemma/scene`.

## Typed arrays

A typed array stores numbers in a fixed format, such as the bytes of a `Uint8Array` or the samples of a `Float32Array`. Treat an array you receive as read-only. Writing into it has no defined result. To change samples, first make a copy with `const samples = new Float32Array(audio.samples)`.

Gemma doesn’t check typed arrays for `NaN`, even ones you make yourself. Test the numbers you need with `Number.isFinite`. A [gap in a column of points](scenes.md#points-in-columns) uses `NaN` to mark a missing item.
