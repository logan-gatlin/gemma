# Find a fault

Start at the first output that differs from what you expected, then check what its node received and returned.

```js
import { input, number } from "@gemma/core";

export default {
  name: "Root",
  inputs: { value: input(number(), 9) },
  outputs: { root: number() },
  execute({ value }) {
    if (value === null) return null;
    if (value < 0) throw "Enter a number of 0 or more";
    return { root: Math.sqrt(value) };
  },
};
```

Save as `nodes/root.js`. Try 9, −1 and 0. You should see 3, then an empty output with a message, then 0. Keep those cases as [shots](shots.md) to check the next edit.

## Stop or keep going

A **fault** in `execute` stops the current run of the node. Throw a sentence the user can act on. To include the location in your code, use `throw Error("Expected a positive width")`.

The outputs go empty on the cables. The failed call leaves [`last` and memory](execute.md#execute) as they were before it ran. On a list, the failure affects just that item. When [saving a film](time.md#exact-runs), follow the cables to see whether the film needs the failed node. Only a fault on a branch it needs stops the film.

If [`display`](display.md#display) fails, the card shows the name of the node kind and the fault that stopped it from drawing. In live playback, other nodes keep running after either kind of fault.

### error

Return a message alongside a usable result to show it on the node and list it in an exact run.

For example, a node with an output `width` can return `{ width: 1, error: "Using a width of 1" }`. Clear the message with `error: null` on the next valid answer. Omitting `error` leaves the message in place.

## Trace the result

| Symptom | Check |
| --- | --- |
| A port stays empty | Follow its cable back. An empty cable supplies `null` even over a local value. A [loop](ports.md#loops) starts empty. |
| The previous result stays | Check the spelling of the [returned name](execute.md#what-changes). A new name writes memory. A missing name or `undefined` keeps the old result. |
| The node sleeps | Check what the last run actually [read](execute.md#when-it-runs-again). A setting read only on the face redraws only the face. |
| A number fails | Check for `NaN` or infinity, especially after dividing by a count. Test an [empty list and gaps](lists.md). |
| A cable fails | Compare [types](ports.md#what-connects), then list lengths. An `any()` output may fail only when data arrives. |
| Width works but pixels fail | Check the [`data` function](textures.md#if-the-pixels-fail) at the node that made the texture. Save the values it needs in `execute`. |
| A promise causes a fault | Declare the function [`async execute`](async.md#one-answer), even if it returns the promise directly. |
| A generator causes a fault | Write [`async *execute`](async.md#several-answers) to use `yield`. |
| A run times out | Move slow work to [`async execute`](async.md). If a group stalls, check what each run is waiting for before it can return or reach `yield`. |
| A press goes missing | Check whether it crosses the boundary of an [independent group](groups.md#independent) as a short pulse. |
| The first value in a new file is missing | [Switch files inside the loop](files.md#start-a-fresh-file) before the next `yield`. |
| A file read stays empty | Check the [address](files.md) and distinguish a pending read from a missing file. |
| Project edits stop saving | Check the reported line in [workspace.json](workspace.md) for an unknown field or a duplicate key. |
