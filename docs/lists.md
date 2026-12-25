---
after: ports, nothing
---

# Lists

After this page you know how a node for one value works through a list, and how to write a node that takes a whole list.

## One node, many items

```node nodes/warmth warmth=0.5
```

This node takes one number and gives one color. Nothing in it knows about lists.

```graph
numbers: Number Series from=0 to=1 count=5
warmth: nodes/warmth
numbers.numbers -> warmth.warmth
```

Now a list of five numbers comes in. Gemma runs the node once for every number and gathers the results. A list of five colors comes out.

The face shows one item at a time. At the top of the node you page through the items. Gemma counts them from 0, on the node and in the code.

This works with every node whose input takes one value. You write `execute` for one value, and lists come for free.

## Two lists at once

When two inputs get a list each, the lists are read side by side: the first with the first, the second with the second.

When only one input gets a list, the other value is used for every item.

Lists of different lengths are a fault.

> A has 3 items, but B has 2

## Lists in lists

A list can hold lists. `[[1, 2], [3, 4]]` doubled is `[[2, 4], [6, 8]]`. Gemma goes as deep as it has to.

## Take the whole list

```bench nodes/average
```

To see all values at once, an input asks for a list: `array(number())`. Then the node runs once and gets a JavaScript array.

A single number fits in too. It comes as a list with one item.

The list belongs to everybody who gets it. So a node can't change it. Make a copy first, such as `[...numbers]`.

```repair repairs/own-copy
Sorting stops with a fault here. The node may read the list, but not change it.
`sort` changes the array on which it is called.
`[...inputs.numbers]` is a new array with the same numbers.
```

## Gaps

An item of a list can be missing. It is `null` then.

A node that runs once for every item gets the `null` for this item, like any other [nothing](nothing.md). The other items go on.

A node that asks for a whole list says whether it can deal with gaps. `array(number())` takes no gaps. When one comes, the node says so: "Item 1 of Numbers is empty." `array(union(number(), literal(null)))` takes them.

### withGaps(list)

Lets a list that `execute` gives out have empty items.

```js
return { found: withGaps([3, null, 8]) };
```

Without it, a `null` in a list of numbers is a fault, because it is a mistake most of the time.

> Item 1 of “Found” is empty. If that is meant, give back withGaps(list).

## When one item fails

```node nodes/root
```

This node stops when the number is below 0. In a list, only this one item stays empty. The others have their results. The node tells which item it is: "Item 1: A number below 0 has no root".

## Items that remember

A node with a [memory](memory.md) has one memory for every item. Gemma has to know which item is which when the list changes. It goes by the field `id` when the items are records that have one, and every `id` is there only once. All others go by their place in the list.

## Lists of unknown kind

An output that gives `any()` does not say that a list will come. The nodes Parse and Load have such an output, because nobody knows beforehand what is in a text or a file. Gemma then doesn't go through the items.

> Value needs a number, but a list of 3 numbers arrived. A Pick in between gives it one at a time.

The node Pick shows what came. A click on "Everything" gives it a port for the whole list, and this port says what is in the list. So the next node runs once for every item again.

```graph
text: Parse text="[9, 16, 25]"
pick: Pick picks=[{"port":"value","path":[],"type":"number","lists":1}]
root: nodes/root
text.data -> pick.data
pick.value -> root.value
```
