# Lists

Choose the input type by asking whether one result needs one item or the whole list.

```js drawn
import { array, input, number } from "@gemma/core";

export default {
  name: "Mean",
  inputs: { values: input(array(number()), [3, null, 9]) },
  outputs: { mean: number() },
  execute({ values }) {
    if (values === null) return null;
    const present = values.filter(n => n !== null);
    if (!present.length) return null;
    const sum = present.reduce((total, n) => total + n, 0);
    return { mean: sum / present.length };
  },
};
```

Mean gives 6. Try `[0, null, 10]` for 5, then `[]` and `[null]` for an empty output. Counting only the items you add keeps the divisor right.

## Which input

| Input | What a list of numbers gives `execute` |
| --- | --- |
| `number()` | One number at a time. Gemma collects the results into a list. |
| `array(number())` | The whole list in one run. A single number becomes a one-item list. |
| `any()` | One item at a time, whatever its type. |
| `union(any(), array(any()))` | The whole list, even when another input takes one item at a time. A single value can come in too. |

A list from an `any()` **output** is an exception. Gemma does not automatically run through it. Give a list output an explicit `array(…)` type when the receiving node should be able to work item by item.

## One run per item

```js
import { input, number } from "@gemma/core";

export default {
  name: "Scale",
  inputs: { value: number(), factor: input(number(), 2) },
  outputs: { result: number() },
  execute({ value, factor }) {
    if (value === null || factor === null) return null;
    return { result: value * factor };
  },
};
```

| Value | Factor | Result |
| --- | --- | --- |
| `[3, 5]` | `2` | `[6, 10]`. A single value applies to every item. |
| `[3, 5]` | `[2, 4]` | `[6, 20]`. Gemma pairs items by position. |
| `[3, 5]` | `[2]` | A fault. Lists must have equal lengths except on a [late cable](ports.md#lists-in-a-loop). |
| `[[3], [5, 7]]` | `2` | `[[6], [10, 14]]`. The same rules apply inside lists. |

## Gaps

A gap is an item whose value is `null`. Even `array(number())` accepts `[3, null, 5]`. In Scale, that list with factor 2 gives `[6, null, 10]`. If a run throws, only that item loses its result.

See how to spot a gap in [point columns](scenes.md#points-in-columns) or in a [shader list](shaders.md#gaps-in-a-shader-list).

## Memory and the face

Each item has its own [memory](execute.md#memory). For records with unique `id` fields, memory follows the id when you reorder the list. Otherwise it follows the position. The face shows one item at a time. The user can page through them.

### all()

Get both arguments of `execute` with the lists intact, from any function of the node.

Import `all` from `@gemma/core` and unpack the pair with `const [given, held] = all();`. When Scale runs on the 5 in `[3, 5]`, `given.value` is still `[3, 5]`. Read `held.item` for the index of the item being processed or shown on the face.
