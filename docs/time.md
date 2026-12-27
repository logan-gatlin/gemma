# Time

A tick is one step of project time. Live playback uses the time that passed between ticks. A film uses fixed steps.

```plan js
import { delta, input, number } from "@gemma/core";

export default {
  name: "Follow",
  inputs: { goal: input(number(), 0) },
  outputs: { value: number() },
  execute({ goal }, last) {
    if (goal === null) return null;
    const before = last.value ?? goal;
    if (before === goal) return { value: goal };  | Stop following the clock
    const gap = (before - goal) * 0.5 ** (delta() / 0.1);
    return { value: Math.abs(gap) < 0.001 ? goal : goal + gap };
  },
};
```

Change Goal from 0 to 8. The gap halves every 0.1 seconds. At 0.1 seconds Value is 4 and at 0.2 seconds it is 6. Live ticks can fall between those times. Once the gap is small enough, the node gives the exact goal. Its next run skips `delta()` and it sleeps until Goal changes.

## Choose a clock

Reading a clock makes a synchronous node run on every tick. The same applies to a visible face. For work that waits on a promise, see [Async work](async.md).

### performance.now()

Milliseconds since the project started. Divide by 1000 for seconds.

It advances in ticks. Use it for a position that depends on the time since the start, as in [Breath](index.md).

### delta()

The length of the current tick in seconds.

Multiply a speed in pixels per second by `delta()` to get the distance to move. At 120 pixels per second, a live step of 0.05 seconds moves 6 pixels. A film step of 1/120 second moves 1 pixel.

### Date.now()

Milliseconds on the wall clock. `new Date()` gives the wall time as a date.

## Live playback

Each group’s clock starts when its first tick finishes. If opening a large video takes two seconds on that tick, the project still starts at zero. Later waits count in full. If a filter takes 50 milliseconds, all 50 count toward the next step.

To keep drawing through a slow calculation, run it in an [async node](async.md) in an [independent group](groups.md#run-independently).

Press Step for one tick of Play with a fixed length. From the start of the project, the first press gives time zero. At 120 ticks per second, each further press adds 1/120 second. Independent groups still use their last complete inputs. Only a film runs every group in cable order.

## Exact runs

When you choose “Save film”, Gemma starts an exact run with [empty memory](execute.md#memory). From the first picture on, every group takes every step in cable order, even a group marked as independent.

The rate in [`workspace.json`](workspace.md#beside-nodes) sets the step, by default 1/120 second. Waiting for a [read](files.md#read) or an [async result](async.md#while-the-node-waits) takes wall time. The step in project time stays the same.

Gemma runs the whole project. Check where each Save node and script writes before you start. Even one with no outgoing cable can write a file. For live sources such as a microphone, see [Devices in a film](devices.md#devices-in-a-film).

A [fault](faults.md#stop-or-keep-going) stops the film if the film depends on that branch. A fault elsewhere appears in the report and the film continues. The report also lists returned [`error` messages](faults.md#error).
