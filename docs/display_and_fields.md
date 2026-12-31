# Display and fields

A node’s face is the visible, interactive part of its card.
By default Gemma builds a plate with fields for the node’s input and output ports and constructor arguments.
The `display` function defines a custom layout.

```plan ts drawn [{},{"inputs":{"height":6}}]
import { field, plate, row } from "@gemma/ui";

type Row = { width: number; height: number };
type Result = { area: number };

export default class Area {
  static meta = { name: "Area" };
  width = 12;
  height = 5;
  execute({ width, height }: Row): Result {
    return { area: width * height };
  }
  display() {
    return plate(                           | The whole card
      field("area"),                        | Result with its port
      row(field("width"), field("height"))  | Controls side by side
    );
  }
}
```

Area places the result above the two dimensions.
The local values 12 and 5 give an area of 60.
A cable carrying 6 to Height changes the result to 72 and replaces the editable field with a display of the incoming value.
For that drawing, `display` can read 6 from its argument and 5 from `this.height`.

### display(row, result)

Returns the [box](boxes.md) for the whole card.
`row` contains the input values, with `undefined` for any missing ones.
`result` is the node’s last result, or `undefined` if there is none.
Gemma still draws the card when it [skips `execute`](execute.md#empty-inputs).
With `display({ height }: Partial<Row>, result?: Result)`, Area could read 6 from `height` and 72 from `result?.area`.
`execute` and `display` run on the same instance.
Both methods can read [local state](execute.md#memory) through `this`.
The editor can draw a card before its first execution.
The first drawing can read fields initialized by the class, assigned by the constructor, or set by [saved field values](workspace.md#title-and-saved-values).
An output field such as `field("area")` shows the value of that output.

Gemma requests drawings for visible cards.
Simulation ticks take priority over redraws.
A face that reads a [clock](time.md) can skip ticks between drawings.
The editor keeps the last complete drawing visible while the next one is in progress.
Several changes can share one redraw.
A [canvas generator](canvas.md#drawing-between-ticks) can spread an expensive drawing across several ticks.
Output calculations in [`execute`](execute.md) continue to run when the card is out of view.
Edits to the face or UI library take effect without a restart.

## Parts from @gemma/ui

Each part is a `Box`.
Parts can contain other parts, [custom drawings](canvas.md), and [mouse handlers](press_and_drag.md).

### plate(...parts)

The [standard card](plate_and_ports.md) stacks its parts vertically between the title and the bottom of the card, with port rails on the sides.

### row(...parts)

Places parts side by side.
The width includes each part’s width and the gaps between them.

```ts part
row(field("width").width(120),
    field("height").width(120))
```

### column(...parts)

Stacks parts vertically and stretches fields to match the widest part.

```ts part
column(field("width"), field("height"))
```

Both layouts skip `null`, `undefined`, and `false`.
A conditional part such as `show && field("detail")` takes up space only when shown.

### field(name, options?)

Displays a field or port by name.
Gemma takes the type and starting value from the class.
Use `field` in `display` to show a setting that has no port.
For example, `field("shape")` on [Frame](io.md#hiding-ports) gives a choice of Square and Free without a port.
The default width is 212 pixels.

```ts part
field("width", { label: "Width", unit: "px" })
```

An editable value appears on paper.
An output, required cable input, or connected input appears on glass.
The [type](types.md) determines the control.

| Value | Control |
| --- | --- |
| Number | A draggable field with a [step](types.md#step) and typed entry, including fractions. |
| Vector | One field per component. |
| Text | A single line or a multiline editor. |
| [Address](io.md#address) | A button that opens a picker. |
| Boolean or choice | A key for each option. A choice output marks the active key. A boolean output shows a lamp. |
| Color | A color patch and code with a wheel that opens on click. |
| Texture, drawing, sound, or mesh | A screen for an output or a name for an input. |
| [Slot](slots.md) | The card in the slot or a place to drop one. |
| Other values | A short description such as “3 books”. |

Options such as `label` and `unit` affect only this control.

| Name | Selection |
| --- | --- |
| `"points.2"` | The third item in a list. |
| `"range.low"` | The `low` field of a record. |
| `"level"` | The named value and its port, or both ports if the input and output share that name. |
| `">level"` | Only the output named `level`. |
| A [group name](io.md#input-groups) | All members of the group and the next free input. |

The standard plate appends fields for inputs the layout leaves out.
Reading an input alone leaves its field in place.
A [port](plate_and_ports.md#ports), an editor, a fixed edit for the input, or a [`p.show`](canvas.md#p-show) with its name as `type` replaces the automatic field.
A callback can return different edits for each event, so it leaves the automatic fields in place.
An explicit field can provide typed entry alongside another control.
[Custom cards](plate_and_ports.md#custom-cards) have no automatic fields.

### screen(value, { width, height }?)

Displays a texture, drawing, sound, or mesh on glass.
It takes the value itself.
For an image stored in `this.image`, `screen(this.image).ports({ output: "image" })` places the output port beside the preview.
For an input, the corresponding expression is `screen(row.image).ports({ input: "image" })`.

[`glance`](textures.md#glance) supplies a copy of the pixels for calculations on the face.

### readout(value, look?)

Displays a value on glass.
The [look](canvas.md#look) controls its label, size, color, and unit.

```ts part
readout(60, { label: "Area", size: 24 })
```

## Dials, sliders, and keys

### knob(name)

A dial bound to a number.
A field bound to the same name also allows typed entry.

```ts part
row(knob("level"), field("level").width(132))
```

### fader(name)

A slider for a number with limits, such as [`Range<0, 1>`](types.md#range).

```ts part
fader("level")
```

### wheel(name)

A color wheel with a brightness strip alongside it.

```ts part
wheel("ink")
```

### piano(width, held)

A keyboard with the held keys marked.
`held` is an iterable of MIDI numbers, such as a list or `Set`.
Middle C is 60.

```ts part
piano(260, [60, 64, 67])
```

## Deferred display values

A calculation used only by the face can run in `display`.
Gemma skips the calculation while the face is out of view.

```ts drawn
import { field, plate, readout } from "@gemma/ui";

type Row = { list: readonly number[] };
type Result = { count: number };

export default class ListLength {
  static meta = { name: "List length" };
  list = [8, 4, 7];
  execute({ list }: Row): Result {
    return { count: list.length };
  }
  display({ list }: Partial<Row>) {
    const sorted = list?.toSorted((a, b) => a - b).join(", ");
    return plate(
      field("list"), field("count"), readout(sorted)
    );
  }
}
```

The List length node computes Count in `execute` even while the card is out of view.
The face sorts a copy of the list to display “4, 7, 8”.
