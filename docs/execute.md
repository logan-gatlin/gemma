# Execute

Read the inputs and settings you need, then return outputs, a message or values to remember.

```plan js
import { boolean, input, number } from "@gemma/core";

export default {
  name: "Counter",
  inputs: {
    trigger: input(boolean(), false),
    reset: input(boolean(), false),
  },
  outputs: { total: number() },
  execute({ trigger, reset }, last) {
    if (reset) return { total: 0 };
    const total = last.total ?? 0;               | The previous output
    const rise = trigger && last.trigger === false;
    return { total: rise ? total + 1 : total };  | Count each press once
  },
};
```

Turn Trigger on, off and on again. Total should go from 0 to 1 and then to 2. Leave Trigger on and turn Reset on and off. The count stays at 0 until Trigger goes off and on again.

### execute(given, last)

`given` holds the current inputs and settings by name. `last` holds the inputs, settings, outputs and memory from the last call that counted. If a call [fails](faults.md#stop-or-keep-going), its outputs go empty on the cables. The next call still gets `last` from before the fault.

Both are read-only. Copy a list before sorting it, as in `[...list].sort((a, b) => a - b)`. Copy [typed arrays](types.md#typed-arrays) before writing into them too.

For plain data, Gemma keeps the same object when the value is unchanged. For example, `given.books === last.books` tells you whether a list of book records stayed the same. A newly made texture, mesh, set of points or function counts as new even if it gives the same result.

## Empty inputs

Gemma runs your function even when an input is empty. Choose the behavior you want.

| What arrives | What to write |
| --- | --- |
| Required input without a cable, or any cable bringing nothing | Test `value === null`. To empty all outputs, `return null`. |
| Open optional input | Use a default such as `{ size = 12 }`. It applies to `undefined`. |
| Either kind of absence | `value ?? 12` supplies a fallback and keeps 0, `false` and `""`. |
| Empty list | `[]` is a list with zero items. Check the length before dividing by it. |

## What changes

You can update just part of a result. For a node with outputs `sum` and `count`, `return { sum: null }` clears Sum and leaves Count alone.

A name you omit or set to `undefined` keeps its value. A bare `return` keeps everything. `return null` clears every output and keeps the memory.

| Name in the result | Effect |
| --- | --- |
| Output | Put the new value on its cables. Use `null` to clear just that output. |
| [`error`](faults.md#error) | Show a message until you clear it. |
| Setting or input with no output of that name | Gemma reports a fault. |
| Any other name | Keep it in the node’s memory, available to the next run and the [face](display.md). |

When an output shares a name with an input or setting, `given` uses it for the input or setting. In `last` and the result it means the output. A port named `duration` also supplies the length Gemma offers when saving a film.

`execute` cannot edit settings, inputs or ports. For example, `return { reset: false }` in Counter would fail because Reset is an input. To let the user set it, use a [field](display.md#field) or a [press or drag](actions.md) on the face. To change which ports appear, [follow a setting](dynamic.md#follow-a-setting).

## Memory

`last` starts as `{}`. It starts empty again when the project opens or goes back to the start, when the code or an output type changes, and at the start of an [exact run](time.md#exact-runs).

Memory can hold plain data, functions, textures, sounds, meshes, points and typed arrays. A `Map` or a class instance causes a fault. To keep the entries of a map, return `{ entries: [...map] }`.

A counter can read its own output. To keep something private, return an extra name. Here `peak` lasts between readings, even during a gap.

```js
import { number } from "@gemma/core";

export default {
  name: "Below peak",
  inputs: { level: number() },
  outputs: { difference: number() },
  execute({ level }, { peak }) {
    if (level === null) return null;
    const next = Math.max(peak ?? level, level);
    return { difference: next - level, peak: next };
  },
};
```

For levels 5, 3, `null` and 4, the differences are 0, 2, `null` and 1. For a value that should survive reopening the project, use a [setting](ports.md#setting). For a calculation shared across projects, see [`keep`](files.md#keep).

## When it runs again

Gemma follows what each function reads. In Counter, changing Trigger or Reset runs `execute`. A setting read only in `display` redraws the face without running `execute`. Destructuring with `...rest` or calling `Object.keys(given)` reads everything.

Every `return` ends the node’s turn for this tick, even a bare `return` after a [`yield`](async.md#several-answers). When the node runs [once per list item](lists.md#one-run-per-item), this rule applies to each item separately. Gemma won’t run that item again in the same tick.

To run on every tick, read [time](time.md). For changes outside the node, [read an address](files.md#read). Read what a [function that makes pixels](textures.md#make-pixels-later) needs here, while `execute` is running.

Gemma stops a synchronous run after two seconds. For longer work or a function that returns a promise, write [`async execute`](async.md#one-answer).
