---
after: execute, time
---

# Memory

After this page you can write a node that counts, follows or waits, because it remembers what was before.

Between two runs of `execute`, everything is forgotten that was not given back. A node that has to remember says so with `remembers: true`.

You build a counter in four steps.

## Keep a number

```step steps/counter-1 at=1
```

With `everyTick: true` the node runs on every [tick](time.md#ticks). `remembers: true` gives it two more things.

`saveState` keeps a value. `previous` holds the last run, and `previous.state` is the value that was kept. In the first run there is no last one. Then `previous` is `null`, and `?? 0` makes a 0 out of it.

The number goes up by 120 every second, because a second has 120 ticks.

```step steps/counter-2 at=1 add=true
```

Now the node only counts while something true comes in. But it still counts every tick, not every press.

```step steps/counter-3 at=1 add=true
```

`rises("add")` is true for only one tick: when `add` was `false` in the last run and is `true` in this one. So a long press counts once. The node has nothing to do on the other ticks, so `everyTick` is gone.

```step steps/counter-4 at=1 add=true
```

An input to begin anew was added. While it is on, the count is 0.

`saveState` is gone. The count is on the output anyway, and `previous.outputs` holds what the last run gave out. Only what is on no output has to be saved.

```ticks nodes/counter
add = false, true, true, false, true, false
```

## What was before

### remembers

`remembers: true` gives a node a memory: `previous`, `saveState`, `changed` and `rises`. The node still runs only when an input or a setting changes.

### everyTick

`everyTick: true` runs a node on every tick. It gets `tick`, `delta`, `simulationHz`, `ticksFor`, `rest` and `recordTrace`.

### previous

The last run of this node: `previous.state`, `previous.inputs`, `previous.outputs` and `previous.config`.

It is `null` in the first run. When a run fails or `execute` stops with a sentence, `previous` stays the run before it. The memory is not lost.

### saveState(value)

Keeps a value for the next run, where it is `previous.state`.

The value can be a number, a text, a list, a plain object or a picture. It can't be a function, a date or a map. Gemma keeps a copy that can only be read, so the next run makes a new value instead of changing the old one. A run that saves nothing leaves the last value as it is.

### changed(input)

`true` when the value of this input is another one than in the last run.

In the first run it is `false`.

### rises(input)

`true` when this input was `false` in the last run and is `true` now.

An input that brought [nothing](nothing.md) before does not count as `false`.

## Rest

A node with `everyTick` that has arrived has nothing more to do. It can say so.

### rest()

Tells Gemma that the node needs no further run until one of its inputs or settings changes.

It counts only for the run that calls it. A node that moves for a while calls `rest()` in the run in which it arrives.

A project in which everything rests needs no computing time.

## A random number

```bench nodes/dice
```

`Math.random()` gives another number in every run, as everywhere in JavaScript. This node throws a new one when `roll` turns on, and gives out the old one until then.

```js nodes/dice#execute
```

A node without `everyTick` runs only when an input or a setting changes. If it calls `Math.random()`, it keeps its number until then.

## Follow something

```bench nodes/chase
```

Pull the number. The value on the output comes after it, half of the way in every tenth of a second. When it is close enough, it takes the last bit in one go and rests.

Feed it with a node that jumps:

```graph
hop: nodes/hop
chase: nodes/chase
hop.value -> chase.target
```

```js nodes/chase#execute
```

Here `delta` is the part that matters. A project can run with 60 ticks a second or with 1000. The way is made longer or shorter with it, so the movement looks the same.

### delta

The seconds that this tick lasts, 1/120 in most projects.

It is 0 in the very first tick. After a [long pause](time.md#when-the-computer-is-too-slow) it is larger. After a rest it is not: it is always the length of this one tick, not the time since the last run.

### tick

The number of this tick, counted from 0.

### simulationHz

How many ticks a second has.

### ticksFor(seconds)

How many ticks are needed until this many seconds are over.

```js
const due = tick + ticksFor(0.5);
```

### recordTrace(input, output)

Keeps two numbers of this moment, so that the face can draw a curve of the last seconds.

`display` gets them as `trace`. `trace.points` is a list of `[seconds, input, output]`, `trace.now` is the present moment, and `trace.span` says how many seconds are kept. That is 4. The face above draws its curve from it. Before the first point `trace` is `null`.

```js nodes/chase#plot
```

## How long it lasts

The memory of a node stays when you turn a setting, move the node or plug a cable somewhere. It is empty again

- when the project is opened, or goes "To the start",
- when the code of the node changes,
- when a list comes in where one value was, or the other way round,
- when an output changes its kind.

In a film every node begins with an empty memory.

When a node works through a [list](lists.md#items-that-remember), every item has a memory of its own.

## Wait

A node can also give its result later. For this it needs neither `remembers` nor `everyTick`.

### delay

The name of an input with seconds. Every new result waits that long before it is on the outputs.

```bench nodes/later value=4
```

```js nodes/later
```

`execute` runs at once, and what it gives back waits for its time. Every change arrives, and the time between two changes stays the same. Until the first one arrives, the outputs give nothing.

The input has to take a number. A node with a `delay` can close a [loop](ports.md#loops), as long as its time is above 0 and does not come from a cable.
