---
after: execute, time
---

# Memory

After this page you can write a node that counts, because it knows what was before, and one that follows something, because it runs on every tick.

Between two runs, `execute` forgets everything. A node that has to know its last run says so with `remembers: true`.

You build a counter in three steps.

## Know the last run

```step steps/counter-1 at=1
```

`previous` is the last run of this node, and `previous.outputs.count` is the number that it gave out then. In the first run there is no last one. Then `previous` is `null`, and `?? 0` makes a 0 out of it.

Press "Add" and let go. The number goes up by two. A node runs when something at its inputs changes, and here that happens twice: when the key goes down, and when it comes up.

```step steps/counter-2 at=1
```

`rises("add")` is `true` in only one of the two runs, the one in which `add` turned on. So every press counts once, however long it is.

```step steps/counter-3 at=1
```

A second key begins anew. While it is down, the count is 0.

```ticks nodes/counter
add = false, true, true, false, true, false
```

### remembers

Lets a node know its last run.

With `remembers: true`, `execute` also gets `previous`, `rises`, `changed` and `saveState`. The node runs no more often than any other.

### previous

The last run of this node: `previous.outputs`, `previous.inputs`, `previous.config` and `previous.state`.

It is `null` in the first run. When a run fails or `execute` stops with a sentence, `previous` stays the run before it. The memory is not lost.

### rises(input)

`true` when this input was `false` in the last run and is `true` now.

An input that brought [nothing](nothing.md) before does not count as `false`.

### changed(input)

`true` when the value of this input is another one than in the last run.

In the first run it is `false`. With the name of a [group](many-ports.md) it is `true` when one of its inputs changed, came or went.

## Keep something that is on no output

```ticks nodes/so-far
value = 4, 8, -, 6, 2
```

This node gives the average of all numbers that came in so far. For the next average it needs the sum and the count, and neither is on an output. So it keeps them.

```js nodes/so-far#execute
```

### saveState(value)

Keeps a value for the next run, where it is `previous.state`.

The value can be a number, a text, a list, a plain object or a picture. It can't be a function, a date or a map. Gemma keeps a copy that can only be read, so the next run makes a new value instead of changing the old one. A run that saves nothing leaves the last value as it is.

## A random number

```bench nodes/dice
```

`Math.random()` gives another number in every run, as everywhere in JavaScript. This node also runs when the key comes up again. So it throws a new number only when `roll` turns on, and gives out the old one otherwise.

```js nodes/dice#execute
```

## Run on every tick

```bench nodes/chase
```

Pull the number. The value on the output comes after it, half of the way in every tenth of a second. It still moves when your hand has stopped and no input changes any more. For this the node needs `everyTick: true`.

Feed it with a node that jumps:

```graph
hop: nodes/hop
chase: nodes/chase
hop.value -> chase.target
```

```js nodes/chase#execute
```

Every run goes a piece of the way, from the last value toward the target. How long the piece is depends on `delta`. A project can run with 60 ticks a second or with 1000, and the movement looks the same.

### everyTick

Lets a node run on every [tick](time.md#ticks), also when nothing changes.

It is for a node that makes its next value out of the last one, such as something that follows, falls or swings. So it often stands together with `remembers`. A node that only needs the time asks for [`now()`](time.md#now) and runs on every tick without it.

With `everyTick: true`, `execute` also gets the six things that follow here.

### delta

The seconds that this tick lasts, 1/120 in most projects.

It is 0 in the very first tick. After a [long pause](time.md#when-the-computer-is-too-slow) it is larger. After a rest it is not: it is always the length of this one tick, not the time since the last run.

### rest()

Tells Gemma that the node needs no further run until one of its inputs or settings changes.

It counts only for the run that calls it. A node that moves for a while calls `rest()` in the run in which it arrives. A project in which everything rests needs no computing time.

A node that gives `null` because an input that it needs is empty, and that remembers nothing new, rests by itself. Give back the outputs instead, such as `{ value: null }`, when it has to run on meanwhile.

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

`display` gets them as `trace`. `trace.points` is a list of `[seconds, input, output]`, `trace.now` is the present moment, and `trace.span` says how many seconds are kept. That is 4. The face of Chase draws its curve from it. Before the first point `trace` is `null`.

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

## Give the result later

### delay

The name of an input with seconds. Every new result waits that long before it is on the outputs.

```bench nodes/later value=4
```

```js nodes/later
```

`execute` runs at once, and what it gives back waits for its time. Every change arrives, and the time between two changes stays the same. Until the first one arrives, the outputs give nothing.

The input has to take a number. A node with a `delay` can close a [loop](ports.md#loops), as long as its time is above 0 and does not come from a cable.

## Go forward and backward

A node that remembers can only go on from its last tick. A cable at Progress of the node Rigid Bodies wants any moment at once, and the one before it next. So this node works the whole fall out first, keeps it, and then only looks up where everything is.

### ahead

The name of the input, from 0 to 1, that says how far such a run has come: `ahead: "progress"`.

A web page has less time than the editor. So `gemma page` lets the node work everything out when the page is made, and puts the result beside the page. This needs a cable in the port, and inputs that hold still on the way to the node. When something moves there, `gemma page` says so, and the node works in the page.

### record(make)

Tells how the result is written down. `make` gives it as a `Uint8Array`, and is only called when somebody asks for it.

### recorded

The bytes that `make` gave when the page was made, and `null` everywhere else. A node that finds them reads them and works nothing out.
