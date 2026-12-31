# Types

A type describes the values a [port](io.md#ports) accepts.
It also determines which [controls](display_and_fields.md#field) appear on the face and which [conversions](io.md#what-connects) Gemma can make across a cable.

```ts
import type { Step } from "@gemma/core";

type Book = { title: string; year?: Step<1> };
type Row = { books: readonly Book[] };
type Result = { titles: string[] };

export default class Shelf {
  static meta = { name: "Shelf" };
  execute({ books }: Row): Result {
    return { titles: books.map(book => book.title) };
  }
}
```

The input record has a `books` field containing a list of book records.
Each book requires a title.
The `?` in `year?: Step<1>` lets a book omit its year, which then gives `undefined`.

## Numbers and units

### number

A finite number.
`NaN` and both infinities cause a fault.

The following types from `@gemma/core` are numbers too.
Use them to tell Gemma what to accept and how to draw a [control](display_and_fields.md#field).

```ts drawn
import type { Range, Span, Step, Unit } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class Parcel {
  weight: Range<0> & Unit<"kg"> & Step<0.1> & Span<0, 5> = 2;

  display() {
    return plate(field("weight"));
  }
}
```

### Range<Min, Max>

Keeps values within limits.
`Range<0>` sets a lower limit of zero.
With `Range<0, 5>`, typing 7, dragging past 5, and receiving 7 over a cable all give 5.
On an output a range only describes the result.
The node must return a value in that range itself.

### Unit<Name>

Changes how a number is shown and typed.
For example, `Unit<"%">` shows 0.2 as 20 %.
Entering 50 % gives the node 0.5.
The value on a cable is still 0.5.

### Step<Size>

Sets the size of a drag increment.
Dragging Parcel’s Weight one step increases it from 2 to 2.1 kg.
Typing 2.35 or receiving it over a cable still gives 2.35.
A node that requires integers can round in `execute`.

### Span<From, To>

Sets the ends of the scale on the field.
Parcel’s scale ends at 5 kg.
Its range has no upper limit, so the field can hold 8 kg.

## Common units

These short names from `@gemma/core` combine a unit with optional limits.

| Type | Example |
| --- | --- |
| `Percent` | `opacity: Percent = 0.5` shows 50 % and stays between 0 and 1. |
| `Seconds` | `delay: Seconds<0> = 90` shows a minute and a half. |
| `Degrees` | `angle: Degrees = 45` displays 45°. |
| `Pixels` | `width: Pixels<1, 4096> = 640` measures a picture. |
| `Hertz` | `pitch: Hertz = 440` gives concert A. |
| `Decibels` | `gain: Decibels = -6` shows −6 dB. |

Gemma measures positive angles counterclockwise.
Only `Percent` has limits by default.
`Percent<-1, 1>` allows values from −100 % to 100 %.
`Unit<"%">` allows any finite percentage.

## Vectors and colors

### Vector2

Two numbers for one position, size or direction, such as `[3, 4]`.
`Vector3` and `Vector4` have three and four components.

### Names<Parts>

Labels the parts of a vector or switch.
For example, `size: Vector2 & Names<["W", "H"]> = [320, 180]` gives the two dimensions short names.

| Coordinates | Origin and directions |
| --- | --- |
| Texture | Pixels from the center, increasing right and up. [Shader pixels](textures.md#draw) start at the top left. |
| 3D space | x right, y up, z toward the viewer. |
| Node face | Pixels from the top left, increasing right and down. |

### Color

Red, green, and blue in screen space, followed by opacity.
Each component ranges from 0 to 1.
Opacity 1 is opaque.

A node’s default or result needs all four components.
A cable from a three-component vector supplies opacity 1 automatically.
[Shaders](textures.md#light-and-opacity) work in linear light, where values above 1 can represent light brighter than white.

The checkerboard on a [canvas](canvas.md) shows through `[1, 0.5, 0, 0.25]`, an orange at quarter opacity.

```ts glass
p.show([1, 0.5, 0, 0.25], 8, 8, 80, 40);
```

### rgba(red, green, blue, alpha?)

Returns a four-component color.
Opacity defaults to 1, so `rgba(0.8, 0.2, 0.1)` gives `[0.8, 0.2, 0.1, 1]`.

## Text and choices

### string

Text.
A template literal type can require a prefix, such as the `#` in a tag.

```ts
type Tag = `#${string}`;

export default class Tags {
  execute({ tag }: { tag: Tag }) {
    return { name: tag.slice(1) };
  }
}
```

A `Tag` fits a `string` input.
The literal `"#night"` fits a `Tag` input, but a plain `string` might lack the `#`.

For a file or device picker, use [`Address`](io.md#address).

### Text<Language>

A text editor for code.
`source: Text<"wgsl"> = ""` opens a shader editor.
The other languages are `"javascript"` and `"json"`.

### boolean

`true` or `false`.
For a switch with named keys, use `repeat: boolean & Names<["Once", "Loop"]> = false`.

For a choice, list the possible values in the type and give a starting value.
For example, `mode: "Walk" | "Ride" = "Walk"` starts on Walk.

## Lists and records

A list has a common item type.
Both `[3, 7]` and `[]` fit a `number[]` input.
Use `(number | null)[]` to allow a list such as `[3, null, 7]`.
Use `(number | undefined)[]` to allow `[3, undefined, 7]`.
Neither type fits a `number[]` input.
Only `undefined` at the input itself can [skip the node](execute.md#empty-inputs).
An `undefined` item in a list or field in a record is part of the value.

A tuple such as `readonly [title: string, year?: number]` gives each position its own type.
Use a rest element for a variable number of parts, as in `[string, ...boolean[]]`.
A fixed tuple of numbers with the same controls on each number is a [vector](#vector2).

A `Map<string, Date>` pairs each name with a date, and a `Set<string>` holds each name once.
Treat received values as read-only.
Use `ReadonlyMap` and `ReadonlySet` to have TypeScript check this.

## Records

A record type must include every required field of the input type.
A field such as `year?: number` fits another optional `year` but cannot supply a required `year: number`.
Extra fields stay with a record through inputs and outputs, including nested records and lists.
The expression `{ ...book, title: "Evening" }` preserves an extra `author` field when the title changes.

A type can refer to itself, as in `type Tree = { name: string; children: Tree[] }`.
The value must end somewhere, for example with an empty list of children.
Functions, promises, symbols, and objects with methods of their own cannot travel over a cable.

## Unions

A union such as `number | string` accepts either type.
A `number | string` output cannot connect to a `number` input because `string` doesn't fit.
Gemma prefers an exact match.
A record with `title` and `author` matches a member that declares both before one that declares only `title`.

### unknown

Accepts any value, including `null` and `undefined`.
A [list](execute.md#lists) at an `unknown` input arrives whole.
Use a [type variable](io.md#connected-types) to pass its type along.

## Pictures, space, and sound

Import these types from `@gemma/core` unless another module is listed.

| Type | Value |
| --- | --- |
| `Picture` | A [grid of pixels](textures.md). |
| `Path` | [Lines and curves](drawings.md), from `@gemma/graphics`. |
| `Drawing` | A [stack of painted layers](drawings.md#layers), from `@gemma/graphics`. |
| `Mesh` | [Triangles](scenes.md#mesh-columns) with columns for positions and other attributes. |
| `Points<Item>` | A [list of records stored in columns](scenes.md#points-in-columns). |
| `Transform<Dimensions>` | [Position, rotation, and scale](scenes.md#transforms) in 2 or 3 dimensions. |
| `Sound` | [Stereo samples for one tick](sound.md). |

The [Render node](scenes.md#records-for-render) also accepts `Thing`, `Material`, `Light`, and `Camera` from `@gemma/scene`.
That module also exports `Place`, `Lines`, `Shader`, and `Force` for [positions](scenes.md#points-in-columns), [lines](scenes.md#lines-and-scene-data), and [3D shaders](scenes.md#3d-shaders).

## Typed arrays

Typed arrays store numbers in a fixed format, such as bytes in a `Uint8Array` or audio samples in a `Float32Array`.
A typed array travels over a cable as one value.
Use `Uint8Array<ArrayBuffer>` to require an ordinary buffer or `Uint8Array` to accept shared storage too.
Writing to a received array has undefined behavior.
A copy such as `new Float32Array(audio.samples)` has its own writable storage.

Gemma accepts `NaN` in typed arrays.
[Numeric columns of points](scenes.md#points-in-columns) use it to mark gaps.
`Number.isFinite` distinguishes finite samples from `NaN` and infinities.
