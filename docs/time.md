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

The length of the current tick in seconds. It starts at zero during Play. In a film or when you press Step, even the first tick has the full length of a step.

Multiply a speed in pixels per second by `delta()` to get the distance to move. At 120 pixels per second, a live step of 0.05 seconds moves 6 pixels. A film step of 1/120 second moves 1 pixel.

### Date.now()

During Play, `Date.now()` reads the wall clock in milliseconds. `new Date()` gives the same time as a date.

In a film, both give the date when the run started plus the time in the film. If the run starts at noon, ten seconds into the film the clock reads 12:00:10, however long it took to make the pictures.

## Live playback

Each group’s clock starts when its first tick finishes. If opening a large video takes two seconds on that tick, the project still starts at zero. Later waits count in full. If a filter takes 50 milliseconds, all 50 count toward the next step.

Gemma schedules each tick from the time the previous one was due. At 100 ticks per second, if the tick due at 10 milliseconds starts at 11, the next is still due at 20. If it starts on time, `delta()` gives 0.009. When a tick is a whole step late or more, Gemma counts from its actual start and takes one long step.

To keep drawing through a slow calculation, run it in an [async node](async.md) in an [independent group](groups.md#run-independently).

Press Step for one tick of fixed length. From the start of the project, the first press gives time zero. At 120 ticks per second, each further press adds 1/120 second. Step uses up that interval of [sound](sound.md#when-a-change-takes-effect) without playing it. Independent groups still use their last complete inputs. Only a film runs every group in cable order.

## Exact runs

When you choose “Save film” on a Save card, or “Save silent film” on a picture, Gemma starts an exact run with [empty memory](execute.md#memory). From the first picture on, every group takes every step in cable order, even a group marked as independent.

For “Save film”, connect the picture to Image on Save. For a [soundtrack](sound.md#record-sound), connect Sound too. The first picture sets the size of the film. Gemma fits later pictures to that size. If the first picture arrives late, the film starts with black.

The rate in [`workspace.json`](workspace.md#beside-nodes) sets the step, by default 1/120 second. Waiting for a [read](files.md#read) or an [async result](async.md#while-the-node-waits) takes wall time. The step in project time stays the same.

Gemma runs the whole project. Check where each Save node and script writes before you start. Even one with no outgoing cable can write a file. For live sources such as a microphone, see [Devices in a film](devices.md#devices-in-a-film).

A [fault](faults.md#stop-or-keep-going) stops the film if the film depends on that branch. A fault elsewhere appears in the report and the film continues. The report also lists returned [`error` messages](faults.md#error).
