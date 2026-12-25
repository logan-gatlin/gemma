---
after: ports, execute
---

# The face of a node

After this page you know how a node gets its fields and screens, when they are made anew, and where the ports are put.

## A node without a face of its own

```step steps/tank-1
```

This node says nothing about its face. Gemma makes one nevertheless. Every input and setting that holds a value of its own gets a field.

| What the node holds | What the face shows |
| --- | --- |
| a number | a field to pull on or type into |
| a text | a line to type into |
| `true` or `false` | two keys, "On" and "Off" |
| a color | the color with its code, and a wheel to mix it |
| two, three or four numbers that belong together | fields with X, Y, Z and W |
| one of several texts | one key for every text |

For the last three Gemma has to know what a setting may be. It finds that in [`validate`](settings.md#validate). A list or an object in a setting has no field.

An input without a value of its own gets a line that shows what the cable brings. An output has only its port, in the middle of the right edge.

## A list of parts

```step steps/tank-2
```

### display

The parts of the face, from top to bottom.

`ui.number` shows an input or a setting, and one can change it there. `ui.readout` only shows something. Here that is the output `full`, written as percent.

[Parts](parts.md) goes through everything that is ready to be used like this.

## A function that makes the parts

```step steps/tank-3
```

A list is always the same list. When something has to be drawn from a value, `display` is a function. It gives back the list, and it gets everything that it needs for that as one object.

This function asks for the value of the output `full` and draws the water from it. [Drawing](drawing.md) and [Instruments](instruments.md) show what else can be drawn.

`display` is only for the eye and the hand. What it does never changes a value on a cable.

## Where the ports are

```step steps/tank-4
```

The port `full` was in the middle of the right edge. Now it is beside the screen.

### ui.ports(part, { input, output, at })

Puts an input, an output or both beside a part.

`ui.number("water")` belongs to an input, and `ui.readout(ui.output("full"))` to an output. Such parts bring their port along. A drawing doesn't know what it shows, so it needs `ui.ports`.

`at` says how high the port is on the part: 0 is the top, 1 the bottom, and without it the port is in the middle.

An input that no part shows gets a line of its own at the end of the face. So no port can be forgotten.

## Say what is wrong

```step steps/tank-5 size=0
```

`display` gets `error`. It is the sentence of the [fault](faults.md), or `null` when all is well. This face writes it onto its screen.

There is one more change. When there is more water than the tank holds, the water is red. The output says 1.19 then, but nobody sees that at first glance.

```bench nodes/tank water=60
```

## What it gets

```js
display({ config, ports, output, error }) {
```

| Name | What it is |
| --- | --- |
| `config` | the settings, and the values that are typed at the inputs |
| `ports` | the inputs, see below |
| `output` | a function for the values of the outputs, see below |
| `error` | the sentence of the fault, or `null` |
| `accent` | the [accent](definition.md#accent) of the node |
| `busy` | `true` while the node still works on something, as an [`async`](background.md) node does |
| `report` | what `execute` handed over with [`report`](execute.md#report-value) |
| `preview` | what [`preview`](#preview) made |
| `item` | which item of a list the face shows |
| `trace` | the curve that [`recordTrace`](memory.md#recordtrace-input-output) keeps |
| `delayCycle` | a clock for things that are on their way, see below |
| `windows` | the monitors of the computer as the list `monitors`, and in `open` the `id` of the one on which the node shows its window, or `null` |
| `hold`, `open` | for pulling and for things that open, see [Hands](hands.md) |

### ports

What is at every input: `ports.water.value`, and more about it.

- `value` is what the input brings now, from the cable or typed on the node. It is `null` when there is nothing.
- `connected` says whether a cable is plugged in.
- `label` is the name that is printed at the port.
- `shape` is the [kind](types.md#ask-what-came) of the value.
- `all` holds the values of [a whole list](#the-face-of-a-node-that-goes-through-a-list).

### The values of the outputs

`output("full")` gives the value that the output `full` has now, or `null`.

It is not the same as `ui.output(name)`. That one is a sign for "this output", and only a readout understands it. `output("full")` gives the value itself, for a calculation or a drawing. It also has nothing to do with the `output` that a node imports to describe its ports. `display` gets a function of the same name.

## When it runs

Gemma remembers which of these things a face has read. It calls `display` again when one of them changes, or a setting. It doesn't call it for a node that nobody sees.

A face that reads the time with [`now()`](time.md#now) is drawn again for every picture on the screen.

A `display` that takes longer than two seconds is stopped, as [`execute` is](faults.md#when-a-node-takes-too-long).

## The face of a node that goes through a list

```graph
steps: Number Series from=0 to=1 count=8
strip: nodes/heat-strip
steps.numbers -> strip.warmth
```

[A node for one value](lists.md) runs once for every item of a list. Its face shows one item, and one can page through them. `ports`, `output` and `error` belong to the item that is shown.

This face shows all colors at once and lifts the chosen one.

```js nodes/heat-strip#display
```

```js nodes/heat-strip#strip
```

### item

The number of the item that the face shows, counted from 0.

### all

The ports of which the face wants every item.

```js
all: ["color"],
```

Gemma keeps the whole list for the face only when the node names the port here. Then `output.all("color")` gives the list for an output, and `ports.warmth.all` the one for an input. When no list goes through the node, they are lists with one value.

## Pictures on the face

A `display` that is a function gets the pictures, meshes and dots of all ports with everything in them. Gemma has to make them for that, also when the face only writes down how large they are.

### shows

The ports of which the face needs the pictures, meshes and dots.

```js
shows: ["image"],
```

For all other ports the face knows the size, but not what is inside. That is enough for `image.texture.width` and `mesh.vertices`.

The node Pyramid says `shows: []`, because its face only counts the triangles.

```js nodes/pyramid#display
```

A `display` that is a list doesn't need the field. Gemma sees in the list which ports it shows.

When the face looks into a port that is not in the list, the node says "shows of this node leaves out this port, so its display gets the size only".

## Work that only the face needs

```graph
places: Number Series from=0 to=3000 count=3000
noise: Noise size=3
spread: nodes/spread
places.numbers -> noise.place
noise.value -> spread.numbers
```

This node calculates an average. Its face also shows how often each size comes. For that it has to count thousands of numbers, and no cable ever needs the result.

### preview

A function that makes what only the face needs.

```js nodes/spread#preview
```

It runs only while the node is in view, and only when something that it uses has changed. When it takes long, it runs less often, so that the project goes on without a jerk.

It gets `inputs`, `outputs`, `config`, `shapes`, `connected` and `report`. What it gives back comes to `display` as `preview`. That can be numbers, texts, lists, objects and pictures.

```js nodes/spread#display
```

`preview` is `null` until the function has run for the first time. When it fails, `preview` is `null` too, and `error` has the sentence. The outputs have nothing to do with it and keep their values.

## Things on their way

```bench nodes/courier value=4
```

### delayCycle(seconds)

Tells a node with [`delay`](memory.md#delay) how far its movement is while a value is on its way.

It gives `null` as long as nothing is on its way. Otherwise it gives `elapsed` and `remaining`, both in seconds.

```js nodes/courier#road
```

`seconds` is how long one round of the movement takes. Here the dot needs one second for the road. The movement always ends with a whole round, also when the value is already there. So the dot never stops halfway.
