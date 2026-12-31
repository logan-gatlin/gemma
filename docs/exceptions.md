# Exceptions

An exception thrown by `execute` stops the call.
Gemma reports the exception as a fault on the node.
[`warn()`](#warn) reports a problem while the node continues to produce results.

```ts
type Row = { value: number };
type Result = { root: number };

export default class Root {
  static meta = { name: "Root" };
  value = 9;
  execute({ value }: Row): Result {
    if (value < 0) throw "Enter a number of 0 or more";
    return { root: Math.sqrt(value) };
  }
}
```

Root returns `{ root: 3 }` for 9 and `{ root: 0 }` for 0.
A negative input throws a message and leaves the output empty.
[Shots](shots_and_demos.md) can record these cases and the expected message.

## Type errors

Gemma checks the types when you save a node file.
If a type is wrong, the card shows the problem and its location in the file.
The last working version keeps running until you fix the error.

## Effects of a fault

A **fault** in `execute` empties the output cables for that call.
The cables stay connected.
A node that accepts `undefined` at the receiving input can continue to run.
Gemma [skips](execute.md#empty-inputs) a node that needs the missing value.
Assignments to instance fields before the exception stay in effect.

Throwing a string shows the text on the card.
Throwing an error such as `throw Error("Expected a positive width")` includes the location in the code.

If [`display`](display_and_fields.md#display) fails, the card shows the node kind and the drawing fault.
Other nodes continue during playback.
A [film export](time.md#exact-runs) stops only for a fault on a branch the film depends on.

### warn(message)

`warn` from `@gemma/core` displays a message on the node and includes it in the film report.
The call continues and can return a result.
The next execution clears the warning unless the node reports it again.

```ts
import { warn } from "@gemma/core";

type Row = { width: number };
type Result = { width: number };

export default class Width {
  execute({ width }: Row): Result {
    if (width > 0) return { width };
    warn("Using a width of 1");
    return { width: 1 };
  }
}
```

For a width of 0, the output is 1 with a warning on the card.

## Errors in code fields

A field such as `source: Text<"wgsl"> = ""` gives the node a code field.
An exception from `execute` can mark a position in that field.
The text stays as entered.

For example, `throw { message: "Unknown name", place: [2, 3] }` underlines the error at line 2, column 3.
Both numbers start at 1.

## Symptoms and causes

| Symptom | Possible cause |
| --- | --- |
| An input stays empty | An empty cable overrides the local value with `undefined`. |
| A [loop](time.md#loops) stays empty | The node receiving the first `undefined` needs an [optional input](execute.md#empty-inputs) and a starting value. |
| An output stays empty | A required input has no value, or `execute` returned [no result](execute.md#results). |
| A node stops running | Gemma tracks [values read by the last call](execute.md#when-it-runs-again). An input read only by the face triggers only a redraw. |
| A number causes a fault | Division by zero can produce `NaN` or infinity, including when a [list](execute.md#lists) has no usable items. |
| A cable fails | [Incompatible types](io.md#what-connects) can prevent a connection. |
| A texture has a width but no pixels | Its deferred [`data` function](textures.md#pixel-faults) may have failed at the source node. |
| A promise or generator causes a fault | Promises require [`async execute`](time.md#one-answer). Generators require [`async *execute`](time.md#several-answers). |
| A run times out or a group stalls | Synchronous work has a two-second limit. A pending [async call](time.md#async-work) holds the tick until it returns or yields. |
| A press goes missing | A short pulse can fall between two ticks of an [independent group](groups.md#independent). |
| A new file lacks its first value | A recorder that [switches files](io.md#recording-across-files) and returns before writing skips the current tick. |
| A file read stays empty | [`read`](io.md#read) returns `null` for a pending read. A missing file causes a fault. |
| Project edits stop saving | An unknown field or duplicate key in [`workspace.json`](workspace.md) prevents saving. The report gives the line number. |
