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

### input(type, value, words, { label, check })

Says what an input takes, which value it holds, and what it is for.

- `type` is the [type of value](types.md) that a cable may bring.
- `value` is what the input holds until a cable is plugged in. With `null` it holds nothing.
- `words` is a sentence. It shows when the pointer rests on the port.
- `label` is the word beside the port, when the name in the code doesn't fit.
- `check` is a [rule for the value](settings.md#a-rule-of-your-own) that somebody types.

Only the type has to be there. When there is nothing else to say, it can stand alone: `inputs: { text: string() }`.

### output(kind, words)

Says what an output gives, and what it is for.

```js nodes/standby#outputs
```

An output can be a kind alone too.

## The ring around a port

Every port has a ring, and its color says what the port needs.

| Ring | What it says |
| --- | --- |
| orange | This input needs a cable. |
| green | This input holds a value, and a cable replaces it. |
| no color | This input can stay free. |
| violet | This is an output. |

Gemma finds the color by itself. An input with a value, such as `input(number(), 50)`, is green. An input without one is orange.

The node Swing swings by itself, and a cable only tells it which moment to show. So the type of its input is `optional`:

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

A cable also stays when its port vanishes. It brings nothing until the port is back.

## Loops

A cable can lead back to a node that comes earlier. Then the value of a node depends on itself. The cable that closes the loop is dashed. It brings what its output held one tick ago, and nothing in the first tick.

```graph
hold: nodes/standby standby=1
double: nodes/double
wait: Delay delay=1
hold.result -> double.value
double.result -> wait.value
wait.value -> hold.value
```

Here a number is doubled, waits for a second, and is doubled again. Without the Delay it would be doubled on every tick.
