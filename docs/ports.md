---
after: make-a-node
---

# Ports and cables

After this page you know which output fits into which input, and what a loop of cables needs.

## Inputs and outputs

The ports on the left side of a node are its inputs. The ports on the right side are its outputs.

```js nodes/standby#inputs
```

The name of a port is its name in the code. Gemma prints it beside the port as words, so `toLow` becomes "To low".

One output can feed as many inputs as you like. One input takes one cable.

### input(kind, value, words, { role })

Says what an input takes, which value it holds, and what it is for.

- `kind` is the [kind of value](types.md) that a cable may bring.
- `value` is what the input holds until a cable is plugged in. With `null` it holds nothing.
- `words` is a sentence. It shows when the pointer rests on the port.
- `role` is explained [below](#the-ring-around-a-port).

Only the kind has to be there. When there is nothing else to say, the kind can stand alone: `inputs: { text: string() }`.

### output(kind, words)

Says what an output gives, and what it is for.

```js nodes/standby#outputs
```

An output can be a kind alone too.

## The ring around a port

Every port has a ring, and its color says what the port needs.

| Ring | What it says | Role |
| --- | --- | --- |
| orange | This input needs a cable. | `"required"` |
| green | This input holds a value, and a cable replaces it. | `"override"` |
| no color | This input can stay free. | `"optional"` |
| violet | This is an output. | |

Gemma finds the color by itself. An input with a value, such as `input(number(), 50)`, is green. An input without one is orange.

Sometimes Gemma can't know. The node Swing swings by itself, and a cable only tells it which moment to show. So it says that its input is optional:

```js nodes/swing#inputs
```

## What fits

Every port has a kind, such as number, text or image. A cable fits when the output gives what the input takes.

```fit
number() -> number()
number() -> string()
boolean() -> number()
texture() -> number()
```

Gemma turns one kind into another only where there is one obvious way. A number is written as text, and `true` counts as 1 and `false` as 0. A picture never becomes a number.

These also fit:

```fit
number() -> array(number())
array(number()) -> number()
vector(3) -> vector(2)
vector(3) -> number()
number() -> any()
any() -> number()
```

- **One value into a port for a list.** The node gets a list with this one value.
- **A list into a port for one value.** The node runs once for every value. This is explained in [Lists](lists.md).
- **Three numbers into a port for two.** The third number is left out. So a place in space can stand for a place in a picture. A color stays a color and is refused there.
- **Several numbers that belong together, into a port for one number.** The node runs once for each of them and gives them back together.
- **Anything into `any()`.** Such a port takes every value.
- **`any()` into a port with a kind.** The cable can be plugged in, but nobody knows yet what will come. When the wrong thing comes, the node says so.

A record fits when it has all the fields that the input asks for. It may have more.

All kinds stand in [Kinds of values](types.md).

## When it does not fit

Gemma refuses the cable and says why. The sentence is always built in the same way.

> Rate takes a number, not text.

> Rate takes a color, not a list of numbers.

> Smooth needs a mesh with “normals”.

A cable that lies already can stop fitting, for example when you turn a setting that changes the kind of an output. Then the cable stays where it is and brings nothing. The node at its end shows the sentence until the cable fits again.

The same happens when a port vanishes. The node keeps the cable and says "has no input “Text” any more".

## Loops

A cable can lead back to a node that comes earlier. Then the value of a node depends on itself, and there is no first node to begin with. Somewhere in the loop a value has to wait for a later tick. The node Delay does that.

```graph
hold: nodes/standby standby=1
double: nodes/double
wait: Delay delay=1
hold.result -> double.value
double.result -> wait.value
wait.value -> hold.value
```

Here a number is doubled, waits for a second, and is doubled again. A loop without a delay is refused: "The loop through Double and Standby needs a Delay." The time of the delay has to be above 0, and it must not come from a cable.

Your own node can wait like this too, with the field [`delay`](memory.md#delay).
