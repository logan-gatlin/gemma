# Display and fields

By default the node’s face, the card the user sees and touches, has a field for every value.

```plan js drawn [{},{"inputs":{"height":6}}]
import { input, number } from "@gemma/core";
import { field, plate, row } from "@gemma/ui";

export default {
  name: "Area",
  inputs: { width: input(number(), 12), height: input(number(), 5) },
  outputs: { area: number() },
  execute({ width, height }) {
    if (width === null || height === null) return null;
    return { area: width * height };
  },
  display: () => plate(                   | The whole card
    field("area"),                        | Result with its port
    row(field("width"), field("height"))  | Controls side by side
  ),
};
```

Without `display` you get the standard plate. Here `display` puts the result at the top. It should show 60. Connect a cable carrying 6 to Height. The result changes to 72 and Height changes from editable paper to glass showing the incoming value.

### display(given, current)

`display` is a function that returns the whole card. It takes the same two arguments as [`execute`](execute.md#execute).

Read inputs and settings from the first argument. The second holds current outputs, memory and `error`. For example, `display: (given, { area }) => plate(readout(area))` shows the result of Area.

The face runs only while in view and follows what it reads. Reading [time](time.md) redraws it on every tick. Keep output calculations in `execute` so they work even when the face is out of view. Edits to the face or the UI library appear without restarting Gemma.

## Parts from @gemma/ui

Each part is a [box](boxes.md). Import the parts you use from `@gemma/ui` and put them inside `plate(…)` in `display`. Use [`canvas`](canvas.md) for your own drawing and [mouse handlers](actions.md) for presses and drags.

### plate(...parts)

Put parts one below another in the [standard card](plate.md) with a title and port rails. Area puts a field above a row.

### row(...parts)

Place parts side by side. The row takes their combined width. To fit two fields in a narrow card, give each a width.

```js part
row(field("width").width(120),
    field("height").width(120))
```

### column(...parts)

Stack parts and stretch fields to the widest part.

```js part
column(field("width"), field("height"))
```

`row` and `column` skip `null` and `false` so you can write `column(field("show"), show && field("detail"))`.

### field(name, options?)

Show an input, output or setting by name. A field starts 212 pixels wide.

```js part
field("width", { label: "Width", unit: "px" })
```

A setting or editable input appears on paper. An output, a required cable input or a connected input appears on glass. The [type](types.md) chooses the control.

| Value | Control |
| --- | --- |
| Number | Drag by the [step](types.md#step) or type a number, including a fraction. |
| Vector | One field per component. |
| Text | A line to type in, or a larger editor for multiline text. |
| [Address](files.md#address) | A button that opens a picker. |
| Boolean or choice | A key for each choice. A choice output shows the keys with the current choice marked. A boolean output shows a lamp. |
| Color | Color and code. Click to open the wheel. |
| Texture, drawing, sound or mesh | An output gets a screen. An input shows its name. |
| Other values | A short description such as “3 books”. |

Use the type’s options or `label` to change only this field. A path in the name reaches inside a value. `"points.2"` is the third point and `"range.low"` is a field in a record.

A field includes its port, or both ports when an input and output share a name. Use `field(">level")` to show just the output named `level`. Use a [group](dynamic.md#one-more-input) name for all its members and the next free slot.

The standard plate adds fields at the end for inputs your parts leave out. Reading a value alone still leaves its field there. A [port](plate.md#ports), an edit, a handler that sets the input or a [`p.show`](canvas.md#p-show) with its name as `type` takes the field’s place. Add a field yourself if the user should also be able to type. On [your own card](plate.md#your-own-card) you choose which ports to show.

### screen(value, { width, height }?)

Show a texture, drawing, sound or mesh on glass. Pass the actual value. For an output named `image`, read it from the second argument and use `screen(image).ports({ output: "image" })`. See [Plate and ports](plate.md) for an input preview.

To inspect the pixels on the face, use [`glance`](textures.md#glance).

### readout(value, look?)

Show a value on glass, for example a large number. The [look](canvas.md#look) controls its appearance.

```js part
readout(60, { label: "Area", size: 24 })
```

## Dials, sliders and keys

These parts take the name of a value, except for `piano`. The examples use a number named `level` set to 0.5 and a color named `ink`.

### knob(name)

Turn a dial to set a number. Put a field beside it if you also want to type a value.

```js part
row(knob("level"), field("level").width(132))
```

### fader(name)

Slide a handle along a track. Use a number with limits such as `number({ min: 0, max: 1 })`.

```js part
fader("level")
```

### wheel(name)

Choose a color on a wheel. The strip beside it controls brightness.

```js part
wheel("ink")
```

### piano(width, held)

Show a keyboard with keys held down. Pass the MIDI numbers as a list or a `Set`. Here 60 is middle C.

```js part
piano(260, [60, 64, 67])
```

## Work only the face needs

Return a function under a memory name in `execute`. Gemma calls it with both arguments when the face reads that name. The value is `null` until ready.

```js drawn
import { array, input, number } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";

export default {
  name: "List length",
  inputs: { list: input(array(number()), [8, 4, 7]) },
  outputs: { count: number() },
  execute({ list }) {
    return {
      count: list?.length ?? null,
      sorted: ({ list }) => {
        if (!list) return null;
        return list.filter(n => n !== null).sort((a, b) => a - b).join(", ");
      },
    };
  },
  display: (given, { sorted }) => plate(
    field("list"), field("count"), readout(sorted)
  ),
};
```

Count is 3 even when the node is out of view. The face asks for the sorted text “4, 7, 8” only when it needs it.
