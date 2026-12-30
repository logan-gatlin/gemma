# Press and drag

Mouse handlers can return edits or assign directly to instance fields.
One handler can change several values together.
An entire drag counts as one Undo step.
The editor queues mouse events independently of redraws.
A drag keeps the handler from the drawing on which it began, even if the face changes before release.

```ts drawn [{},{"values":{"amount":75}}]
import type { Range } from "@gemma/core";
import { canvas, field, moved, plate } from "@gemma/ui";

type Row = { amount: Range<0, 100> | null };
type Result = { share: number | null };

export default class Trim {
  static meta = { name: "Trim" };
  amount = 50;
  execute(given: readonly Row[]): Result[] {
    return given.map(({ amount }) => ({
      share: amount === null ? null : amount / 100,
    }));
  }
  display({ amount }: Row) {
    const start = amount ?? 50;
    return plate(
      canvas(212, 76, p => {
        p.rect(0, 0, 212, 44, "hole");
        p.circle(16 + 1.8 * start, 22, 12, {
          fill: "handle", cursor: "ew-resize",
          onDrag: ({ dx }) => ({
            amount: moved(start, dx, 1 / 1.8, {
              min: 0, max: 100, stops: [50],
            }),
          }),
          onRightPress: () => ({ amount: 50 }),
        });
        p.show("Reset", 0, 48, 212, 28, {
          fill: "key",
          onPress: amount !== 50 && (() => ({ amount: 50 })),
        });
      }),
      field("amount"), field("share")
    );
  }
}
```

In Trim, the handle controls Amount.
The Reset key and a right-click on the handle both restore Amount to 50, which centers the handle and sets Share to 0.5.
Reset is disabled at the center.

## Mouse events

[Boxes](boxes.md) and controls have event methods.
A [pen shape](canvas.md#look) takes the same names as properties of its look.

| Method | Behavior |
| --- | --- |
| `.onPress(handler)` | Fires when the left button goes down. |
| `.onRightPress(handler)` | Fires when the right button goes down. |
| `.onDrag(handler)` | Fires on movement with the button down and once more on release. |
| `.cursor(name)` | Shows a cursor such as `"pointer"` over the part. |

## Edits

Gemma calls the handler once per [event](#event-data).
It returns a record of field names and their new values.
For example, `onDrag: ({ dx, dy }) => ({ x: x + dx, y: y + dy })` moves both coordinates in one edit.
An omitted field stays unchanged, and a connected input keeps its cable value.
A callback can also update instance fields directly and return nothing.
In Trim, returning `{ amount: 50 }` changes `this.amount`, saves the edit in the [project](workspace.md#title-and-saved-values), and makes it undoable.
Assigning `this.amount = 50` directly changes only the running instance.
Returning a [constructor argument](properties.md#constructor-arguments) such as `{ device: "camera:Desk" }` creates a fresh instance.

| Handler | Effect |
| --- | --- |
| `() => ({ open: !open })` | Toggles a boolean. |
| `({ dx }) => ({ size: size + dx })` | Adds the total horizontal displacement to the starting size. |
| `() => ({ size: undefined })` | Frees an input or removes a group member. |
| `() => ({ layer: 1 })` | Sets the next free input in the [Layer group](io.md#input-groups) to 1. |
| `() => ({})` | Retries an [async node](time.md#async-work) without changing any values. |

A fixed edit such as `onPress: { amount: 50 }` is shorthand for `onPress: () => ({ amount: 50 })`.
Gemma can identify the affected fields of a fixed edit before the press.
For a callback, the affected fields become known when the callback returns.

## Disabled keys

`onPress: false` keeps a key visible but pale and unresponsive.
In Trim, the Reset key receives `false` at the center and a callback elsewhere.

An empty object still accepts a press.
The values `null`, `undefined`, and `""` are invalid for `onPress`.

## Event data

Each callback receives a `Pull`.
The callback retains the values from the face at the start of a drag.
Each displacement is cumulative, so adding it to that starting value accounts for the whole drag exactly once.

| Field | Meaning |
| --- | --- |
| `x`, `y` | Pointer position relative to the top left of the box, or the whole canvas for a pen shape. |
| `from` | Starting position as `{ x, y }`. |
| `dx`, `dy` | Displacement from the start, adjusted for precision. Moving away from the box gives finer control. Shift makes it ten times finer. |
| `held` | `true` until release. |
| `shift` | Whether Shift is down. |
| `value` | The value entered or selected in an editable box. |

During fine adjustment, `from.x + dx` gives the adjusted position and `x` gives the actual pointer position.

### moved(from, pixels, unit, { min, max, stops }?)

Converts displacement into a rounded value, applies limits, and allows the drag to pause at stops.
The function comes from `@gemma/ui`.

Trim spans 100 units in 180 pixels.
Its unit is `1 / 1.8` per pixel and its single stop is 50.
The handler determines the rounding and stops.
