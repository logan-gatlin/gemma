# Slots

A slot is a field of type `Node<In, Out>`.
The host calls the node in the slot from its own [`execute`](execute.md) method.

## Map

Map calls the same node for each item of a list and keeps the results in order.
Each call to `step.execute({ item, index })` gives a result record or `undefined`.
Map leaves out `undefined` results and keeps `null`.

```ts
import type { Node } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class Map<T, U> {
  step?: Node<{ item: T; index?: number }, { result: U }>;

  execute({ list }: { list: readonly T[] }): { list: U[] } | undefined {
    const { step } = this;
    if (!step) return;
    const results: U[] = [];
    for (const [index, item] of list.entries()) {
      const value = step.execute({ item, index })?.result;
      if (value !== undefined) results.push(value);
    }
    return { list: results };
  }

  display() {
    return plate(field("list"), field("step"));
  }
}
```

When the slot is empty, `this.step` is `undefined`.
Map offers `item` and `index` as inputs and asks for one output named `result`.
The `?` in `index?: number` makes the Index clip optional, so a node fits without an input for the index.
The first index is 0.

Drop a card or a [group](groups.md) into the slot.
Gemma matches the clips to compatible ports even when the names differ.
For example, drop Blur into Map to send each picture to its Image input and take the result from its Image output.
Radius keeps its local value or takes a cable from outside.
Drag a clip to another port to change the match.
Lift the card out by its grip.

If the node lacks a [required input](execute.md#empty-inputs), the call returns `undefined`.
If the node throws, the call throws in the host.
The host can catch it with `try` and `catch`.
The inner card still shows the [fault](exceptions.md).

A node that [answers later](time.md#async-work) gives `undefined` until its first answer arrives, then its latest answer.
In Map, each item has its own answer, and a changed item keeps its old answer until the new one arrives.

## State

All the items in Map share one instance and its [state](execute.md#memory).
`step.copy()` gives another instance with its own state, the same settings, and the same connections.
Inside each instance, [`delta()`](time.md#delta) gives the duration of the tick on the first call and zero on later calls in that tick.

## HalfSpeed

Use [type variables](io.md#connected-types) for the whole input and result records to take all the ports of the node in the slot.
HalfSpeed calls it every other tick and repeats the last result in between.

```ts
import { delta, type Node } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class HalfSpeed<In, Out> {
  step?: Node<In, Out>;
  private skip = false;
  private last?: Out;

  execute(row: In): Out | undefined {
    if (!this.step) return;
    delta();
    if (!this.skip) this.last = this.step.execute(row);
    this.skip = !this.skip;
    return this.last;
  }

  display() {
    return plate(this.step?.display() ?? field("step"));
  }
}
```

Reading `delta()` schedules HalfSpeed for the next tick.
In [`display`](display_and_fields.md#display), `field("step")` draws the slot with the card in it.
`step.display()` gives just the card’s [box](boxes.md) to place in the layout.
Leave both out to show only the grip.

## A row of effects

A field of type `Node<In, Out>[]` holds several nodes in order.
Effects passes each picture from left to right through the row.

```ts
import type { Node, Picture } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Frame = { image: Picture };

export default class Effects {
  steps: Node<Frame, Frame>[] = [];

  execute(frame: Frame): Frame | undefined {
    for (const step of this.steps) {
      const next = step.execute(frame);
      if (!next) return;
      frame = next;
    }
    return frame;
  }

  display() {
    return plate(field("image"), field("steps"));
  }
}
```

An empty row passes the picture through unchanged.
Drop the next effect at the right end of the row.
