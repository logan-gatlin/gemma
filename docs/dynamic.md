# Changing ports

Use a function for a single input when you want more of it, or for the whole set of ports when their names or types depend on the node.

```plan js drawn {"inputs":{"term0":2,"term1":3,"term4":7}}
import { input, number, optional } from "@gemma/core";

export default {
  name: "Add",
  inputs: {
    term: (i, count) => input(                  | One group
      i < 2 ? number() : optional(number()),    | Keep the first two
      null, "A number to add.",
      { label: "Term " + (i + 1) + " of " + count }
    ),
  },
  outputs: { total: number() },
  execute({ term }) {
    const terms = Object.values(term);          | Top to bottom
    if (terms.some(n => n === null)) return null;
    return { total: terms.reduce((sum, n) => sum + (n ?? 0), 0) };
  },
};
```

## One more input

A group grows with each cable. The function gets an input number `i` starting at 0 and the current count. Return a required input for each place that must stay, then an optional one. There must be a point where the required inputs end.

Each member keeps its name when a neighbor disappears. After you connect five cables and remove the third and fourth, `term` can be `{ term0: 2, term1: 3, term4: 7 }`. Add reads those values in order and gives 12. Use `Object.entries(term)` when you also need the names.

Reserve the group name for the inputs. Use a different name for the output. On a face, [`field("term")`](display.md#field) shows the whole group and the next free place.

## Follow a setting

```js drawn [{},{"settings":{"shape":"Free","height":80}}]
import { choice, input, number, setting, vector } from "@gemma/core";

export default {
  name: "Frame",
  settings: { shape: setting(choice("Square", "Free"), "Square") },
  inputs: ({ shape }) => ({
    width: input(number(), 240),
    ...(shape === "Free" && { height: input(number(), 120) }),
  }),
  outputs: { size: vector(2) },
  execute({ shape, width, height }) {
    const h = shape === "Free" ? height : width;
    if (width == null || h == null || shape === null) return null;
    return { size: [width, h] };
  },
};
```

Functions for `inputs` and `outputs` receive the settings and the values typed at inputs. You can also define `settings` with a function.

Set Shape to Free, enter 80 for Height, switch to Square and back. Height should still be 80. When a function omits an input or output, Gemma keeps its cables, any value the user typed and whether the user closed the port. The cables carry `null` without a fault until the port returns.

Changing a setting leaves cables in place. The one exception is a rename in text that defines ports, such as a [shader](shaders.md). Renaming an input there moves its cable to the new name.

To refuse a proposed cable, throw a sentence from the function explaining what the node needs.

## Follow a cable

```js
import { any, array, typeOf } from "@gemma/core";

export default {
  name: "First",
  inputs: { list: array(any()) },
  outputs: () => ({ item: typeOf("list")?.items }),
  execute({ list }) {
    return { item: list?.[0] ?? null };
  },
};
```

### typeOf(input)

Read the type declared by the output connected to this input. You can call `typeOf` in any node function.

With no cable the result is `undefined`. An output whose type is `undefined` can connect anywhere. A group gives an object of types by member name. For an address such as `"channel:Breath"`, you get the type of the value there.

Every type is a plain record. Its `type` field names the function that made it. To check for a number at input `a`, use `typeOf("a")?.type === "number"`. A record or color can have a separate `name`.

Read `.items` and `.length` for the item type and length of a list, `.fields` for the fields of a record and `.union` for the choices of a union. A [record](types.md#struct) can carry more fields than `.fields` lists.
