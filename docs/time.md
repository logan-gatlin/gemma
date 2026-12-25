---
after: make-a-node
---

# Time

After this page you know when Gemma runs a node, what time it is inside a node, and why a film shows the same movement as the canvas.

## Ticks

Gemma cuts time into small equal steps. One step is a tick. A project has 120 ticks a second.

On every tick Gemma goes from node to node. It takes the values from the cables, runs the nodes that have something to do, and puts the new values on the cables. A node runs after the nodes that feed it. So a change goes through a whole row of nodes within one tick.

## When a node runs

A node that has nothing new to do does not run. Its last values stay on its outputs. A node runs

- when a value at one of its inputs changed,
- when one of its settings changed,
- on every tick, when it asked for the time during its last run,
- on every tick, when it has a [memory](memory.md) and says so with `stateful: true`.

```node nodes/double value=21
```

This node doubles a number. It runs once and then rests until another number comes in.

```node nodes/second-hand
```

This one asks for the time, so it runs on every tick.

```js nodes/second-hand#execute
```

You don't have to announce this. Gemma sees that the code asks for the time.

The face of a node follows the same rule. It is drawn again when something on it changed, or when `display` asked for the time.

## What time it is

### now()

Gives the seconds since the project began to run.

It counts ticks, not the clock on the wall: on tick 60 it gives 0.5, however long the computer needed to get there.

All other ways to ask JavaScript for the time tell the same time.

| You ask for | You get |
| --- | --- |
| `now()` | seconds since the start, 0.5 on tick 60 |
| `performance.now()` | the same in milliseconds, 500 on tick 60 |
| `Date.now()` | the same in whole milliseconds |
| `new Date()` | a date that begins with the year 1970 and runs from there |
| `process.uptime()` | seconds since the start |

The date in the world comes from [`realTime()`](execute.md#realtime), which `execute` gets as an argument.

### momentOf(context)

Gives the time that a node with an input `time` goes by: what the cable brings, or `now()` when no cable is plugged in.

`execute` and `display` hand over the whole object that they get. The node Video does this. It plays by itself, until a cable says which moment of the film to show.

### wrapped(position, length, loop)

Gives the place in something that begins again at its end.

`wrapped(7, 5)` is 2. With `false` for `loop` the number stays as it is, and `null` stays `null`.

## Pause, slower, faster

Click the empty canvas with the right mouse button and click "Playback".

- "Pause" stops the ticks. The space bar does the same.
- "One step" runs one single tick, while the project stands still.
- "Slower" and "Faster" go from 0.25× to 4×. The ticks stay the same. They only come slower or faster.
- "To the start" goes back to tick 0. Every node forgets what it remembered.
- "Rate" sets how many ticks a second has: 60, 120, 240 or 1000.

## When the computer is too slow

When the nodes need longer than their ticks last, the time in the project falls behind and runs slower. Ticks are not left out.

There is one exception. When a project ran well and then stood still for more than a second, for example because the computer slept, Gemma makes one long tick out of the missed time. `execute` can see it, because [`delta`](memory.md#delta) says how many seconds have passed since the last tick.

## In a film

When you save a film, Gemma runs the same ticks and takes a picture at the moment of every frame. It waits for every node to finish. So a project that is too heavy to run smoothly still gives a smooth film.
