---
after: definition, ports, time
---

# Execute

After this page you know everything that `execute` gets, what it may give back, and how a node tells its own face something.

`execute` is the function that does the work of a node. Gemma calls it, takes what it gives back, and puts it on the cables.

## What it gets

```js nodes/breath#execute
```

`execute` gets one object. You take out of it what you need. This node takes `inputs` and `config`. The rest of this page goes through everything else that every node gets.

Some fields come only when the node asks for them in its definition.

| The node says | `execute` also gets | Page |
| --- | --- | --- |
| nothing | `inputs`, `config`, `shapes`, `connected`, `column`, `report`, `realTime`, `forward` | this one |
| nothing | `names` | [Ports in any number](many-ports.md#names) |
| nothing | `listen`, `openSound` | [Sound](sound.md) |
| nothing | `openFilm`, `openLive` | [Pictures](pictures.md) |
| `remembers: true` | `previous`, `saveState`, `changed`, `rises` | [Memory](memory.md) |
| `everyTick: true` | `tick`, `delta`, `simulationHz`, `ticksFor`, `rest`, `recordTrace` | [Memory](memory.md#run-on-every-tick) |
| `ahead: "progress"` | `record`, `recorded` | [Memory](memory.md#go-forward-and-backward) |
| `async execute` | `signal`, `again`, `exporting`, `watchFile`, `againIn`, `warn` | [Slow work](background.md) |
| `connect` | `arrived` | [Live connections](live.md) |
| `speaker: true` | `play` | [Sound](sound.md) |
| `drives: true` | `drive` | [Files and devices](files.md) |
| `saves: true` | `saver` | [Files and devices](files.md) |

When a node uses something that it didn't ask for, Gemma says what is missing: `play: write speaker: true into the node to get it`.

### inputs

The values at the inputs, by the names of the ports. A port that brings nothing gives `null`.

The values can only be read. A list that has to change is copied first: `[...inputs.numbers]`.

### config

The [settings](settings.md) of the node, by their names. They can only be read here.

## What it gives back

`execute` gives back an object with one value for every output.

```js
return { hour: 15, minute: 32 };
```

- `null` for one output means that this output has [nothing](nothing.md) to give.
- `return null` empties all outputs at once.
- An output that is not named is a [fault](faults.md), and so is a name that is no output.

A node without outputs gives back `null` or `{}`.

Gemma keeps the last result until an input or a setting changes. It can't know about anything else that the code reads. A node that calls `Math.random()` once keeps its number, and a node that reads a file does not notice when the file changes. [Files and devices](files.md) shows how to watch a file.

## Is a cable plugged in?

### connected

A list with the names of all inputs that have a cable.

```bench nodes/swing
```

This node swings by itself. As soon as a cable is plugged into Time, it follows the cable.

`inputs.time` is `null` in two cases: when there is no cable, and when the cable brings nothing. `connected` tells them apart. Here a cable without a value stops the swing instead of letting it run by itself. [`momentOf`](time.md#momentof-context) does the same in one word.

`role: "optional"` takes the orange ring away from the port, because the node works without a cable. It is explained in [Ports and cables](ports.md#the-ring-around-a-port).

## What kind of value comes?

### shapes

The kind of value that every input gets, by the names of the ports.

A port that takes `any()` can ask here what is really plugged in. When the cable brings a list of three numbers, `shapes.value` is that kind, no longer `any()`. With [`itemOf`](types.md#itemof-kind) and its neighbors you look into it.

## Pass a value on

### forward(input)

Gives the value of an input as it is, to put it on an output.

```node nodes/peek
```

```js nodes/peek#execute
```

`inputs.value` would do the same. But Gemma unpacks a long list when the code asks for it in `inputs`, and packs it again on the output. `forward` leaves it packed. This is quicker, and it is only good for passing on: the code can't look into it.

### column(input, field, type)

Takes one field out of a list of records and gives it as a list.

```js
const orders = column("list", "order", "number");
```

This is quicker than going through a long list yourself. It gives `null` when no item has the field.

`type` can be `"number"`, `"string"` or `"boolean"`. An item whose field holds something else is `null` in the list then. Without `type` everything is taken.

## Tell the face something

### report(value)

Gives `display` a value that is on no output.

```bench nodes/longest-word text="Never odd or even"
```

The node finds the longest word. On the way it counts the words. Nobody needs this number on a cable, but it is good to see on the face.

```js nodes/longest-word#execute
```

`display` gets the value as `report`. It is `null` as long as nothing was reported. The value can be a number, a text, a list or an object. A picture can be in it too.

## The time in the world

### realTime()

Gives the milliseconds since 1970, by the clock on the wall.

```node nodes/wall-clock
```

```js nodes/wall-clock#execute
```

[`now()`](time.md#now) counts the time of the project. `realTime()` asks the clock of the computer. On the canvas it gives the date and the time of right now, also when the project is slowed down or began long ago.

In a film, `realTime()` begins with the moment at which the saving began, and goes on in the steps of the film. So a clock in a film runs smoothly, however long the computer needs for every frame.

## Small helpers

### clamp(n, low, high)

Keeps a number between two others. Without them it is kept between 0 and 1.

### rangeOf(numbers)

Gives the smallest and the largest number of a list, as `[low, high]`.

### equalValues(a, b)

Tells whether two values are the same. Lists and objects are compared by what is in them.

### filled(values, ...names)

Tells whether none of the values is `null`. With names it looks only at these. Afterwards TypeScript knows it too.

```js
if (!filled(inputs, "from", "to")) return null;
```

### keysOf(table)

Gives the names in an object as a list, like `Object.keys`. TypeScript then knows which names they are.

### memo(build)

Gives a function that runs `build` once for each object and afterwards gives the same result again.

```graph
numbers: nodes/numbers
rank: nodes/rank
numbers.numbers -> rank.numbers
```

```js nodes/rank#sorted
```

```js nodes/rank#execute
```

Change the place, and `execute` runs again. The list is sorted only once, because it stays the same object until the node that gives it runs again. `memo` is worth it for a long list or a large mesh, in `execute` as well as in `display`.

A result is kept as long as its object is there. A number or a text is not an object, so `memo` can't take one.
