# Ports and settings

Cables attach to ports on the node. The standard plate puts inputs on the left and outputs on the right. On [your own face](plate.md#port) you can place a port anywhere.

```plan js drawn {"inputs":{"price":10}}
import {
  input, number, optional, output, setting
} from "@gemma/core";

export default {
  name: "Price",
  settings: { tax: setting(number({ unit: "%" }), 0.2) },
  inputs: {
    price: number(),                      | Needs a cable
    count: input(number({ min: 0 }), 1),  | Starts at 1
    discount: optional(number()),         | Can stay open
  },
  outputs: { total: output(number(), "Price including tax.") },
  execute({ price, count, discount = 0, tax }) {
    if ([price, count, discount, tax].includes(null)) return null;
    return { total: price * count * (1 - discount) * (1 + tax) };
  },
};
```

Use a setting for a saved value such as Tax that needs no port. Connect 10 to Price. With the other values untouched, Total is 12. The default in `discount = 0` applies while the port is open. A cable carrying `null` makes Total empty.

### inputs

An object listing the ports that receive values. Its keys are the names you read in `execute`. No port or setting can use `error`, which [shows a message](faults.md#error). A port name cannot start with `>`.

| Write | Ring | With no cable |
| --- | --- | --- |
| `number()` | Orange | `null` until connected. |
| `input(number(), 1)` | Green | The input’s own value, initially 1. |
| `optional(number())` | None | `undefined` while free. |

### input(type, value?, words?, { label, check }?)

Add a starting value, a hint or a check to an input [type](types.md).

The user can change the input’s own value. A cable takes its place while plugged in, even when the cable brings `null`. Hover over the port to see `words`. Use `label` for the visible name. By default `toLow` reads “To low”.

### settings

A record of saved values with no cable. A setting and an input need distinct names.

The user can change settings and input values with a [field](display.md#field), a [press or a drag](actions.md). The project saves just the changes, so untouched values follow edits to your code. Returning an edit from [`execute`](execute.md#what-changes) is a fault.

### setting(type, value?, words?, { label, check }?)

Define a setting with the same options as `input`. Its starting value is `null` if omitted.

### outputs

A record of ports that send values. Give each result a type or use `output` to describe it.

### output(type, words?, { label }?)

Add hover text or a label to an output.

If the user pulls a new node out of an input, Gemma puts that input’s value into the new node’s setting with the same name as its output.

## Check an edit

```js
import { setting, string } from "@gemma/core";

function check(text) {
  if (text === null) return;
  try {
    new RegExp(text);
  } catch {
    throw "Enter a valid regular expression";
  }
}

export default {
  name: "Pattern",
  settings: {
    pattern: setting(string(), ".*", "What to match.", { check }),
  },
  outputs: { source: string() },
  execute: ({ pattern }) => ({ source: pattern }),
};
```

### check(value)

Throw a sentence to reject a value. The function can be `async`.

Try typing `[` in Pattern. Gemma undoes the edit and keeps the last valid expression.

If `workspace.json` already contains `"pattern": "["`, the card shows your message and the field shows `[` in the fault color. The node runs with its starting value, `".*"`. The file keeps `[` until the user changes Pattern.

To underline an error in long text, throw an object such as `{ message: "Missing bracket", place: [3, 14] }`. Line and character numbers both start at 1.

## What connects

One output can feed many inputs. Each input takes one cable. The output must provide what the input accepts, with these conversions.

| Output | Input | Result |
| --- | --- | --- |
| Single value | List | A one-item list. |
| List | Single value | One run [per item](lists.md). |
| `vector(3)` | `vector(2)` | The first two numbers. |
| `color()` | `vector(3)` | Red, green and blue, leaving out opacity. |
| `vector(3)` | `number()` | One run per component, with three results in a vector. |
| Boolean | Number | `true` gives 1 and `false` gives 0. |
| Number | Text | All the digits, even if the face shows fewer. |
| Record | Record | Supply all [required fields](types.md#struct). Extra fields travel with them. |
| `any()` | Any type | Gemma connects the cable and reports a mismatch when the value arrives. |

For ports that come and go, a row that grows with every cable or an output that follows an input’s type, see [Changing ports](dynamic.md).

## Loops

A cable that completes a loop appears dashed. This cable is one tick late. It brings `null` on the first tick and the previous tick’s result thereafter. If the source fails, it sends a plain `null`. In [workspace.json](workspace.md#cables), mark the late cable with `~`.

Opening the loop elsewhere leaves the dashed cable one tick late. Unplug it and plug it in again to remove the delay while the loop is open.

Give the loop a starting value. Most nodes return `null` when they receive `null`, so a loop of those nodes stays empty. Use a Switch with a starting value or handle the first tick yourself.

```js
import { number } from "@gemma/core";

export default {
  name: "Count ticks",
  inputs: { before: number() },
  outputs: { count: number() },
  execute({ before }) {
    return { count: (before ?? 0) + 1 };
  },
};
```

Connect Count back to Before. On the first three ticks the output should be 1, 2 and 3. A Delay in the loop adds its own time to the one tick the cable takes. With [fixed steps](time.md#exact-runs) at 120 ticks per second, a one-second Delay makes one trip around the loop take 121 ticks.

Gemma refuses a loop only if the type would grow on every trip. For example, a node that wraps its input in a list would keep adding a level of nesting.

## Lists in a loop

For a node that runs [once per item](lists.md), the lists on ordinary cables set the item count. If all the lists arrive late, the longest one sets the count.

A late list never causes a length fault. If the current list has three items and the late cable brings `[3, 4]`, the third item gets `null`, just as on the first tick. If the current list has only one item, Gemma drops the 4. Items with an `id` keep their previous values when they move.
