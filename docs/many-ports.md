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

A function in place of an input makes a group: inputs that all take the same type and grow with every cable. It gets the number of the input, from 0, and how many there are, and it gives back the [`input`](ports.md#input-type-value-words-label-check).

An input that can't stay free is always there. So there is one number here from the beginning, and all others come with a cable.

```js nodes/sum#execute
```

A group is one list. `inputs.term` has the values of all its inputs, from top to bottom. An input without a cable is `undefined` in it, unless it needs one.

```js nodes/sum#display
```

`ports.term` is a list too. `name` says which input it is, so that `ui.ports` can put the port beside its line. `instruments.addInput("term")` is the place with the "+". Without a `display`, Gemma puts all of this on the face by itself.

A click on the "+" adds an input without a cable, and a click on its port takes it away again. When a cable is pulled out, its input goes away, unless it was added with a click.

### names

The names of the inputs in every group, in the same order as the values.

Every input of a group has a name of its own: `term0`, `term1`, `term2` and so on. It keeps this name when another one goes away. So `names.term` can be `["term0", "term2"]`.

[`connected`](execute.md#connected) and [`forward`](execute.md#forward-input) go by these names. This gives the values that come over a cable:

```js
const wired = inputs.term.filter((_, i) => connected.includes(names.term[i]));
```

## Values that are typed on the face

```bench nodes/budget
```

Here every input also has a field. A number comes from the field until a cable is plugged in.

```js nodes/budget
```

`0` is the value that every new input begins with. Because of it Gemma puts a field on the face for each.

With a value, an input stays when its cable is pulled out. A click on the "+" adds one, and a click on a port takes its input away.

In a `display` of your own, this makes the fields:

```js
ports.cost.map(({ name }) => ui.number(name))
```

Every input can begin with a value of its own: with `cost: i => input(number(), 10 * i)`, `cost2` begins with 20.

## Ports that follow a setting

```bench nodes/seconds-in
```

Turn the choice, and the inputs change.

```js nodes/seconds-in#inputs
```

`inputs` can be a function. It gets the settings and the values typed at inputs, and gives back the inputs. Gemma calls it again when one of them changes.

An input that it leaves out is covered. Its port has a lid, its field is gray, and it is not in `inputs`. Its cable stays plugged in and brings nothing, and its value is kept.

`outputs` and `settings` can be functions too.

## Outputs that follow the inputs

```bench nodes/first
```

This node takes a list of anything and gives the first item. What kind does the output have? That depends on the list.

```js nodes/first#outputs
```

### typeOf(input)

The type that really arrives at an input, or `undefined` without a cable. For a group it is an object of them.

`typeOf("list")?.items` is the type of one item. So a list of texts gives a text, and a list of colors gives a color. The next node knows what it gets, and Gemma can refuse a cable that does not fit. An output with the type `undefined` fits everywhere.

A type is a plain object: `items` is the type of the items and `length` their number, `fields` are those of a record, and `union` the types in a union. `typeOf` works in every function of a node.

The function can also refuse a kind. It stops with a sentence, and Gemma refuses the cable with it.

```js
outputs() {
  if (typeOf("value")?.type === "sound") throw "This keeps no sounds";
  return { kept: output(typeOf("value"), "The same value.") };
}
```

While the kind of a cable is not decided, a refusal does not count yet. Gemma then asks once more, with the kind that the input itself names.

## Ports that are not needed now

```bench nodes/frame
```

A square needs no ratio. The port is still there, but it is covered.

```js nodes/frame#inputs
```

## What stands beside a port

```bench nodes/podium
```

```js nodes/podium#inputs
```

`label` is the word beside a port or a setting, where the name from the code doesn't fit. Without it, several inputs of a group `term` are called Term 1, Term 2 and so on, and a single one is only called Term.

`name` can be a function of the settings. So the title of a node can change with a setting.

