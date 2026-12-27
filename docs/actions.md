# Press and drag

To make a part, box or shape respond to the mouse, name the settings or inputs it should change.

```js drawn [{},{"settings":{"amount":75}}]
import { number, setting } from "@gemma/core";
import { canvas, field, moved, plate } from "@gemma/ui";

export default {
  name: "Trim",
  settings: { amount: setting(number({ min: 0, max: 100 }), 50) },
  outputs: { share: number() },
  execute({ amount }) {
    return { share: amount === null ? null : amount / 100 };
  },
  display({ amount }) {
    const start = amount ?? 0;
    return plate(
      canvas(212, 76, p => {
        p.rect(0, 0, 212, 44, "hole");
        p.circle(16 + 1.8 * start, 22, 12, {
          fill: "handle", cursor: "ew-resize",
          onDrag: {
            amount: ({ dx }) => moved(start, dx, 1 / 1.8, {
              min: 0, max: 100, stops: [50],
            }),
          },
          onRightPress: { amount: 50 },
        });
        p.show("Reset", 0, 48, 212, 28, {
          fill: "key",
          onPress: amount !== 50 && { amount: 50 },
        });
      }),
      field("amount"), field("share")
    );
  },
};
```

Drag the handle. The Reset key lights up. Press it or right-click the handle to return it to the center. Share reads 0.5 and Reset goes pale. One drag makes one Undo step.

## Choose an event

Use methods on boxes and parts. On a [pen shape](canvas.md#look), use the same names as properties of its look.

| Method | When it acts |
| --- | --- |
| `.onPress(sets)` | The left button goes down. |
| `.onRightPress(sets)` | The right button goes down. |
| `.onDrag(sets)` | The pointer moves with the button down, then once more on release. |
| `.cursor(name)` | Show a CSS cursor such as `"pointer"` over the part. |

## What to set

A connected input keeps its cable value. For the rest, `sets` can change several names together. A later press sees the result of the previous one.

| Write | Effect |
| --- | --- |
| `{ open: !open }` | Toggle a boolean. |
| `{ size: ({ dx }) => size + dx }` | Change Size by the total drag distance. |
| `{ size: () => undefined }` | Leave Size unchanged. |
| `{ size: undefined }` | Free the input. For a group member this removes it. |
| `{ term: 1 }` | Put 1 in the next free slot of the [group](dynamic.md#one-more-input) named `term`. |
| `{}` | Set nothing and run an [async node](async.md) again. Use `readout("Retry").onPress({})` for a retry button. |

## Disable a key

Use `onPress: false` to keep a key visible but pale and unable to respond. In Trim, `amount !== 50 && { amount: 50 }` gives `false` at the center and a working reset action everywhere else.

Only `false` disables the key. An empty object `{}` still accepts a press. `null`, `undefined` and `""` are invalid here.

## What the function receives

The functions come from the face as it was when the drag began. Use that starting value with total displacement. Adding the displacement to an already updated value would count the same movement twice.

| Field | Meaning |
| --- | --- |
| `x`, `y` | Pointer position from the top left of the box. On a pen shape, measure from the top left of the whole canvas. |
| `from` | Starting position as `{ x, y }`. |
| `dx`, `dy` | Distance from the start, adjusted for precision. Moving away from the box makes it finer, and Shift makes it ten times finer. Use `from.x + dx` for the adjusted position and `x` for the pointer itself. |
| `held` | `true` until release. |
| `shift` | Whether Shift is down. |
| `value` | What the user typed or chose in an editable box. |

### moved(from, pixels, unit, { min, max, stops }?)

Use `moved` from `@gemma/ui` to round a drag to the change per pixel, keep it within limits and pause briefly at stops.

In Trim, 180 pixels span 100 units, so each pixel changes the value by `1 / 1.8`. The handler chooses the rounding and stops. Gemma applies the value the handler gives it.
