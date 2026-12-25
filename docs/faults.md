---
after: nothing
---

# Faults

After this page you know what happens when a node fails, and how to write the sentence that one reads then.

## A node with a fault

```node nodes/root value=-4
```

A node with a fault gets a red edge and a mark with a "!". A click on the mark opens the sentence. Under the sentence stands the place in the code, when Gemma knows it.

The other nodes go on. The outputs of the failed node give [nothing](nothing.md). The node runs again as soon as something at its inputs or settings changes.

## Stop with a sentence

```js nodes/root#execute
```

`throw` with a text stops the node, and Gemma shows this text. Use it when the input is there but the work can't be done. The root of a negative number is such a case, or a division by 0.

A text that you throw is for the person who uses the node. Gemma shows no place in the code for it. An `Error` is for you: `throw Error("…")` shows the place too, and so does every mistake that JavaScript finds by itself.

While a film is saved, such a sentence stops the film, and Gemma tells at which second it happened. A `null` does not stop it.

### mustMatch(names, a, b)

Stops the node when the lists `a` and `b` have different lengths, with a sentence that has both names in it.

```js
mustMatch(["Places", "Sizes"], places, sizes);
```

### atMost(count, most, things)

Stops the node when `count` is larger than `most`, with a sentence such as "At most 1,000,000 numbers work, not 2,000,000".

### plural(count, thing)

Writes a count with its word, such as "1 item" and "3 items".

## Show the sentence on the face

`display` gets the sentence as `error`. While all is well, `error` is `null`.

```js nodes/root#display
```

## What Gemma checks

Gemma looks at everything that `execute` gives back. These are the faults it finds most often.

| What Gemma says | What happened |
| --- | --- |
| `outputs: missing half` | An output has no value. Give `null` when there is nothing to give. |
| `execute returned undefined. Did you forget to return a value?` | There is no `return`. |
| `expected a finite number, got NaN` | A calculation went wrong, such as 0 divided by 0. |
| `Value needs a number, but text arrived.` | An `any()` port brought something else than the node takes. For a list there is [the node Pick](lists.md#lists-of-unknown-kind). |
| `sound: a node that runs in the background cannot take a sound` | A sound came in at a node with an `async execute`. [In the background](background.md#what-is-different-in-the-background) there are no sounds. |

```repair repairs/wrong-name
Gemma says `outputs: missing half`. What did `execute` give back instead?
The names in the object have to be the names in `outputs`.
```

```repair repairs/empty-list
This node works until an empty list comes in.
The sum of no numbers is 0, and so is their count.
0 divided by 0 is `NaN`, and `NaN` is no number that a port can carry.
Give `null` when the list has no items.
```

## When a node takes too long

A node that takes longer than two seconds for one run is stopped. Gemma says so, and runs it again when something changes. Work that needs longer belongs [in the background](background.md).

## When the face fails

`display` can fail too. Then Gemma says "Only the face is affected. The node still runs." The values on the cables are right.
