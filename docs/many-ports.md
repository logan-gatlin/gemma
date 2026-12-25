---
after: execute, types
---

# Ports in any number

After this page you can write a node whose ports come and go: with a cable, with a click, or with a setting.

## As many cables as somebody plugs in

```bench nodes/sum
```

This node has one place marked with a "+". Drop a cable on it, and an input grows there. The "+" moves on.

```js nodes/sum#inputs
```

### variadic(kind, value, words, { min, role })

A group of inputs that all take the same kind and grow when somebody plugs a cable in.

`value`, `words` and `role` are the same as for [`input`](ports.md#input-kind-value-words-role), and they count for every input of the group.

The group is called `term`. Its inputs are called `term0`, `term1`, `term2` and so on. `execute` finds their values in `inputs.term`, as a list from top to bottom.

```js nodes/sum#execute
```

A click on the "+" adds an input without a cable, and a click on its port takes it away again. When a cable is pulled out, its input goes away, unless it was added with a click. The other inputs keep their names, so after a while there can be a `term0` and a `term2` without a `term1`. The list has no gap there. It is simply shorter.

```js nodes/sum#display
```

`display` gets the inputs in `ports.term`, also as a list from top to bottom. Each of them has a `name`, and `ui.ports` needs it to put the port in its place. `instruments.addInput("term")` is the place with the "+". Without a `display`, Gemma puts all of this on the face by itself.

### names

The names of the inputs of every group. `names.term` is `["term0", "term2"]` when these two are there, in the same order as `inputs.term`.

```js
const wired = inputs.term.filter((_, i) => connected.includes(names.term[i]));
```

`execute`, `preview`, `outputs` and the `actions` get it. [`connected`](execute.md) and [`forward`](execute.md) go by such a name, and so do settings that belong to one input.

## Values that are typed on the face

```bench nodes/budget
```

Here every input also has a field. A number comes from the field until a cable is plugged in.

```js nodes/budget
```

`0` is the value that every new input begins with. Because of it Gemma puts a field on the face for each.

`min: 1` says two things: a new node on the canvas has one input, and the last one can't be taken away.

With a value or with `min`, an input stays when its cable is pulled out. A click on the "+" adds one, and a click on a port takes its input away.

In a `display` of your own, `ui.number("cost0")` is the field of the first input. In `config` its value is called `config.cost0`.

The inputs of a group for a color begin with different colors. When the first value is red, the next inputs begin with green and with blue, and then red comes again.

## Ports that follow a setting

```bench nodes/seconds-in
```

Turn the choice, and the inputs change.

```js nodes/seconds-in#inputs
```

`inputs` can be a function. It gets the settings and gives back the inputs. Gemma calls it again when a setting changes. A cable in a port that is gone stays on the node and brings nothing, until the port comes back or somebody pulls it out.

`outputs` can be a function too.

## Outputs that follow the inputs

```bench nodes/first
```

This node takes a list of anything and gives the first item. What kind does the output have? That depends on the list.

```js nodes/first#outputs
```

The function gets four things.

- `config`, the settings.
- `connected`, the names of the inputs that have a cable.
- `shapes`, the kind of every input. For an input with a cable it is the kind that really comes. For an input without a cable it is the kind from `inputs`. A group has a list of kinds.
- [`names`](#names), the names of the inputs in every group.

`itemOf(shapes.list)` is the kind of one item. So a list of texts gives a text, and a list of colors gives a color. The next node knows what it gets, and Gemma can refuse a cable that does not fit.

The function can also refuse a kind. It stops with a sentence, and Gemma refuses the cable with it.

```js
outputs({ shapes }) {
  if (members(shapes.value).includes(sound())) throw "This keeps no sounds";
  return { kept: output(shapes.value, "The same value.") };
}
```

## Ports that are not needed now

```bench nodes/frame
```

A square needs no ratio. The port is still there, but it has a lid, and its field is gray.

```js nodes/frame#when
```

### when

Says for an input, a group or a setting when it is needed.

There is one function for each. It gets the settings as `config` and the names of all inputs with a cable as `connected`. When it gives back `true`, the port is needed.

```js
when: {
  blur: ({ connected }) => connected.includes("mask"),
  size: ({ config }) => config.sides === "Free" || config.sides === "Wide",
},
```

A cable in a port that is not needed stays plugged in, but it brings nothing. The node gets its own value for the port, or `null`, and `connected` does not name the port.

## What stands beside a port

```bench nodes/podium
```

### labels

The names that are printed beside the ports, where the names from the code don't fit.

```js nodes/podium#labels
```

`labels` can have three parts: `inputs`, `outputs` and `title`. Everything that is not in it keeps the name that Gemma makes from the code. For a group there can be a function. It gets the place of the input and how many there are.

`title` is printed at the top of the node instead of `name`.

The whole field can be a function too, which gets `config` and `connected`. So a node can change its words with a setting.

```js
labels: ({ config }) => ({ title: config.way, outputs: { value: config.unit } }),
```
