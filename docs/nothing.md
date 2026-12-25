---
after: ports
---

# Nothing

After this page you know what a node gets when nothing comes in, and three ways to deal with it.

## What nothing is

An input can be empty. Then the node gets `null` for it. This happens

- when the input has no value of its own and no cable,
- when a cable is plugged in, but the node at its other end gives nothing,
- when the node at the other end stopped with a [fault](faults.md),
- when the node at the other end works [in the background](background.md) and has no result yet.

An input with a value of its own, such as `input(number(), 50)`, holds this value as long as no cable is plugged in. A cable that brings nothing brings `null`, not 50.

`null` is a value like any other. Gemma runs the node with it. What happens then is up to the node.

## Give nothing back

```ticks nodes/double
value = 1, 2, -, -, 5
```

```js nodes/double#execute
```

Twice nothing is nothing. `return null` gives `null` on every output.

A node with several outputs can also leave only one of them empty: `return { sum: 3, text: null }`. Every output has to be named. A forgotten one is a fault.

## Take something else

```ticks nodes/standby standby=50
value = 1, 2, -, -, 5
```

```js nodes/standby#execute
```

This node goes on with another number as long as nothing comes in.

## Say that nothing is there

```ticks nodes/is-there
value = 1, 2, -, -, 5
```

```js nodes/is-there#execute
```

For this node, nothing is news like everything else.

## An empty list is not nothing

A list without items is `[]`. It is a value: a list that is there and has nothing in it. A node that takes lists can get both, `null` and `[]`. The number 0, the text `""` and `false` are values too.

One can see the difference in a [`ui.readout`](parts.md#ui-readout-value-options). It shows `[]` as "0 items" and `null` as a dash.

`??` looks only for `null`, so `inputs.count ?? 10` keeps a 0. `||` would throw the 0 away.

## Mend it

```repair repairs/no-text
This node shows a fault while nothing comes in. Make it give nothing instead.
What is `inputs.text` when no cable is plugged in?
`null` has no letters, so it has no `toUpperCase` either.
Look at the input first, and give back `{ loud: null }` when it is `null`.
```
