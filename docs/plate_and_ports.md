# Plate and ports

A standard plate supplies the metal card, icon, title, grip, and port rails.
A custom card defines its own contents and cable attachment points.

```ts drawn
import type { Picture } from "@gemma/core";
import { field, plate, screen } from "@gemma/ui";

type Row = { image: Picture | null };
type Result = { width: number | null };

export default class ImageWidth {
  static meta = { name: "Image width" };
  execute(given: readonly Row[]): Result[] {
    return given.map(({ image }) => ({ width: image?.width ?? null }));
  }
  display({ image }: Row) {
    return plate(
      screen(image, { width: 240, height: 150 })
        .ports({ input: "image", at: 0.5 }),
      field("width")
    );
  }
}
```

### .ports({ input, output, at, label })

Positions an input, an output, or both on the plate’s rails beside a part.
The vertical position `at` runs from 0 at the top of the part to 1 at the bottom.

Image width places the input halfway down the preview.
The Width [field](display_and_fields.md#field) includes its own output port.
With a [growing input](io.md#input-groups), `.ports({ input: "layer" + i, label })` gives the port at position `i` a label.
Repeated `.ports(…)` calls can place ports at different heights on the same part.
The plate keeps rings on each rail at least 47 pixels apart.

### .hide(name)

Hides a port and skips its automatic field on the standard plate.
For example, `plate(field("a")).hide("b")` shows only A on a node with inputs A and B.
A [connected port](io.md#hiding-ports) stays visible and dimmed.

## Custom cards

A [box](boxes.md) returned directly from `display` defines the entire card.
Gemma still draws the cables, the selection outline, and any fault message.

```ts drawn {"inputs":{"value":6}}
import { all, gp } from "@gemma/core";
import { icon, readout, ring, title } from "@gemma/ui";

type Row = { value: number | null };
type Result = { twice: number | null };

export default class Double {
  static meta = { name: "Double" };
  execute(given: readonly Row[]): Result[] {
    return given.map(({ value }) => ({
      twice: value === null ? null : 2 * value,
    }));
  }
  display() {
    const { outputs, index } = all<Double>();
    const out = gp.div().size(28).rounded(6).bg("#7546ad")
      .center().child(gp.text("↓").color("#ffffff").fontSize(18))
      .port("twice", "down");
    return gp.div().bg("#e0e5ea").rounded(16).padding(12).gap(10)
      .children([
        gp.row().gap(8).children([icon(), title()]),
        gp.row().itemsCenter().gap(12).children([
          ring("value"), readout(outputs[index]?.twice ?? null).width(96), out
        ]),
      ]);
  }
}
```

Double displays 12 for an input of 6.
Its readout shows the result for the [selected item](execute.md#all).
The round port receives the input.
The purple square is the output, with its cable leaving downward in the direction of the arrow.

If a port is absent from the layout, its cable ends at the left edge for an input or the right edge for an output, without a ring.
Port names appear in tooltips on hover.

| Function | Part from @gemma/ui |
| --- | --- |
| `title()` | Editable node title, list item counter, and indicators for work and film. Omitting the title removes these indicators too. |
| `icon()` | The [icon](properties.md#meta-icon) from the node file. |
| `ring(name, toward?)` | A port with the standard ring and an optional cable direction. |

### .port(name, toward?)

Turns a box into a port.
The cable attaches at the center of the box.
A press starts a new cable.

When an input and output share a name, `.port("level")` and `ring("level")` refer to the input.
The prefix `>` selects the output, as in `.port(">level")` and `ring(">level")`.

The default cable direction is left for inputs and right for outputs.
The `toward` argument accepts `"left"`, `"right"`, `"up"`, or `"down"`.
