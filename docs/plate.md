# Plate and ports

Return a plate for a standard metal card with an icon, title, grip and rails for ports, or return your own box for the entire card.

```js drawn
import { number, texture } from "@gemma/core";
import { field, plate, screen } from "@gemma/ui";

export default {
  name: "Image width",
  inputs: { image: texture() },
  outputs: { width: number() },
  execute: ({ image }) => ({ width: image?.width ?? null }),
  display: ({ image }) => plate(
    screen(image, { width: 240, height: 150 })
      .ports({ input: "image", at: 0.5 }),
    field("width")
  ),
};
```

### .ports({ input, output, at })

Ask the plate to put an input, an output or both beside a part. Set `at` from 0 at the top to 1 at the bottom of the part.

The Image port sits halfway down the preview. Connect a texture and check that Width shows its width in pixels. [Fields](display.md#field) ask for their own ports. Use `.ports(…)` again for another port at a different height. The plate spaces rings at least 47 pixels apart on each rail.

## Your own card

```js drawn {"inputs":{"value":6}}
import { gp, number } from "@gemma/core";
import { icon, readout, ring, title } from "@gemma/ui";

export default {
  name: "Double",
  inputs: { value: number() },
  outputs: { twice: number() },
  execute({ value }) {
    return { twice: value === null ? null : 2 * value };
  },
  display(given, { twice }) {
    const out = gp.div().size(28).rounded(6).bg("#7546ad")
      .center().child(gp.text("↓").color("#ffffff").fontSize(18))
      .port("twice", "down");
    return gp.div().bg("#e0e5ea").rounded(16).padding(12).gap(10)
      .children([
        gp.row().gap(8).children([icon(), title()]),
        gp.row().itemsCenter().gap(12).children([
          ring("value"), readout(twice).width(96), out
        ]),
      ]);
  },
};
```

Connect 6 to the round input. The display should show 12. Pull a cable out of the purple square. It leaves the output downward, in the direction of the arrow.

When you return your own box, include the controls and cable ends you need. Gemma draws the cables, the edge around a selected card and any fault message.

If you leave a port off the card, its cable ends at the left edge for an input or the right edge for an output, without a ring. A port’s name appears only in the tooltip when you hold the pointer over it.

| Function | Part from @gemma/ui |
| --- | --- |
| `title()` | Let the user see and rename the node. This part also shows the list item counter and the lamps for work and film. Omit it and all of these go away. |
| `icon()` | The [icon](fields.md#icon-and-accent) from the node file. |
| `ring(name, toward?)` | A working port drawn as a standard ring. Its direction works like `.port`. |

### .port(name, toward?)

Make any box on the face a port. Place it where you want the cable to end. A cable attaches to the center of the box. Press the box to pull a cable out.

When an input and output share the name `level`, use `.port("level")` or `ring("level")` for the input. Put `>` before the output name, as in `.port(">level")` or `ring(">level")`.

By default a cable leaves an input to the left and an output to the right. Choose `"left"`, `"right"`, `"up"` or `"down"` to set its direction.
